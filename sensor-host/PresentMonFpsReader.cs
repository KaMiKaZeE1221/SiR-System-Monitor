using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Management;
using System.Runtime.InteropServices;
using System.Text;

namespace SiR.SensorHost
{
    internal sealed class PresentMonFpsSnapshot
    {
        public double FramesPerSecond;
        public double FrameTimeMilliseconds;
        public double GeneratedFramesPerSecond;
        public double DisplayedFramesPerSecond;
        public bool FrameGenerationActive;
        public string FrameGenerationMethod = "";
        public string Application = "";
        public int ProcessId;
    }

    internal sealed class PresentMonFpsReader : IDisposable
    {
        private const int RetryDelayMilliseconds = 1250;
        private const double SampleRetentionMilliseconds = 2500;
        private const double FpsWindowMilliseconds = 750;
        // ETW hands real-time events to PresentMon only when a 64 KB buffer fills or its
        // one-second flush timer fires, so FPS changes arrived in one-second bursts.
        // Flushing the session ourselves delivers frames about ten times a second.
        private const int SessionFlushIntervalMilliseconds = 100;
        private const int FrameGenerationProbeDurationMilliseconds = 2500;
        private const int FrameGenerationProbeIntervalMilliseconds = 30000;
        private const int FrameGenerationStateRetentionMilliseconds = 45000;
        private const int SnapshotHoldMilliseconds = 12000;
        private const int CaptureStallRecoveryMilliseconds = 6000;
        private const int CaptureRecoveryCooldownMilliseconds = 15000;
        private const string SessionPrefix = "SiRSystemMonitor_";
        private const string LegacyGeneratedFramesSessionPrefix = "SiRFrameGeneration_";
        private static readonly string[] LegacyDiagnosticSessionNames =
        {
            "SiRHeaderProbe",
            "SiRHeaderProbeV2",
            "SiRProbeBase",
            "SiRProbeBuffered",
            "SiRProbeVerification",
            "SiRProbeV2Verification"
        };
        private readonly object _sync = new object();
        private readonly string _executablePath;
        private readonly string _sessionName;
        private readonly GpuAdapterProfile _gpuProfile;
        private readonly Dictionary<int, ProcessFrames> _processes = new Dictionary<int, ProcessFrames>();
        private readonly HashSet<string> _excludedApplications = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "dwm.exe",
            "explorer.exe",
            "searchhost.exe",
            "shellexperiencehost.exe",
            "startmenuexperiencehost.exe",
            "applicationframehost.exe",
            "textinputhost.exe",
            "lockapp.exe",
            "systemsettings.exe",
            "sirsystemmonitor.exe",
            "sir system monitor.exe",
            "sir-system-monitor-rust.exe",
            "sir-system-monitor-native.exe",
            "vlc.exe",
            "mpc-hc64.exe",
            "mpc-hc.exe",
            "potplayermini64.exe",
            "mpv.exe",
            "obs64.exe",
            "electron.exe",
            "codex.exe",
            "discord.exe",
            "chrome.exe",
            "msedge.exe",
            "firefox.exe",
            "brave.exe",
            "opera.exe",
            "opera_gx.exe",
            "vivaldi.exe",
            "steamwebhelper.exe",
            "epicgameslauncher.exe",
            "riotclientservices.exe",
            "battle.net.exe",
            "eadesktop.exe",
            "ubisoftconnect.exe"
        };
        private Process _process;
        private IntPtr _jobHandle;
        private Dictionary<string, int> _columns;
        private DateTime _nextStartAttemptUtc = DateTime.MinValue;
        private int _lastActiveProcessId;
        private string _lastError = "";
        private string _lastWarning = "";
        private int _recoveredTraceSessions;
        private long _capturedFrameCount;
        private bool _disposed;
        private bool _frameGenerationProbeMode;
        private DateTime _captureModeStartedUtc = DateTime.MinValue;
        private DateTime _nextFrameGenerationProbeUtc = DateTime.MinValue;
        private DateTime _lastFrameArrivalUtc = DateTime.MinValue;
        private DateTime _lastCaptureRecoveryUtc = DateTime.MinValue;
        private int _captureRecoveryCount;
        private int _lastFrameGenerationProcessId;
        private double _lastFrameGenerationRatio;
        private string _lastFrameGenerationMethod = "";
        private DateTime _lastFrameGenerationUtc = DateTime.MinValue;
        private int _frameGenerationProbeObservedProcessId;
        private bool _frameGenerationObservedInCurrentProbe;
        private PresentMonFpsSnapshot _lastSnapshot;
        private System.Threading.Thread _flushThread;
        private bool _captureRestarting;
        private bool _paused;
        private readonly Dictionary<int, GameCheck> _gameChecks = new Dictionary<int, GameCheck>();
        private static readonly string[] GameLibraryFolders =
        {
            "\\steamapps\\common\\",
            "\\epic games\\",
            "\\gog galaxy\\games\\",
            "\\gog games\\",
            "\\xboxgames\\",
            "\\riot games\\",
            "\\ea games\\",
            "\\ubisoft game launcher\\games\\",
            "\\rockstar games\\",
            "\\amazon games\\library\\",
            "\\itch\\apps\\"
        };
        private DateTime _lastSnapshotUtc = DateTime.MinValue;

        public PresentMonFpsReader()
        {
            _executablePath = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "PresentMon.exe");
            _sessionName = SessionPrefix + Process.GetCurrentProcess().Id;
            _gpuProfile = DetectGpuAdapters();
            _jobHandle = CreateKillOnCloseJob();
            // A dedicated thread, not a timer: if Windows is slow to answer a flush (for
            // example while a capture is stopping), only this thread waits. Timer callbacks
            // would pile up on the shared thread pool and starve the rest of the host.
            _flushThread = new System.Threading.Thread(FlushLoop);
            _flushThread.IsBackground = true;
            _flushThread.Name = "PresentMon session flush";
            _flushThread.Start();
        }

        private void FlushLoop()
        {
            while (true)
            {
                System.Threading.Thread.Sleep(SessionFlushIntervalMilliseconds);
                bool flush;
                lock (_sync)
                {
                    if (_disposed) return;
                    // Leave a freshly started capture alone until PresentMon is delivering.
                    flush = !_captureRestarting && _process != null && !_process.HasExited &&
                            _lastFrameArrivalUtc != DateTime.MinValue;
                }
                if (flush)
                {
                    try { ControlSession(_sessionName, EventTraceControlFlush); }
                    catch { }
                }
            }
        }

        public bool IsAvailable
        {
            get { return File.Exists(_executablePath); }
        }

        public bool IsRunning
        {
            get
            {
                lock (_sync)
                {
                    return _process != null && !_process.HasExited;
                }
            }
        }

        public string LastError
        {
            get { lock (_sync) { return _lastError; } }
        }

        public string LastWarning
        {
            get { lock (_sync) { return _lastWarning; } }
        }

        public string GpuVendor
        {
            get { return _gpuProfile.Vendor; }
        }

        public string CaptureMethod
        {
            get
            {
                lock (_sync)
                {
                    return _frameGenerationProbeMode
                        ? "PresentMon adaptive v2 frame-type capture"
                        : "PresentMon v1 base FPS capture";
                }
            }
        }

        public bool IsFrameGenerationTrackingRunning
        {
            get
            {
                lock (_sync)
                {
                    return _frameGenerationProbeMode && _process != null && !_process.HasExited;
                }
            }
        }

        public string FrameGenerationError
        {
            get { lock (_sync) { return _frameGenerationProbeMode ? _lastError : ""; } }
        }

        public int RecoveredTraceSessions
        {
            get { lock (_sync) { return _recoveredTraceSessions; } }
        }

        public long CapturedFrameCount
        {
            get { lock (_sync) { return _capturedFrameCount; } }
        }

        public int CaptureRecoveryCount
        {
            get { lock (_sync) { return _captureRecoveryCount; } }
        }

        public PresentMonFpsSnapshot ReadSnapshot()
        {
            lock (_sync) _paused = false;
            EnsureStarted();

            lock (_sync)
            {
                DateTime nowUtc = DateTime.UtcNow;
                DateTime staleArrivalCutoff = nowUtc.AddMilliseconds(-SampleRetentionMilliseconds);
                List<int> staleProcesses = _processes
                    .Where(pair => pair.Value.LastArrivalUtc < staleArrivalCutoff)
                    .Select(pair => pair.Key)
                    .ToList();
                foreach (int processId in staleProcesses)
                    _processes.Remove(processId);
                List<FrameCandidate> candidates = new List<FrameCandidate>();
                foreach (ProcessFrames processFrames in _processes.Values)
                {
                    foreach (SwapChainFrames swapChain in processFrames.SwapChains.Values)
                    {
                        // PresentMon's TimeInSeconds value is relative to the current capture,
                        // so retain samples using that same timeline. Comparing it with the
                        // system-wide Stopwatch clock discards every frame on each snapshot.
                        if (swapChain.Samples.Count > 0)
                        {
                            double newestQpcMilliseconds = swapChain.Samples[swapChain.Samples.Count - 1].QpcMilliseconds;
                            TrimSamples(swapChain, newestQpcMilliseconds - SampleRetentionMilliseconds);
                        }
                        FrameCandidate candidate = BuildCandidate(processFrames, swapChain);
                        if (candidate != null)
                            candidates.Add(candidate);
                    }
                }

                if (candidates.Count == 0)
                {
                    if (_frameGenerationProbeMode &&
                        nowUtc >= _captureModeStartedUtc.AddMilliseconds(FrameGenerationProbeDurationMilliseconds))
                    {
                        CompleteFrameGenerationProbeLocked(nowUtc);
                    }
                    else
                    {
                        TryRecoverStalledCaptureLocked(nowUtc);
                    }
                    return GetHeldSnapshotLocked();
                }

                int foregroundProcessId = GetForegroundProcessId();
                FrameCandidate selected = candidates
                    .Where(candidate => candidate.ProcessId == foregroundProcessId &&
                                        (IsUnknownApplication(candidate.Application) || !IsExcludedApplication(candidate.Application)) &&
                                        IsGameProcess(candidate.ProcessId))
                    .OrderByDescending(candidate => candidate.SampleCount)
                    .FirstOrDefault();

                if (selected != null)
                    _lastActiveProcessId = selected.ProcessId;

                if (selected == null && _lastActiveProcessId > 0)
                {
                    selected = candidates
                        .Where(candidate => candidate.ProcessId == _lastActiveProcessId && IsGameProcess(candidate.ProcessId))
                        .OrderByDescending(candidate => candidate.SampleCount)
                        .FirstOrDefault();
                }

                if (selected == null)
                {
                    selected = candidates
                        .Where(candidate => !IsExcludedApplication(candidate.Application) && IsGameProcess(candidate.ProcessId))
                        .OrderByDescending(candidate => candidate.SampleCount)
                        .ThenByDescending(candidate => candidate.LastQpcMilliseconds)
                        .FirstOrDefault();
                }

                if (selected == null)
                    return GetHeldSnapshotLocked();

                _lastActiveProcessId = selected.ProcessId;
                double generatedFramesPerSecond = selected.GeneratedFramesPerSecond;
                string frameGenerationMethod = selected.FrameGenerationMethod;
                if (_frameGenerationProbeMode)
                {
                    UpdateFrameGenerationStateLocked(selected, nowUtc);
                }
                if (generatedFramesPerSecond <= 0 &&
                    _lastFrameGenerationProcessId == selected.ProcessId &&
                    _lastFrameGenerationRatio > 0 &&
                    nowUtc <= _lastFrameGenerationUtc.AddMilliseconds(FrameGenerationStateRetentionMilliseconds))
                {
                    generatedFramesPerSecond = selected.FramesPerSecond * _lastFrameGenerationRatio;
                    frameGenerationMethod = _lastFrameGenerationMethod;
                }
                else if (_lastFrameGenerationProcessId == selected.ProcessId &&
                         nowUtc > _lastFrameGenerationUtc.AddMilliseconds(FrameGenerationStateRetentionMilliseconds))
                {
                    ClearFrameGenerationStateLocked();
                }
                PresentMonFpsSnapshot snapshot = new PresentMonFpsSnapshot
                {
                    FramesPerSecond = Math.Round(selected.FramesPerSecond, 2),
                    FrameTimeMilliseconds = Math.Round(selected.FrameTimeMilliseconds, 4),
                    GeneratedFramesPerSecond = Math.Round(generatedFramesPerSecond, 2),
                    DisplayedFramesPerSecond = Math.Round(selected.FramesPerSecond + generatedFramesPerSecond, 2),
                    FrameGenerationActive = generatedFramesPerSecond > 0,
                    FrameGenerationMethod = frameGenerationMethod,
                    Application = selected.Application,
                    ProcessId = selected.ProcessId
                };
                _lastSnapshot = snapshot;
                _lastSnapshotUtc = nowUtc;

                if (_frameGenerationProbeMode &&
                    nowUtc >= _captureModeStartedUtc.AddMilliseconds(FrameGenerationProbeDurationMilliseconds))
                {
                    CompleteFrameGenerationProbeLocked(nowUtc);
                }
                else if (!_frameGenerationProbeMode && nowUtc >= _nextFrameGenerationProbeUtc)
                {
                    RestartCaptureLocked(true);
                }
                return snapshot;
            }
        }

        private PresentMonFpsSnapshot GetHeldSnapshotLocked()
        {
            if (_lastSnapshot == null)
                return null;
            if (!IsProcessAlive(_lastSnapshot.ProcessId))
            {
                if (_lastFrameGenerationProcessId == _lastSnapshot.ProcessId)
                    ClearFrameGenerationStateLocked();
                _lastSnapshot = null;
                _lastActiveProcessId = 0;
                return null;
            }
            if (DateTime.UtcNow > _lastSnapshotUtc.AddMilliseconds(SnapshotHoldMilliseconds))
                return null;
            return _lastSnapshot;
        }

        private void TryRecoverStalledCaptureLocked(DateTime nowUtc)
        {
            if (_frameGenerationProbeMode)
                return;
            if (_process == null || !IsProcessAlive(_process.Id))
                return;

            int foregroundProcessId = GetForegroundProcessId();
            int recoveryTargetProcessId = foregroundProcessId > 0 && !IsExcludedProcess(foregroundProcessId) && IsGameProcess(foregroundProcessId)
                ? foregroundProcessId
                // Keep recovering the game we were measuring while another window (this app,
                // a browser, Discord) is in front.
                : _lastActiveProcessId > 0 && IsProcessAlive(_lastActiveProcessId)
                    ? _lastActiveProcessId
                    : 0;
            if (recoveryTargetProcessId <= 0 || !IsProcessAlive(recoveryTargetProcessId))
                return;

            DateTime latestActivityUtc = _lastFrameArrivalUtc > _captureModeStartedUtc
                ? _lastFrameArrivalUtc
                : _captureModeStartedUtc;
            if (latestActivityUtc == DateTime.MinValue ||
                nowUtc < latestActivityUtc.AddMilliseconds(CaptureStallRecoveryMilliseconds) ||
                nowUtc < _lastCaptureRecoveryUtc.AddMilliseconds(CaptureRecoveryCooldownMilliseconds))
                return;

            _lastCaptureRecoveryUtc = nowUtc;
            _captureRecoveryCount++;
            RestartCaptureLocked(false);
        }

        private void CompleteFrameGenerationProbeLocked(DateTime nowUtc)
        {
            if (_frameGenerationProbeObservedProcessId > 0 &&
                !_frameGenerationObservedInCurrentProbe &&
                _lastFrameGenerationProcessId == _frameGenerationProbeObservedProcessId)
            {
                ClearFrameGenerationStateLocked();
            }
            _frameGenerationProbeObservedProcessId = 0;
            _frameGenerationObservedInCurrentProbe = false;
            RestartCaptureLocked(false);
            _nextFrameGenerationProbeUtc = nowUtc.AddMilliseconds(FrameGenerationProbeIntervalMilliseconds);
        }

        private void UpdateFrameGenerationStateLocked(FrameCandidate selected, DateTime nowUtc)
        {
            _frameGenerationProbeObservedProcessId = selected.ProcessId;
            if (selected.GeneratedFramesPerSecond > 0 && selected.FramesPerSecond > 0)
            {
                _frameGenerationObservedInCurrentProbe = true;
                _lastFrameGenerationProcessId = selected.ProcessId;
                _lastFrameGenerationRatio = selected.GeneratedFramesPerSecond / selected.FramesPerSecond;
                _lastFrameGenerationMethod = selected.FrameGenerationMethod;
                _lastFrameGenerationUtc = nowUtc;
            }
        }

        private void ClearFrameGenerationStateLocked()
        {
            _lastFrameGenerationProcessId = 0;
            _lastFrameGenerationRatio = 0;
            _lastFrameGenerationMethod = "";
            _lastFrameGenerationUtc = DateTime.MinValue;
        }

        private static bool IsSiRProcess(int processId)
        {
            if (processId <= 0) return false;
            try
            {
                using (Process process = Process.GetProcessById(processId))
                {
                    string name = (process.ProcessName ?? "").Replace(" ", "");
                    return name.Equals("SiRSystemMonitor", StringComparison.OrdinalIgnoreCase) ||
                           name.Equals("electron", StringComparison.OrdinalIgnoreCase);
                }
            }
            catch
            {
                return false;
            }
        }

        private bool IsExcludedProcess(int processId)
        {
            if (processId <= 0) return true;
            try
            {
                using (Process process = Process.GetProcessById(processId))
                {
                    string name = process.ProcessName ?? "";
                    return _excludedApplications.Contains(name) ||
                           _excludedApplications.Contains(name + ".exe");
                }
            }
            catch
            {
                return true;
            }
        }

        private static bool IsProcessAlive(int processId)
        {
            if (processId <= 0) return false;
            try
            {
                using (Process process = Process.GetProcessById(processId))
                    return !process.HasExited;
            }
            catch
            {
                return false;
            }
        }

        private void RestartCaptureLocked(bool frameGenerationProbeMode)
        {
            _captureRestarting = true;
            try
            {
                RestartCaptureCoreLocked(frameGenerationProbeMode);
            }
            finally
            {
                _captureRestarting = false;
            }
        }

        private void RestartCaptureCoreLocked(bool frameGenerationProbeMode)
        {
            Process process = _process;
            _process = null;
            _columns = null;
            _processes.Clear();
            _frameGenerationProbeMode = frameGenerationProbeMode;
            if (frameGenerationProbeMode)
            {
                _frameGenerationProbeObservedProcessId = 0;
                _frameGenerationObservedInCurrentProbe = false;
            }
            _captureModeStartedUtc = DateTime.MinValue;
            _lastFrameArrivalUtc = DateTime.MinValue;
            _nextStartAttemptUtc = DateTime.MinValue;
            if (process != null)
            {
                try
                {
                    if (!process.HasExited)
                    {
                        StopTraceSession(_sessionName);
                        if (!process.WaitForExit(750)) process.Kill();
                    }
                }
                catch { }
                try { process.Dispose(); } catch { }
            }
            // Start the replacement capture immediately. Waiting until the next UI refresh
            // can leave a long gap when the user has selected a slower refresh interval.
            EnsureStarted();
        }

        private bool EnsureStarted()
        {
            lock (_sync)
            {
                if (_disposed) return false;
                if (_process != null && !_process.HasExited)
                {
                    return true;
                }
                if (!IsAvailable)
                {
                    _lastError = "PresentMon.exe is missing from the sensor-host resources.";
                    return false;
                }
                if (DateTime.UtcNow < _nextStartAttemptUtc) return false;

                _nextStartAttemptUtc = DateTime.UtcNow.AddMilliseconds(RetryDelayMilliseconds);
                try
                {
                    _recoveredTraceSessions += CleanupOrphanedTraceSessions(_sessionName);
                    Process process = new Process();
                    process.StartInfo = new ProcessStartInfo
                    {
                        FileName = _executablePath,
                        Arguments = BuildArguments(),
                        UseShellExecute = false,
                        CreateNoWindow = true,
                        RedirectStandardOutput = true,
                        RedirectStandardError = true,
                        WorkingDirectory = AppDomain.CurrentDomain.BaseDirectory
                    };
                    process.EnableRaisingEvents = true;
                    process.OutputDataReceived += HandleOutputData;
                    process.ErrorDataReceived += HandleErrorData;
                    process.Exited += delegate { HandleProcessExit(process); };
                    if (!process.Start())
                    {
                        process.Dispose();
                        _lastError = "PresentMon did not start.";
                        return false;
                    }

                    _process = process;
                    _columns = null;
                    _processes.Clear();
                    _lastFrameArrivalUtc = DateTime.MinValue;
                    _lastError = "";
                    _lastWarning = "";
                    if (_jobHandle != IntPtr.Zero && !AssignProcessToJobObject(_jobHandle, process.Handle))
                        _lastWarning = "PresentMon could not be attached to the sensor-host lifetime job.";
                    process.BeginOutputReadLine();
                    process.BeginErrorReadLine();
                    _captureModeStartedUtc = DateTime.UtcNow;
                    return true;
                }
                catch (Exception error)
                {
                    _process = null;
                    _lastError = error.GetType().Name + ": " + error.Message;
                    return false;
                }
            }
        }

        private string BuildArguments()
        {
            StringBuilder arguments = new StringBuilder();
            if (_frameGenerationProbeMode)
            {
                arguments.Append("--output_stdout --no_console_stats --v2_metrics --qpc_time_ms ");
                arguments.Append("--no_track_gpu --no_track_input --track_frame_type ");
            }
            else
            {
                arguments.Append("--output_stdout --no_console_stats --v1_metrics --qpc_time_ms ");
                arguments.Append("--no_track_gpu --no_track_input ");
                if (!_gpuProfile.PreferDisplayedTiming)
                    arguments.Append("--no_track_display ");
                if (_gpuProfile.TrackHybridPresents)
                    arguments.Append("--track_hybrid_present ");
            }
            arguments.Append("--stop_existing_session --session_name ").Append(_sessionName);
            foreach (string application in _excludedApplications)
                arguments.Append(" --exclude \"").Append(application.Replace("\"", "")).Append("\"");
            return arguments.ToString();
        }

        private void HandleOutputData(object sender, DataReceivedEventArgs eventArgs)
        {
            string line = eventArgs.Data;
            if (String.IsNullOrWhiteSpace(line)) return;

            lock (_sync)
            {
                List<string> fields = ParseCsvLine(line);
                if (_columns == null)
                {
                    Dictionary<string, int> columns = BuildColumnMap(fields);
                    if (fields.Count < 3 || !columns.ContainsKey("Application"))
                        return;
                    _columns = columns;
                    return;
                }

                string application = GetField(fields, "Application");
                int processId;
                if (String.IsNullOrWhiteSpace(application) || !Int32.TryParse(GetField(fields, "ProcessID"), out processId) || processId <= 0)
                    return;

                string swapChain = GetField(fields, "SwapChainAddress");
                if (String.IsNullOrWhiteSpace(swapChain)) swapChain = "default";

                double qpcMilliseconds;
                if (!TryParseDouble(GetFirstField(fields, "CPUStartQPCTimeInMs", "CPUStartQPCTime", "CPUStartTime"), out qpcMilliseconds))
                {
                    double timeInSeconds;
                    if (!TryParseDouble(GetField(fields, "TimeInSeconds"), out timeInSeconds)) return;
                    qpcMilliseconds = timeInSeconds * 1000.0;
                }

                double betweenPresents;
                if (!TryParseDouble(GetField(fields, "MsBetweenPresents"), out betweenPresents))
                    betweenPresents = Double.NaN;
                double betweenDisplayChanges;
                if (!TryParseDouble(GetField(fields, "MsBetweenDisplayChange"), out betweenDisplayChanges))
                    betweenDisplayChanges = Double.NaN;
                double frameTime;
                if (!TryParseDouble(GetField(fields, "FrameTime"), out frameTime))
                    frameTime = Double.NaN;
                double displayedTime;
                if (!TryParseDouble(GetField(fields, "DisplayedTime"), out displayedTime))
                    displayedTime = Double.NaN;
                string frameType = GetField(fields, "FrameType").Trim();

                ProcessFrames processFrames;
                if (!_processes.TryGetValue(processId, out processFrames))
                {
                    processFrames = new ProcessFrames { ProcessId = processId };
                    _processes[processId] = processFrames;
                }
                processFrames.Application = application;
                processFrames.LastArrivalUtc = DateTime.UtcNow;
                _lastFrameArrivalUtc = processFrames.LastArrivalUtc;

                SwapChainFrames chain;
                if (!processFrames.SwapChains.TryGetValue(swapChain, out chain))
                {
                    chain = new SwapChainFrames();
                    processFrames.SwapChains[swapChain] = chain;
                }

                string sampleKey = BuildSampleKey(qpcMilliseconds, frameType, frameTime, displayedTime);
                if (!chain.SampleKeys.Add(sampleKey)) return;
                chain.Samples.Add(new FrameSample
                {
                    QpcMilliseconds = qpcMilliseconds,
                    BetweenPresentsMilliseconds = betweenPresents,
                    BetweenDisplayChangesMilliseconds = betweenDisplayChanges,
                    FrameTimeMilliseconds = frameTime,
                    DisplayedTimeMilliseconds = displayedTime,
                    FrameType = frameType
                });
                _capturedFrameCount++;
                TrimSamples(chain, qpcMilliseconds - SampleRetentionMilliseconds);
            }
        }

        private void HandleErrorData(object sender, DataReceivedEventArgs eventArgs)
        {
            string line = (eventArgs.Data ?? "").Trim();
            if (line.Length == 0) return;
            lock (_sync)
            {
                if (line.StartsWith("warning", StringComparison.OrdinalIgnoreCase) ||
                    line.StartsWith("short-running", StringComparison.OrdinalIgnoreCase) ||
                    line.StartsWith("be listed", StringComparison.OrdinalIgnoreCase) ||
                    line.StartsWith("--terminate_on_proc_exit", StringComparison.OrdinalIgnoreCase))
                    _lastWarning = String.IsNullOrWhiteSpace(_lastWarning) ? line : (_lastWarning + " " + line);
                else
                    _lastError = line;
            }
        }

        private void HandleProcessExit(Process process)
        {
            lock (_sync)
            {
                if (_process != process) return;
                _process = null;
                _columns = null;
                try
                {
                    if (process.ExitCode != 0 && String.IsNullOrWhiteSpace(_lastError))
                        _lastError = "PresentMon exited with code " + process.ExitCode + ".";
                }
                catch { }
                _captureRecoveryCount++;
                _nextStartAttemptUtc = DateTime.UtcNow.AddMilliseconds(RetryDelayMilliseconds);
            }
            try { process.Dispose(); } catch { }
        }

        private FrameCandidate BuildCandidate(ProcessFrames processFrames, SwapChainFrames chain)
        {
            if (chain.Samples.Count < 3) return null;
            double newest = chain.Samples[chain.Samples.Count - 1].QpcMilliseconds;
            double cutoff = newest - FpsWindowMilliseconds;
            List<FrameSample> samples = chain.Samples.Where(sample => sample.QpcMilliseconds >= cutoff).ToList();
            if (samples.Count < 3) return null;

            List<FrameSample> applicationSamples = samples.Where(sample => !IsGeneratedFrameType(sample.FrameType)).ToList();
            List<FrameSample> generatedSamples = samples.Where(sample => IsGeneratedFrameType(sample.FrameType)).ToList();
            if (applicationSamples.Count < 3) return null;

            List<double> intervals = applicationSamples
                .Select(sample => IsValidFrameInterval(sample.FrameTimeMilliseconds)
                    ? sample.FrameTimeMilliseconds
                    : _gpuProfile.PreferDisplayedTiming && IsValidFrameInterval(sample.BetweenDisplayChangesMilliseconds)
                        ? sample.BetweenDisplayChangesMilliseconds
                        : sample.BetweenPresentsMilliseconds)
                .Where(IsValidFrameInterval)
                .OrderBy(value => value)
                .ToList();

            double frameTime;
            if (intervals.Count >= 3)
            {
                int trim = intervals.Count >= 10 ? Math.Max(1, intervals.Count / 10) : 0;
                List<double> stableIntervals = intervals.Skip(trim).Take(intervals.Count - (trim * 2)).ToList();
                frameTime = stableIntervals.Average();
            }
            else
            {
                double span = applicationSamples[applicationSamples.Count - 1].QpcMilliseconds - applicationSamples[0].QpcMilliseconds;
                if (span <= 0) return null;
                frameTime = span / (applicationSamples.Count - 1);
            }
            double fps = 1000.0 / frameTime;
            if (Double.IsNaN(fps) || Double.IsInfinity(fps) || fps <= 0 || fps > 2000) return null;
            double generatedFps = generatedSamples.Count == 0
                ? 0
                : fps * ((double)generatedSamples.Count / Math.Max(1, applicationSamples.Count));
            string generationMethod = String.Join(" + ", generatedSamples
                .Select(sample => NormalizeFrameGenerationMethod(sample.FrameType))
                .Where(value => !String.IsNullOrWhiteSpace(value))
                .Distinct(StringComparer.OrdinalIgnoreCase)
                .OrderBy(value => value)
                .ToArray());
            return new FrameCandidate
            {
                ProcessId = processFrames.ProcessId,
                Application = processFrames.Application,
                FramesPerSecond = fps,
                FrameTimeMilliseconds = frameTime,
                GeneratedFramesPerSecond = generatedFps,
                DisplayedFramesPerSecond = fps + generatedFps,
                FrameGenerationMethod = generationMethod,
                SampleCount = applicationSamples.Count,
                LastQpcMilliseconds = newest
            };
        }

        private static bool IsGeneratedFrameType(string frameType)
        {
            string value = (frameType ?? "").Trim();
            if (value.Length == 0) return false;
            return !value.Equals("Application", StringComparison.OrdinalIgnoreCase) &&
                   !value.Equals("NotSet", StringComparison.OrdinalIgnoreCase) &&
                   !value.Equals("Unknown", StringComparison.OrdinalIgnoreCase) &&
                   !value.Equals("NA", StringComparison.OrdinalIgnoreCase) &&
                   !value.Equals("N/A", StringComparison.OrdinalIgnoreCase);
        }

        private static string NormalizeFrameGenerationMethod(string frameType)
        {
            string value = (frameType ?? "").Trim();
            return IsGeneratedFrameType(value) ? value : "";
        }

        private static void TrimSamples(SwapChainFrames chain, double cutoff)
        {
            int removeCount = 0;
            while (removeCount < chain.Samples.Count && chain.Samples[removeCount].QpcMilliseconds < cutoff)
            {
                FrameSample sample = chain.Samples[removeCount];
                string key = BuildSampleKey(sample.QpcMilliseconds, sample.FrameType, sample.FrameTimeMilliseconds, sample.DisplayedTimeMilliseconds);
                chain.SampleKeys.Remove(key);
                removeCount++;
            }
            if (removeCount > 0)
                chain.Samples.RemoveRange(0, removeCount);
        }

        private static string BuildSampleKey(double qpcMilliseconds, string frameType, double frameTime, double displayedTime)
        {
            return qpcMilliseconds.ToString("R", CultureInfo.InvariantCulture) + "|" +
                (frameType ?? "") + "|" + frameTime.ToString("R", CultureInfo.InvariantCulture) + "|" +
                displayedTime.ToString("R", CultureInfo.InvariantCulture);
        }

        private bool IsExcludedApplication(string application)
        {
            if (IsUnknownApplication(application)) return true;
            string name = (application ?? "").Trim().Replace('\\', '/');
            int separatorIndex = name.LastIndexOf('/');
            if (separatorIndex >= 0 && separatorIndex + 1 < name.Length)
                name = name.Substring(separatorIndex + 1);
            return _excludedApplications.Contains(name);
        }

        private static bool IsUnknownApplication(string application)
        {
            return String.Equals((application ?? "").Trim(), "<unknown>", StringComparison.OrdinalIgnoreCase);
        }

        private string GetField(List<string> fields, string name)
        {
            return GetField(fields, _columns, name);
        }

        private static string GetField(List<string> fields, Dictionary<string, int> columns, string name)
        {
            int index;
            if (columns == null || !columns.TryGetValue(name, out index) || index < 0 || index >= fields.Count)
                return "";
            return fields[index];
        }

        private string GetFirstField(List<string> fields, params string[] names)
        {
            foreach (string name in names)
            {
                string value = GetField(fields, name);
                if (!String.IsNullOrWhiteSpace(value)) return value;
            }
            return "";
        }

        private static string GetFirstField(List<string> fields, Dictionary<string, int> columns, params string[] names)
        {
            foreach (string name in names)
            {
                string value = GetField(fields, columns, name);
                if (!String.IsNullOrWhiteSpace(value)) return value;
            }
            return "";
        }

        private static Dictionary<string, int> BuildColumnMap(List<string> fields)
        {
            Dictionary<string, int> columns = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            for (int index = 0; index < fields.Count; index++)
            {
                string name = (fields[index] ?? "").Trim().TrimStart('\uFEFF');
                if (name.Length > 0) columns[name] = index;
            }
            return columns;
        }

        private static bool IsValidFrameInterval(double value)
        {
            return !Double.IsNaN(value) && !Double.IsInfinity(value) && value >= 0.1 && value <= 1000;
        }

        private static bool TryParseDouble(string value, out double result)
        {
            return Double.TryParse(value, NumberStyles.Float, CultureInfo.InvariantCulture, out result);
        }

        private static List<string> ParseCsvLine(string line)
        {
            List<string> fields = new List<string>();
            StringBuilder field = new StringBuilder();
            bool quoted = false;
            for (int index = 0; index < line.Length; index++)
            {
                char character = line[index];
                if (character == '"')
                {
                    if (quoted && index + 1 < line.Length && line[index + 1] == '"')
                    {
                        field.Append('"');
                        index++;
                    }
                    else
                    {
                        quoted = !quoted;
                    }
                }
                else if (character == ',' && !quoted)
                {
                    fields.Add(field.ToString());
                    field.Clear();
                }
                else
                {
                    field.Append(character);
                }
            }
            fields.Add(field.ToString());
            return fields;
        }

        private static int GetForegroundProcessId()
        {
            try
            {
                IntPtr window = GetForegroundWindow();
                if (window == IntPtr.Zero) return 0;
                uint processId;
                GetWindowThreadProcessId(window, out processId);
                return (int)processId;
            }
            catch
            {
                return 0;
            }
        }

        /// <summary>True while capture is stopped because no FPS sensor is in use.</summary>
        public bool IsPaused
        {
            get { lock (_sync) return _paused; }
        }

        /// <summary>
        /// Stops PresentMon (and its search for a game) until the next ReadSnapshot, which
        /// starts it again. Used while no FPS or frame-time sensor is in use.
        /// </summary>
        public void Pause()
        {
            Process process;
            lock (_sync)
            {
                if (_disposed || _paused) return;
                _paused = true;
                process = _process;
                _process = null;
                _columns = null;
                _processes.Clear();
                _gameChecks.Clear();
                _lastSnapshot = null;
                _frameGenerationProbeMode = false;
                _captureModeStartedUtc = DateTime.MinValue;
                _lastFrameArrivalUtc = DateTime.MinValue;
                _nextStartAttemptUtc = DateTime.MinValue;
                _nextFrameGenerationProbeUtc = DateTime.MinValue;
                ClearFrameGenerationStateLocked();
            }
            if (process != null)
            {
                try
                {
                    if (!process.HasExited)
                    {
                        StopTraceSession(_sessionName);
                        if (!process.WaitForExit(1500)) process.Kill();
                    }
                }
                catch { }
                try { process.Dispose(); } catch { }
            }
        }

        public void Dispose()
        {
            Process process = null;
            IntPtr jobHandle = IntPtr.Zero;
            lock (_sync)
            {
                if (_disposed) return;
                _disposed = true;
                process = _process;
                _process = null;
                _columns = null;
                _processes.Clear();
                jobHandle = _jobHandle;
                _jobHandle = IntPtr.Zero;
            }
            if (process != null)
            {
                try
                {
                    if (!process.HasExited)
                    {
                        StopTraceSession(_sessionName);
                        if (!process.WaitForExit(1500)) process.Kill();
                    }
                }
                catch { }
                try { process.Dispose(); } catch { }
            }
            if (jobHandle != IntPtr.Zero)
            {
                try { CloseHandle(jobHandle); } catch { }
            }
        }

        private static GpuAdapterProfile DetectGpuAdapters()
        {
            HashSet<string> vendors = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            try
            {
                using (ManagementObjectSearcher searcher = new ManagementObjectSearcher("SELECT Name, AdapterCompatibility, PNPDeviceID FROM Win32_VideoController"))
                using (ManagementObjectCollection adapters = searcher.Get())
                {
                    foreach (ManagementObject adapter in adapters)
                    {
                        string descriptor = String.Join(" ", new[]
                        {
                            Convert.ToString(adapter["Name"], CultureInfo.InvariantCulture),
                            Convert.ToString(adapter["AdapterCompatibility"], CultureInfo.InvariantCulture),
                            Convert.ToString(adapter["PNPDeviceID"], CultureInfo.InvariantCulture)
                        }).ToLowerInvariant();
                        if (descriptor.Contains("ven_1002") || descriptor.Contains("advanced micro devices") || descriptor.Contains("radeon"))
                            vendors.Add("AMD");
                        else if (descriptor.Contains("ven_10de") || descriptor.Contains("nvidia"))
                            vendors.Add("NVIDIA");
                        else if (descriptor.Contains("ven_8086") || descriptor.Contains("intel"))
                            vendors.Add("Intel");
                    }
                }
            }
            catch { }

            string[] ordered = new[] { "AMD", "NVIDIA", "Intel" }.Where(vendors.Contains).ToArray();
            bool hasAmd = vendors.Contains("AMD");
            bool hybrid = vendors.Count > 1 || hasAmd;
            return new GpuAdapterProfile
            {
                Vendor = ordered.Length == 0 ? "Unknown" : String.Join(" + ", ordered),
                PreferDisplayedTiming = hasAmd,
                TrackHybridPresents = hybrid
            };
        }

        private static int CleanupOrphanedTraceSessions(string currentSessionName)
        {
            int recovered = 0;
            foreach (string sessionName in GetActiveTraceSessionNames())
            {
                bool owned = sessionName.StartsWith(SessionPrefix, StringComparison.OrdinalIgnoreCase) ||
                             sessionName.StartsWith(LegacyGeneratedFramesSessionPrefix, StringComparison.OrdinalIgnoreCase) ||
                             LegacyDiagnosticSessionNames.Any(name => sessionName.Equals(name, StringComparison.OrdinalIgnoreCase)) ||
                             sessionName.Equals("SiRSystemMonitor", StringComparison.OrdinalIgnoreCase) ||
                             sessionName.Equals("SiRPresentMonAudit", StringComparison.OrdinalIgnoreCase);
                if (!owned || IsLiveSensorHostSession(sessionName, currentSessionName)) continue;
                if (StopTraceSession(sessionName) == 0) recovered++;
            }
            return recovered;
        }

        private static bool IsLiveSensorHostSession(string sessionName, string currentSessionName)
        {
            if (sessionName.Equals(currentSessionName, StringComparison.OrdinalIgnoreCase)) return false;
            string prefix = sessionName.StartsWith(SessionPrefix, StringComparison.OrdinalIgnoreCase)
                ? SessionPrefix
                : "";
            if (prefix.Length == 0) return false;
            int processId;
            if (!Int32.TryParse(sessionName.Substring(prefix.Length), out processId) || processId <= 0) return false;
            try
            {
                using (Process process = Process.GetProcessById(processId))
                    return process.ProcessName.Equals("SiR.SensorHost", StringComparison.OrdinalIgnoreCase);
            }
            catch
            {
                return false;
            }
        }

        private static List<string> GetActiveTraceSessionNames()
        {
            const int maximumSessions = 64;
            const int bufferSize = 4096;
            int propertiesSize = Marshal.SizeOf(typeof(EventTraceProperties));
            IntPtr[] buffers = new IntPtr[maximumSessions];
            List<string> names = new List<string>();
            try
            {
                for (int index = 0; index < buffers.Length; index++)
                {
                    buffers[index] = Marshal.AllocHGlobal(bufferSize);
                    for (int offset = 0; offset < bufferSize; offset += 4)
                        Marshal.WriteInt32(buffers[index], offset, 0);
                    EventTraceProperties properties = new EventTraceProperties();
                    properties.Wnode.BufferSize = (uint)bufferSize;
                    properties.Wnode.Flags = WnodeFlagTracedGuid;
                    properties.LoggerNameOffset = (uint)propertiesSize;
                    properties.LogFileNameOffset = (uint)(propertiesSize + 1024);
                    Marshal.StructureToPtr(properties, buffers[index], false);
                }

                uint sessionCount;
                uint result = QueryAllTraces(buffers, (uint)buffers.Length, out sessionCount);
                if (result != 0 && result != ErrorMoreData) return names;
                int count = (int)Math.Min(sessionCount, (uint)buffers.Length);
                for (int index = 0; index < count; index++)
                {
                    EventTraceProperties properties = (EventTraceProperties)Marshal.PtrToStructure(buffers[index], typeof(EventTraceProperties));
                    if (properties.LoggerNameOffset == 0 || properties.LoggerNameOffset >= bufferSize) continue;
                    string name = Marshal.PtrToStringUni(IntPtr.Add(buffers[index], (int)properties.LoggerNameOffset));
                    if (!String.IsNullOrWhiteSpace(name)) names.Add(name.Trim());
                }
            }
            catch { }
            finally
            {
                foreach (IntPtr buffer in buffers)
                    if (buffer != IntPtr.Zero) Marshal.FreeHGlobal(buffer);
            }
            return names;
        }

        private static uint StopTraceSession(string sessionName)
        {
            return ControlSession(sessionName, EventTraceControlStop);
        }

        private static uint ControlSession(string sessionName, uint controlCode)
        {
            if (String.IsNullOrWhiteSpace(sessionName)) return 1;
            int propertiesSize = Marshal.SizeOf(typeof(EventTraceProperties));
            IntPtr buffer = Marshal.AllocHGlobal(4096);
            try
            {
                for (int offset = 0; offset < 4096; offset += 4)
                    Marshal.WriteInt32(buffer, offset, 0);
                EventTraceProperties properties = new EventTraceProperties();
                properties.Wnode.BufferSize = 4096;
                properties.Wnode.Flags = WnodeFlagTracedGuid;
                properties.LoggerNameOffset = (uint)propertiesSize;
                properties.LogFileNameOffset = (uint)(propertiesSize + 1024);
                Marshal.StructureToPtr(properties, buffer, false);
                return ControlTrace(0, sessionName, buffer, controlCode);
            }
            catch
            {
                return 1;
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        private static IntPtr CreateKillOnCloseJob()
        {
            try
            {
                IntPtr jobHandle = CreateJobObject(IntPtr.Zero, null);
                if (jobHandle == IntPtr.Zero) return IntPtr.Zero;
                JobObjectExtendedLimitInformation information = new JobObjectExtendedLimitInformation();
                information.BasicLimitInformation.LimitFlags = JobObjectLimitKillOnJobClose;
                int length = Marshal.SizeOf(typeof(JobObjectExtendedLimitInformation));
                if (!SetInformationJobObject(jobHandle, JobObjectExtendedLimitInformationClass, ref information, (uint)length))
                {
                    CloseHandle(jobHandle);
                    return IntPtr.Zero;
                }
                return jobHandle;
            }
            catch
            {
                return IntPtr.Zero;
            }
        }

        private sealed class ProcessFrames
        {
            public int ProcessId;
            public string Application = "";
            public DateTime LastArrivalUtc = DateTime.MinValue;
            public readonly Dictionary<string, SwapChainFrames> SwapChains = new Dictionary<string, SwapChainFrames>(StringComparer.OrdinalIgnoreCase);
        }

        private sealed class SwapChainFrames
        {
            public readonly List<FrameSample> Samples = new List<FrameSample>();
            public readonly HashSet<string> SampleKeys = new HashSet<string>(StringComparer.Ordinal);
        }

        private sealed class FrameSample
        {
            public double QpcMilliseconds;
            public double BetweenPresentsMilliseconds;
            public double BetweenDisplayChangesMilliseconds;
            public double FrameTimeMilliseconds;
            public double DisplayedTimeMilliseconds;
            public string FrameType = "";
        }

        private sealed class GpuAdapterProfile
        {
            public string Vendor = "Unknown";
            public bool PreferDisplayedTiming;
            public bool TrackHybridPresents;
        }

        private sealed class FrameCandidate
        {
            public int ProcessId;
            public string Application = "";
            public double FramesPerSecond;
            public double FrameTimeMilliseconds;
            public double GeneratedFramesPerSecond;
            public double DisplayedFramesPerSecond;
            public string FrameGenerationMethod = "";
            public int SampleCount;
            public double LastQpcMilliseconds;
        }

        private const uint JobObjectLimitKillOnJobClose = 0x00002000;
        private const int JobObjectExtendedLimitInformationClass = 9;
        private const uint WnodeFlagTracedGuid = 0x00020000;
        private const uint EventTraceControlStop = 1;
        private const uint EventTraceControlFlush = 3;
        private const uint ErrorMoreData = 234;

        [StructLayout(LayoutKind.Sequential)]
        private struct WnodeHeader
        {
            public uint BufferSize;
            public uint ProviderId;
            public ulong HistoricalContext;
            public ulong TimeStamp;
            public Guid Guid;
            public uint ClientContext;
            public uint Flags;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct EventTraceProperties
        {
            public WnodeHeader Wnode;
            public uint BufferSize;
            public uint MinimumBuffers;
            public uint MaximumBuffers;
            public uint MaximumFileSize;
            public uint LogFileMode;
            public uint FlushTimer;
            public uint EnableFlags;
            public int AgeLimit;
            public uint NumberOfBuffers;
            public uint FreeBuffers;
            public uint EventsLost;
            public uint BuffersWritten;
            public uint LogBuffersLost;
            public uint RealTimeBuffersLost;
            public IntPtr LoggerThreadId;
            public uint LogFileNameOffset;
            public uint LoggerNameOffset;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct IoCounters
        {
            public ulong ReadOperationCount;
            public ulong WriteOperationCount;
            public ulong OtherOperationCount;
            public ulong ReadTransferCount;
            public ulong WriteTransferCount;
            public ulong OtherTransferCount;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct JobObjectBasicLimitInformation
        {
            public long PerProcessUserTimeLimit;
            public long PerJobUserTimeLimit;
            public uint LimitFlags;
            public UIntPtr MinimumWorkingSetSize;
            public UIntPtr MaximumWorkingSetSize;
            public uint ActiveProcessLimit;
            public UIntPtr Affinity;
            public uint PriorityClass;
            public uint SchedulingClass;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct JobObjectExtendedLimitInformation
        {
            public JobObjectBasicLimitInformation BasicLimitInformation;
            public IoCounters IoInfo;
            public UIntPtr ProcessMemoryLimit;
            public UIntPtr JobMemoryLimit;
            public UIntPtr PeakProcessMemoryUsed;
            public UIntPtr PeakJobMemoryUsed;
        }

        // Only games are measured. A process counts as a game when it draws a
        // fullscreen or borderless window that covers a whole monitor, or when it runs
        // from a game library folder (Steam, Epic, GOG, Xbox and so on). Ordinary
        // desktop apps that happen to present frames are ignored.
        private bool IsGameProcess(int processId)
        {
            if (processId <= 0) return false;
            DateTime nowUtc = DateTime.UtcNow;
            GameCheck check;
            if (_gameChecks.TryGetValue(processId, out check) && nowUtc < check.CheckedUtc.AddMilliseconds(2000))
                return check.IsGame;
            if (check == null)
            {
                if (_gameChecks.Count > 256) _gameChecks.Clear();
                check = new GameCheck();
                check.InGameLibrary = IsInGameLibrary(GetProcessPath(processId));
                _gameChecks[processId] = check;
            }
            check.IsGame = check.InGameLibrary || HasFullscreenWindow(processId);
            check.CheckedUtc = nowUtc;
            return check.IsGame;
        }

        private static bool IsInGameLibrary(string path)
        {
            if (String.IsNullOrWhiteSpace(path)) return false;
            string lower = path.ToLowerInvariant();
            foreach (string folder in GameLibraryFolders)
            {
                if (lower.Contains(folder)) return true;
            }
            return false;
        }

        private static string GetProcessPath(int processId)
        {
            IntPtr handle = OpenProcess(ProcessQueryLimitedInformation, false, (uint)processId);
            if (handle == IntPtr.Zero) return "";
            try
            {
                StringBuilder buffer = new StringBuilder(1024);
                uint size = (uint)buffer.Capacity;
                return QueryFullProcessImageName(handle, 0, buffer, ref size) ? buffer.ToString() : "";
            }
            catch
            {
                return "";
            }
            finally
            {
                CloseHandle(handle);
            }
        }

        private static bool HasFullscreenWindow(int processId)
        {
            bool found = false;
            try
            {
                EnumWindows(delegate (IntPtr window, IntPtr parameter)
                {
                    uint owner;
                    GetWindowThreadProcessId(window, out owner);
                    if (owner != (uint)processId || !IsWindowVisible(window) || IsIconic(window))
                        return true;
                    // A maximized desktop app keeps its title bar; fullscreen and borderless
                    // games do not.
                    int style = GetWindowLong(window, GwlStyle);
                    if ((style & WsCaption) == WsCaption)
                        return true;
                    WindowRect rect;
                    if (!GetWindowRect(window, out rect))
                        return true;
                    IntPtr monitor = MonitorFromWindow(window, MonitorDefaultToNearest);
                    MonitorInfo info = new MonitorInfo();
                    info.Size = Marshal.SizeOf(typeof(MonitorInfo));
                    if (monitor == IntPtr.Zero || !GetMonitorInfo(monitor, ref info))
                        return true;
                    if (rect.Left <= info.Monitor.Left && rect.Top <= info.Monitor.Top &&
                        rect.Right >= info.Monitor.Right && rect.Bottom >= info.Monitor.Bottom)
                    {
                        found = true;
                        return false;
                    }
                    return true;
                }, IntPtr.Zero);
            }
            catch
            {
                return false;
            }
            return found;
        }

        private sealed class GameCheck
        {
            public bool InGameLibrary;
            public bool IsGame;
            public DateTime CheckedUtc = DateTime.MinValue;
        }

        private delegate bool EnumWindowsProc(IntPtr window, IntPtr parameter);
        private const uint ProcessQueryLimitedInformation = 0x1000;
        private const int GwlStyle = -16;
        private const int WsCaption = 0x00C00000;
        private const uint MonitorDefaultToNearest = 2;

        [StructLayout(LayoutKind.Sequential)]
        private struct WindowRect
        {
            public int Left;
            public int Top;
            public int Right;
            public int Bottom;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct MonitorInfo
        {
            public int Size;
            public WindowRect Monitor;
            public WindowRect Work;
            public uint Flags;
        }

        [DllImport("user32.dll")]
        private static extern bool EnumWindows(EnumWindowsProc callback, IntPtr parameter);

        [DllImport("user32.dll")]
        private static extern bool IsWindowVisible(IntPtr window);

        [DllImport("user32.dll")]
        private static extern bool IsIconic(IntPtr window);

        [DllImport("user32.dll")]
        private static extern int GetWindowLong(IntPtr window, int index);

        [DllImport("user32.dll")]
        private static extern bool GetWindowRect(IntPtr window, out WindowRect rect);

        [DllImport("user32.dll")]
        private static extern IntPtr MonitorFromWindow(IntPtr window, uint flags);

        [DllImport("user32.dll")]
        private static extern bool GetMonitorInfo(IntPtr monitor, ref MonitorInfo info);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern IntPtr OpenProcess(uint access, bool inheritHandle, uint processId);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder name, ref uint size);

        [DllImport("user32.dll")]
        private static extern IntPtr GetForegroundWindow();

        [DllImport("user32.dll")]
        private static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr CreateJobObject(IntPtr securityAttributes, string name);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool SetInformationJobObject(IntPtr job, int informationClass, ref JobObjectExtendedLimitInformation information, uint informationLength);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr handle);

        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
        private static extern uint QueryAllTraces([In, Out] IntPtr[] propertyArray, uint propertyArrayCount, out uint sessionCount);

        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
        private static extern uint ControlTrace(ulong traceHandle, string instanceName, IntPtr properties, uint controlCode);
    }
}
