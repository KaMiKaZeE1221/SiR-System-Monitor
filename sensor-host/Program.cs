using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using HidSharp;
using LibreHardwareMonitor.Hardware;

namespace SiR.SensorHost
{
    internal sealed class SensorRecord
    {
        public string id { get; set; }
        public string name { get; set; }
        public object value { get; set; }
        public string units { get; set; }
        public string group { get; set; }
        public string provider { get; set; }
        public string hardwareType { get; set; }
        public string sensorType { get; set; }
        public bool defaultEnabled { get; set; }
    }

    internal sealed class Snapshot
    {
        public long timestamp { get; set; }
        public List<SensorRecord> sensors { get; set; }
        public List<FanControlCapability> fanControls { get; set; }
        public Dictionary<string, object> diagnostics { get; set; }
    }

    internal sealed class FanControlCapability
    {
        public string id { get; set; }
        public string name { get; set; }
        public string hardwareName { get; set; }
        public string hardwareType { get; set; }
        public string backend { get; set; }
        public double minSoftwareValue { get; set; }
        public double maxSoftwareValue { get; set; }
        public double? softwareValue { get; set; }
        public double? currentValue { get; set; }
        public string controlMode { get; set; }
        public string relatedFanSensorId { get; set; }
        public double? relatedFanRpm { get; set; }
        public bool protectedDevice { get; set; }
        public bool available { get; set; }
        public string status { get; set; }
        public double? requestedPercent { get; set; }
        public double? sourceTemperature { get; set; }
    }

    internal sealed class FanCurvePoint
    {
        public double temperature { get; set; }
        public double percent { get; set; }
    }

    internal sealed class FanControlChannelConfiguration
    {
        public string controlId { get; set; }
        public string mode { get; set; }
        public double offsetPercent { get; set; }
        public double manualPercent { get; set; }
        public string primarySensorId { get; set; }
        public string secondarySensorId { get; set; }
        public string sensorMode { get; set; }
        public double minimumPercent { get; set; }
        public double hysteresis { get; set; }
        public double emergencyTemperature { get; set; }
        public List<FanCurvePoint> curvePoints { get; set; }
    }

    internal sealed class FanControlConfiguration
    {
        public bool enabled { get; set; }
        public bool? lowRpmSafetyEnabled { get; set; }
        public List<FanControlChannelConfiguration> channels { get; set; }
    }

    internal sealed class FanControlRuntimeState
    {
        public string Status;
        public double? RequestedPercent;
        public double? SourceTemperature;
    }

    internal sealed class UpdateVisitor : IVisitor
    {
        public void VisitComputer(IComputer computer)
        {
            computer.Traverse(this);
        }

        public void VisitHardware(IHardware hardware)
        {
            hardware.Update();
            foreach (IHardware subHardware in hardware.SubHardware)
                subHardware.Accept(this);
        }

        public void VisitSensor(ISensor sensor) { }
        public void VisitParameter(IParameter parameter) { }
    }

    internal sealed class CpuLoadSampler
    {
        private ulong _idle;
        private ulong _kernel;
        private ulong _user;
        private bool _hasPrevious;

        public double? Sample()
        {
            FileTime idleTime;
            FileTime kernelTime;
            FileTime userTime;
            if (!GetSystemTimes(out idleTime, out kernelTime, out userTime))
                return null;

            ulong idle = idleTime.ToUInt64();
            ulong kernel = kernelTime.ToUInt64();
            ulong user = userTime.ToUInt64();
            if (!_hasPrevious)
            {
                _idle = idle;
                _kernel = kernel;
                _user = user;
                _hasPrevious = true;
                return null;
            }

            ulong idleDelta = idle - _idle;
            ulong kernelDelta = kernel - _kernel;
            ulong userDelta = user - _user;
            ulong totalDelta = kernelDelta + userDelta;
            _idle = idle;
            _kernel = kernel;
            _user = user;

            if (totalDelta == 0)
                return null;

            double busy = 100.0 * (totalDelta - idleDelta) / totalDelta;
            return Math.Max(0.0, Math.Min(100.0, busy));
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct FileTime
        {
            public uint Low;
            public uint High;

            public ulong ToUInt64()
            {
                return ((ulong)High << 32) | Low;
            }
        }

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetSystemTimes(out FileTime idleTime, out FileTime kernelTime, out FileTime userTime);
    }

    internal sealed class ThermaltakePsuSnapshot
    {
        public string Model;
        public double AcInputVoltage;
        public double Rail12Voltage;
        public double Rail5Voltage;
        public double Rail33Voltage;
        public double Rail12Current;
        public double Rail5Current;
        public double Rail33Current;
        public double Temperature;
        public double FanRpm;

        public double Rail12Power { get { return Rail12Voltage * Rail12Current; } }
        public double Rail5Power { get { return Rail5Voltage * Rail5Current; } }
        public double Rail33Power { get { return Rail33Voltage * Rail33Current; } }
        public double TotalOutputPower { get { return Rail12Power + Rail5Power + Rail33Power; } }
    }

    internal sealed class ThermaltakePsuReader : IDisposable
    {
        private const int VendorId = 0x264A;
        private const int ProductId = 0x2329;
        private readonly object _sync = new object();
        private HidStream _stream;
        private int _inputReportLength = 65;
        private int _outputReportLength = 65;
        private string _model = "Thermaltake DPS PSU";
        private DateTime _nextOpenAttempt = DateTime.MinValue;
        private DateTime _lastReadAt = DateTime.MinValue;
        private ThermaltakePsuSnapshot _lastSnapshot;
        private bool _disposed;

        public bool IsActive
        {
            get
            {
                lock (_sync)
                {
                    return _stream != null || (_lastSnapshot != null && (DateTime.UtcNow - _lastReadAt).TotalSeconds <= 5);
                }
            }
        }

        public ThermaltakePsuSnapshot ReadSnapshot()
        {
            lock (_sync)
            {
                if (_disposed) return null;
                DateTime now = DateTime.UtcNow;
                if (_lastSnapshot != null && (now - _lastReadAt).TotalMilliseconds < 750)
                    return _lastSnapshot;

                if (_stream == null && !TryOpen(now)) return null;

                try
                {
                    ThermaltakePsuSnapshot snapshot = new ThermaltakePsuSnapshot
                    {
                        Model = _model,
                        AcInputVoltage = ReadValue(0x31, 0x33),
                        Rail12Voltage = ReadValue(0x31, 0x34),
                        Rail5Voltage = ReadValue(0x31, 0x35),
                        Rail33Voltage = ReadValue(0x31, 0x36),
                        Rail12Current = ReadValue(0x31, 0x37),
                        Rail5Current = ReadValue(0x31, 0x38),
                        Rail33Current = ReadValue(0x31, 0x39),
                        Temperature = ReadValue(0x31, 0x3A),
                        FanRpm = ReadValue(0x31, 0x3B)
                    };

                    ValidateSnapshot(snapshot);
                    _lastSnapshot = snapshot;
                    _lastReadAt = now;
                    return snapshot;
                }
                catch
                {
                    CloseStream();
                    _nextOpenAttempt = now.AddSeconds(10);
                    if (_lastSnapshot != null && (now - _lastReadAt).TotalSeconds <= 5)
                        return _lastSnapshot;
                    return null;
                }
            }
        }

        private bool TryOpen(DateTime now)
        {
            if (now < _nextOpenAttempt) return false;
            _nextOpenAttempt = now.AddSeconds(10);

            foreach (HidDevice device in DeviceList.Local.GetHidDevices(VendorId, ProductId))
            {
                HidStream stream = null;
                try
                {
                    if (!device.TryOpen(out stream) || stream == null) continue;
                    stream.ReadTimeout = 800;
                    stream.WriteTimeout = 800;
                    _stream = stream;
                    _inputReportLength = Math.Max(5, device.GetMaxInputReportLength());
                    _outputReportLength = Math.Max(3, device.GetMaxOutputReportLength());
                    byte[] modelPayload = SendCommand(0xFE, 0x31);
                    string detectedModel = Encoding.ASCII.GetString(modelPayload).Trim('\0', ' ', '\r', '\n', '\t');
                    if (!String.IsNullOrWhiteSpace(detectedModel))
                        _model = "Thermaltake " + detectedModel;
                    return true;
                }
                catch
                {
                    if (stream != null)
                    {
                        try { stream.Dispose(); } catch { }
                    }
                    _stream = null;
                }
            }
            return false;
        }

        private byte[] SendCommand(byte first, byte second)
        {
            if (_stream == null) throw new InvalidOperationException("Thermaltake PSU is not connected.");

            byte[] output = new byte[_outputReportLength];
            output[0] = 0;
            output[1] = first;
            output[2] = second;
            _stream.Write(output);

            // Other apps (e.g. SiR RGB Commander streaming fan colours) share this HID link, and Windows hands
            // their replies to every open handle. Skip reports that don't answer this command instead of failing.
            byte[] input = new byte[_inputReportLength];
            int bytesRead = 0;
            int commandOffset = -1;
            DateTime deadline = DateTime.UtcNow.AddMilliseconds(800);
            for (int attempt = 0; attempt < 32 && commandOffset < 0 && DateTime.UtcNow < deadline; attempt++)
            {
                bytesRead = _stream.Read(input);
                commandOffset = bytesRead >= 2 && input[0] == first && input[1] == second
                    ? 0
                    : (bytesRead >= 3 && input[1] == first && input[2] == second ? 1 : -1);
            }
            if (commandOffset < 0)
                throw new InvalidDataException("Unexpected Thermaltake PSU response.");

            int payloadOffset = commandOffset + 2;
            int payloadLength = Math.Max(0, bytesRead - payloadOffset);
            byte[] payload = new byte[payloadLength];
            Buffer.BlockCopy(input, payloadOffset, payload, 0, payloadLength);
            return payload;
        }

        private double ReadValue(byte first, byte second)
        {
            byte[] payload = SendCommand(first, second);
            if (payload.Length < 2) throw new InvalidDataException("Thermaltake PSU returned an incomplete value.");

            int raw = (payload[1] << 8) | payload[0];
            int exponent = (raw & 0x7800) >> 11;
            if ((raw & 0x8000) != 0) exponent -= 16;
            int fraction = raw & 0x07FF;
            return Math.Pow(2.0, exponent) * fraction;
        }

        private static void ValidateSnapshot(ThermaltakePsuSnapshot snapshot)
        {
            if (snapshot.AcInputVoltage < 50 || snapshot.AcInputVoltage > 300 ||
                snapshot.Rail12Voltage < 0 || snapshot.Rail12Voltage > 20 ||
                snapshot.Rail5Voltage < 0 || snapshot.Rail5Voltage > 10 ||
                snapshot.Rail33Voltage < 0 || snapshot.Rail33Voltage > 7 ||
                snapshot.Rail12Current < 0 || snapshot.Rail12Current > 250 ||
                snapshot.Rail5Current < 0 || snapshot.Rail5Current > 100 ||
                snapshot.Rail33Current < 0 || snapshot.Rail33Current > 100 ||
                snapshot.Temperature < -20 || snapshot.Temperature > 150 ||
                snapshot.FanRpm < 0 || snapshot.FanRpm > 10000 ||
                snapshot.TotalOutputPower < 0 || snapshot.TotalOutputPower > 3000)
                throw new InvalidDataException("Thermaltake PSU returned an implausible sensor value.");
        }

        private void CloseStream()
        {
            HidStream stream = _stream;
            _stream = null;
            if (stream != null)
            {
                try { stream.Dispose(); } catch { }
            }
        }

        public void Dispose()
        {
            lock (_sync)
            {
                _disposed = true;
                CloseStream();
            }
        }
    }

    internal sealed class SensorCollector : IDisposable
    {
        private const double DirectPsuSnapshotRetentionSeconds = 15;
        private const double FanControlHeartbeatTimeoutSeconds = 7;
        private const double FanSensorRefreshTimeoutSeconds = 7;
        private const double FanSnapshotReadGraceSeconds = 25;
        private const double FanStallFailsafeSeconds = 5;
        private const double FanStallReleaseSeconds = 10;
        private readonly bool _enhancedRequested;
        private readonly object _enhancedSync = new object();
        private readonly object _fanControlSync = new object();
        private readonly CpuLoadSampler _cpuLoad = new CpuLoadSampler();
        private readonly ThermaltakePsuReader _thermaltakePsu = new ThermaltakePsuReader();
        private readonly CorsairHidPsuReader _corsairPsu = new CorsairHidPsuReader();
        private readonly NzxtEPsuReader _nzxtEPsu = new NzxtEPsuReader();
        private readonly PresentMonFpsReader _presentMonFps = new PresentMonFpsReader();
        private readonly AmdAdlxFanController _amdAdlxFanControl = new AmdAdlxFanController();
        private readonly object _directPsuSync = new object();
        private readonly Dictionary<string, NetworkSample> _networkSamples = new Dictionary<string, NetworkSample>();
        private readonly object _wanIpLock = new object();
        private string _wanIp = "";
        private DateTime _wanIpLastAttemptUtc = DateTime.MinValue;
        private bool _wanIpRequestRunning;

        // Looks up the public address on its own background thread (never the
        // thread pool, which the host needs for sensor polling). Refreshes every
        // ten minutes after a success and retries after a minute on failure,
        // matching the Electron build.
        private string GetWanIp()
        {
            lock (_wanIpLock)
            {
                TimeSpan retryAfter = _wanIp.Length > 0 ? TimeSpan.FromMinutes(10) : TimeSpan.FromMinutes(1);
                if (!_wanIpRequestRunning && DateTime.UtcNow - _wanIpLastAttemptUtc >= retryAfter)
                {
                    _wanIpRequestRunning = true;
                    _wanIpLastAttemptUtc = DateTime.UtcNow;
                    Thread worker = new Thread(FetchWanIp);
                    worker.IsBackground = true;
                    worker.Name = "WanIpLookup";
                    worker.Start();
                }
                return _wanIp;
            }
        }

        private void FetchWanIp()
        {
            string value = null;
            try
            {
                ServicePointManager.SecurityProtocol |= (SecurityProtocolType)3072; // TLS 1.2
                HttpWebRequest request = (HttpWebRequest)WebRequest.Create("https://api.ipify.org");
                request.Timeout = 5000;
                request.ReadWriteTimeout = 5000;
                request.UserAgent = "SiR-System-Monitor";
                using (WebResponse response = request.GetResponse())
                using (StreamReader reader = new StreamReader(response.GetResponseStream()))
                {
                    string text = reader.ReadToEnd().Trim();
                    IPAddress parsed;
                    if (text.Length > 0 && text.Length <= 64 && IPAddress.TryParse(text, out parsed))
                        value = text;
                }
            }
            catch
            {
                // Offline or blocked; keep the last known value and retry later.
            }
            lock (_wanIpLock)
            {
                if (value != null) _wanIp = value;
                _wanIpRequestRunning = false;
            }
        }
        private readonly HashSet<string> _validatedCpuPowerSensorIds = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> _unavailableCpuPowerDomains = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> _claimedFanControlIds = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, ISensor> _claimedFanControlSensors = new Dictionary<string, ISensor>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, double> _lastFanControlPercent = new Dictionary<string, double>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, double> _lastFanControlOffsetPercent = new Dictionary<string, double>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, double> _lastFanControlTemperature = new Dictionary<string, double>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, DateTime> _lastFanControlAppliedAt = new Dictionary<string, DateTime>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, DateTime> _fanStallStartedAt = new Dictionary<string, DateTime>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, FanControlRuntimeState> _fanControlRuntime = new Dictionary<string, FanControlRuntimeState>(StringComparer.OrdinalIgnoreCase);
        private Dictionary<string, ISensor> _latestFanSensorMap = new Dictionary<string, ISensor>(StringComparer.OrdinalIgnoreCase);
        private DateTime _lastFanSensorRefreshAt = DateTime.MinValue;
        private int _snapshotReadInProgress;
        private long _snapshotReadStartedAtUtcTicks;
        private readonly UpdateVisitor _updateVisitor = new UpdateVisitor();
        private PerformanceCounter _memoryReadActivity;
        private PerformanceCounter _memoryWriteActivity;
        private List<SensorRecord> _cachedDriveSensors = new List<SensorRecord>();
        private DateTime _lastDriveSample = DateTime.MinValue;
        private Computer _processorComputer;
        private Computer _graphicsComputer;
        private Computer _boardComputer;
        private Computer _peripheralComputer;
        private ThermaltakePsuSnapshot _thermaltakePsuSnapshot;
        private DigitalPsuSnapshot _corsairPsuSnapshot;
        private DigitalPsuSnapshot _nzxtPsuSnapshot;
        private DateTime _thermaltakePsuSnapshotAt = DateTime.MinValue;
        private DateTime _corsairPsuSnapshotAt = DateTime.MinValue;
        private DateTime _nzxtPsuSnapshotAt = DateTime.MinValue;
        private bool _thermaltakePsuPollRunning;
        private bool _corsairPsuPollRunning;
        private bool _nzxtPsuPollRunning;
        private DateTime _nextThermaltakePsuPoll = DateTime.MinValue;
        private DateTime _nextCorsairPsuPoll = DateTime.MinValue;
        private DateTime _nextNzxtPsuPoll = DateTime.MinValue;
        private string _enhancedWarning;
        private bool _enhancedProcessorInitializing;
        private bool _enhancedGraphicsInitializing;
        private bool _enhancedBoardInitializing;
        private bool _enhancedPeripheralInitializing;
        private bool _remainingEnhancedPhasesQueued;
        private readonly bool _hardwareAccessDriverInstalled;
        private readonly string _hardwareAccessDriverVersion;
        private FanControlConfiguration _fanControlConfiguration = new FanControlConfiguration { enabled = false, channels = new List<FanControlChannelConfiguration>() };
        private DateTime _lastFanControlHeartbeat = DateTime.MinValue;
        private DateTime _lastFanControlEvaluation = DateTime.MinValue;
        private Timer _fanControlTimer;
        private volatile bool _disposed;

        public SensorCollector(bool enhancedRequested)
        {
            _enhancedRequested = enhancedRequested;
            HardwareDeviceCatalog.Validate();
            PsuProtocolMath.Validate();
            try
            {
                _hardwareAccessDriverInstalled = LibreHardwareMonitor.PawnIo.PawnIo.IsInstalled;
                Version driverVersion = LibreHardwareMonitor.PawnIo.PawnIo.Version;
                _hardwareAccessDriverVersion = driverVersion == null ? "" : driverVersion.ToString();
            }
            catch
            {
                _hardwareAccessDriverInstalled = false;
                _hardwareAccessDriverVersion = "";
            }
            _cpuLoad.Sample();
            ThreadPool.QueueUserWorkItem(delegate { InitializeMemoryCounters(); });
            if (enhancedRequested)
            {
                _enhancedProcessorInitializing = true;
                _enhancedGraphicsInitializing = true;
                _enhancedBoardInitializing = true;
                _enhancedPeripheralInitializing = true;
                ThreadPool.QueueUserWorkItem(delegate { InitializeEnhancedHardware("processor"); });
                ThreadPool.QueueUserWorkItem(delegate { InitializeEnhancedHardware("peripheral"); });
                _fanControlTimer = new Timer(FanControlTimerTick, null, 1000, 1000);
            }
            QueueDirectPsuPolls();
        }

        private void InitializeMemoryCounters()
        {
            PerformanceCounter reads = CreateMemoryCounter("Page Faults/sec", "Pages Input/sec");
            PerformanceCounter writes = CreateMemoryCounter("Write Copies/sec", "Pages Output/sec");
            lock (_enhancedSync)
            {
                if (_disposed)
                {
                    if (reads != null) reads.Dispose();
                    if (writes != null) writes.Dispose();
                }
                else
                {
                    _memoryReadActivity = reads;
                    _memoryWriteActivity = writes;
                }
            }
        }

        private static PerformanceCounter CreateMemoryCounter(params string[] counterNames)
        {
            foreach (string counterName in counterNames)
            {
                PerformanceCounter counter = null;
                try
                {
                    counter = new PerformanceCounter("Memory", counterName, true);
                    counter.NextValue();
                    return counter;
                }
                catch
                {
                    if (counter != null) counter.Dispose();
                }
            }
            return null;
        }

        public Snapshot ReadSnapshot()
        {
            Interlocked.Exchange(ref _snapshotReadStartedAtUtcTicks, DateTime.UtcNow.Ticks);
            Interlocked.Exchange(ref _snapshotReadInProgress, 1);
            try
            {
            List<SensorRecord> sensors = new List<SensorRecord>();
            List<FanControlCapability> fanControls = new List<FanControlCapability>();
            AddCpuAndMemorySensors(sensors);
            PresentMonFpsSnapshot presentMonSnapshot = AddPresentMonFpsSensors(sensors);
            QueueDirectPsuPolls();
            ThermaltakePsuSnapshot thermaltakeSnapshot;
            DigitalPsuSnapshot corsairSnapshot;
            DigitalPsuSnapshot nzxtSnapshot;
            lock (_directPsuSync)
            {
                thermaltakeSnapshot = IsFreshDirectPsuSnapshot(_thermaltakePsuSnapshotAt) ? _thermaltakePsuSnapshot : null;
                corsairSnapshot = IsFreshDirectPsuSnapshot(_corsairPsuSnapshotAt) ? _corsairPsuSnapshot : null;
                nzxtSnapshot = IsFreshDirectPsuSnapshot(_nzxtPsuSnapshotAt) ? _nzxtPsuSnapshot : null;
            }
            AddThermaltakePsuSensors(sensors, thermaltakeSnapshot);
            AddDigitalPsuSensors(sensors, corsairSnapshot, "corsair");
            AddDigitalPsuSensors(sensors, nzxtSnapshot, "nzxt_e");
            AddDriveSensors(sensors);
            AddNetworkSensors(sensors);

            int standardCount = sensors.Count;
            int enhancedCount = AddEnhancedSensors(sensors, fanControls);
            UpdateOverallCpuClockFromEnhancedSensors(sensors);

            Dictionary<string, object> diagnostics = new Dictionary<string, object>();
            diagnostics["enhancedRequested"] = _enhancedRequested;
            bool coreAvailable = _processorComputer != null || _graphicsComputer != null || _boardComputer != null;
            bool coreInitializing = _enhancedProcessorInitializing || _enhancedGraphicsInitializing || _enhancedBoardInitializing;
            diagnostics["enhancedAvailable"] = coreAvailable || _peripheralComputer != null;
            diagnostics["enhancedInitializing"] = coreInitializing || _enhancedPeripheralInitializing;
            diagnostics["enhancedCoreAvailable"] = coreAvailable;
            diagnostics["enhancedCoreInitializing"] = coreInitializing;
            diagnostics["enhancedProcessorAvailable"] = _processorComputer != null;
            diagnostics["enhancedGraphicsAvailable"] = _graphicsComputer != null;
            diagnostics["enhancedBoardAvailable"] = _boardComputer != null;
            diagnostics["enhancedPeripheralAvailable"] = _peripheralComputer != null;
            diagnostics["enhancedPeripheralInitializing"] = _enhancedPeripheralInitializing;
            diagnostics["standardSensorCount"] = standardCount;
            diagnostics["enhancedSensorCount"] = enhancedCount;
            diagnostics["hardwareRefreshMs"] = Math.Round(_lastHardwareRefreshMs, 1);
            diagnostics["hardwareSkipped"] = _lastHardwareSkipped;
            diagnostics["workingSetBytes"] = Process.GetCurrentProcess().WorkingSet64;
            diagnostics["directPsuDeviceIdsSupported"] = HardwareDeviceCatalog.DirectPsuDeviceIdCount;
            diagnostics["directPsuProtocolsSupported"] = HardwareDeviceCatalog.DirectPsuProtocolCount;
            diagnostics["enhancedHardwareFamilies"] = HardwareDeviceCatalog.CommonEnhancedFamilies;
            diagnostics["hardwareAccessDriverInstalled"] = _hardwareAccessDriverInstalled;
            diagnostics["hardwareAccessDriverVersion"] = _hardwareAccessDriverVersion;
            diagnostics["fanControlAvailable"] = fanControls.Any(control => control.available);
            diagnostics["fanControlCount"] = fanControls.Count(control => control.available);
            diagnostics["fanControlProtectedCount"] = fanControls.Count(control => control.protectedDevice);
            diagnostics["fanControlActiveCount"] = fanControls.Count(control =>
                String.Equals(control.controlMode, "Software", StringComparison.OrdinalIgnoreCase));
            diagnostics["amdAdlxFanControlAvailable"] = fanControls.Any(control =>
                String.Equals(control.backend, "AMD ADLX", StringComparison.OrdinalIgnoreCase) && control.available);
            if (!String.IsNullOrWhiteSpace(_amdAdlxFanControl.LastError))
                diagnostics["amdAdlxFanControlError"] = _amdAdlxFanControl.LastError;
            diagnostics["intelCpuDetected"] = sensors.Any(sensor =>
                String.Equals(sensor.hardwareType, "Cpu", StringComparison.OrdinalIgnoreCase) &&
                (sensor.name ?? "").IndexOf("intel", StringComparison.OrdinalIgnoreCase) >= 0);
            diagnostics["cpuPackagePowerAvailable"] = sensors.Any(sensor =>
                String.Equals(sensor.group, "cpu", StringComparison.OrdinalIgnoreCase) &&
                String.Equals(sensor.sensorType, "Power", StringComparison.OrdinalIgnoreCase) &&
                (sensor.name ?? "").IndexOf("package", StringComparison.OrdinalIgnoreCase) >= 0 &&
                IsPositiveSensorValue(sensor.value));
            diagnostics["unavailableCpuPowerDomains"] = _unavailableCpuPowerDomains.OrderBy(name => name).ToArray();
            diagnostics["nativeFpsAvailable"] = _presentMonFps.IsAvailable;
            diagnostics["nativeFpsRunning"] = _presentMonFps.IsRunning;
            diagnostics["nativeFpsPaused"] = _presentMonFps.IsPaused;
            diagnostics["nativeFpsApplication"] = presentMonSnapshot == null ? "" : presentMonSnapshot.Application;
            diagnostics["nativeFpsProcessId"] = presentMonSnapshot == null ? 0 : presentMonSnapshot.ProcessId;
            diagnostics["nativeFpsGpuVendor"] = _presentMonFps.GpuVendor;
            diagnostics["nativeFpsCaptureMethod"] = _presentMonFps.CaptureMethod;
            diagnostics["nativeFpsCapturedFrameCount"] = _presentMonFps.CapturedFrameCount;
            diagnostics["nativeFpsCaptureRecoveries"] = _presentMonFps.CaptureRecoveryCount;
            diagnostics["nativeFrameGenerationTrackingRunning"] = _presentMonFps.IsFrameGenerationTrackingRunning;
            diagnostics["nativeFrameGenerationActive"] = presentMonSnapshot != null && presentMonSnapshot.FrameGenerationActive;
            diagnostics["nativeFrameGenerationMethod"] = presentMonSnapshot == null ? "" : presentMonSnapshot.FrameGenerationMethod;
            diagnostics["nativeGeneratedFps"] = presentMonSnapshot == null ? 0 : presentMonSnapshot.GeneratedFramesPerSecond;
            diagnostics["nativeDisplayedFps"] = presentMonSnapshot == null ? 0 : presentMonSnapshot.DisplayedFramesPerSecond;
            if (!String.IsNullOrWhiteSpace(_presentMonFps.FrameGenerationError))
                diagnostics["nativeFrameGenerationError"] = _presentMonFps.FrameGenerationError;
            diagnostics["nativeFpsRecoveredTraceSessions"] = _presentMonFps.RecoveredTraceSessions;
            if (!String.IsNullOrWhiteSpace(_presentMonFps.LastError))
                diagnostics["nativeFpsError"] = _presentMonFps.LastError;
            if (!String.IsNullOrWhiteSpace(_presentMonFps.LastWarning))
                diagnostics["nativeFpsWarning"] = _presentMonFps.LastWarning;
            if (!String.IsNullOrWhiteSpace(_enhancedWarning))
                diagnostics["warning"] = _enhancedWarning;

            return new Snapshot
            {
                timestamp = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),
                sensors = sensors,
                fanControls = fanControls,
                diagnostics = diagnostics
            };
            }
            finally
            {
                Interlocked.Exchange(ref _snapshotReadInProgress, 0);
            }
        }

        // Sensor ids the app is using (null = all). Hardware with none of them, or of
        // the fan channels' sources and controls, is only refreshed every IdleHardwareRefresh.
        private HashSet<string> _activeSensorIds;
        private readonly object _activeSensorSync = new object();
        private readonly Dictionary<IHardware, DateTime> _hardwareLastUpdate = new Dictionary<IHardware, DateTime>();
        private static readonly TimeSpan IdleHardwareRefresh = TimeSpan.FromSeconds(30);
        private int _lastHardwareSkipped;
        private double _lastHardwareRefreshMs;

        public void UpdateActiveSensorIds(IEnumerable<string> ids)
        {
            lock (_activeSensorSync)
                _activeSensorIds = ids == null ? null : new HashSet<string>(ids, StringComparer.OrdinalIgnoreCase);
        }

        private HashSet<string> CurrentWantedSensorIds()
        {
            HashSet<string> wanted;
            lock (_activeSensorSync)
            {
                if (_activeSensorIds == null) return null;
                wanted = new HashSet<string>(_activeSensorIds, StringComparer.OrdinalIgnoreCase);
            }
            lock (_fanControlSync)
            {
                if (_fanControlConfiguration != null && _fanControlConfiguration.channels != null)
                {
                    foreach (FanControlChannelConfiguration channel in _fanControlConfiguration.channels)
                    {
                        if (channel == null) continue;
                        if (!String.IsNullOrWhiteSpace(channel.controlId)) wanted.Add(channel.controlId.Trim());
                        if (!String.IsNullOrWhiteSpace(channel.primarySensorId)) wanted.Add(channel.primarySensorId.Trim());
                        if (!String.IsNullOrWhiteSpace(channel.secondarySensorId)) wanted.Add(channel.secondarySensorId.Trim());
                    }
                }
                foreach (string claimed in _claimedFanControlIds)
                    wanted.Add(claimed);
            }
            return wanted;
        }

        private void UpdateComputerSelectively(Computer computer, HashSet<string> wanted)
        {
            if (wanted == null)
            {
                computer.Accept(_updateVisitor);
                return;
            }
            DateTime now = DateTime.UtcNow;
            foreach (IHardware hardware in computer.Hardware)
                UpdateHardwareSelectively(hardware, wanted, now);
        }

        private void UpdateHardwareSelectively(IHardware hardware, HashSet<string> wanted, DateTime now)
        {
            DateTime last;
            bool due = !_hardwareLastUpdate.TryGetValue(hardware, out last) || now - last >= IdleHardwareRefresh;
            // CPU hardware feeds derived readings (overall clock, bus clock), so it always refreshes.
            if (due || hardware.HardwareType == HardwareType.Cpu || HardwareTreeHasWantedSensor(hardware, wanted))
            {
                hardware.Update();
                _hardwareLastUpdate[hardware] = now;
            }
            else
            {
                _lastHardwareSkipped++;
            }
            foreach (IHardware subHardware in hardware.SubHardware)
                UpdateHardwareSelectively(subHardware, wanted, now);
        }

        private static bool HardwareTreeHasWantedSensor(IHardware hardware, HashSet<string> wanted)
        {
            foreach (ISensor sensor in hardware.Sensors)
            {
                if (wanted.Contains(SensorId(sensor)) || wanted.Contains(sensor.Identifier.ToString()))
                    return true;
            }
            foreach (IHardware subHardware in hardware.SubHardware)
            {
                if (HardwareTreeHasWantedSensor(subHardware, wanted))
                    return true;
            }
            return false;
        }

        public void UpdateFanControlConfiguration(FanControlConfiguration configuration)
        {
            lock (_fanControlSync)
            {
                _fanControlConfiguration = NormalizeFanControlConfiguration(configuration);
                _lastFanControlHeartbeat = DateTime.UtcNow;
            }
        }

        public bool RestoreFanControlsForShutdown(out string error)
        {
            lock (_fanControlSync)
            {
                RestoreAllFanControlsLocked(
                    _latestFanSensorMap,
                    "Returned to BIOS: app is closing.");

                string amdRestoreError;
                bool amdRestored = _amdAdlxFanControl.TryResetAll(out amdRestoreError);
                if (_claimedFanControlIds.Count > 0 || !amdRestored)
                {
                    List<string> failures = new List<string>();
                    if (_claimedFanControlIds.Count > 0)
                        failures.Add("Unable to release: " + String.Join(", ", _claimedFanControlIds));
                    if (!amdRestored && !String.IsNullOrWhiteSpace(amdRestoreError))
                        failures.Add(amdRestoreError);
                    error = String.Join("; ", failures);
                    return false;
                }

                _fanControlConfiguration = new FanControlConfiguration
                {
                    enabled = false,
                    channels = new List<FanControlChannelConfiguration>()
                };
                error = "";
                return true;
            }
        }

        private void QueueDirectPsuPolls()
        {
            QueueThermaltakePsuPoll();
            QueueCorsairPsuPoll();
            QueueNzxtPsuPoll();
        }

        private void QueueThermaltakePsuPoll()
        {
            lock (_directPsuSync)
            {
                DateTime now = DateTime.UtcNow;
                if (_disposed || _thermaltakePsuPollRunning || now < _nextThermaltakePsuPoll) return;
                _thermaltakePsuPollRunning = true;
            }
            ThreadPool.QueueUserWorkItem(delegate
            {
                ThermaltakePsuSnapshot snapshot = null;
                try { snapshot = _thermaltakePsu.ReadSnapshot(); } catch { }
                lock (_directPsuSync)
                {
                    if (!_disposed && snapshot != null)
                    {
                        _thermaltakePsuSnapshot = snapshot;
                        _thermaltakePsuSnapshotAt = DateTime.UtcNow;
                    }
                    _thermaltakePsuPollRunning = false;
                    _nextThermaltakePsuPoll = DateTime.UtcNow.AddMilliseconds(750);
                }
            });
        }

        private void QueueCorsairPsuPoll()
        {
            lock (_directPsuSync)
            {
                DateTime now = DateTime.UtcNow;
                if (_disposed || _corsairPsuPollRunning || now < _nextCorsairPsuPoll) return;
                _corsairPsuPollRunning = true;
            }
            ThreadPool.QueueUserWorkItem(delegate
            {
                DigitalPsuSnapshot snapshot = null;
                try { snapshot = _corsairPsu.ReadSnapshot(); } catch { }
                lock (_directPsuSync)
                {
                    if (!_disposed && snapshot != null)
                    {
                        _corsairPsuSnapshot = snapshot;
                        _corsairPsuSnapshotAt = DateTime.UtcNow;
                    }
                    _corsairPsuPollRunning = false;
                    _nextCorsairPsuPoll = DateTime.UtcNow.AddMilliseconds(750);
                }
            });
        }

        private void QueueNzxtPsuPoll()
        {
            lock (_directPsuSync)
            {
                DateTime now = DateTime.UtcNow;
                if (_disposed || _nzxtPsuPollRunning || now < _nextNzxtPsuPoll) return;
                _nzxtPsuPollRunning = true;
            }
            ThreadPool.QueueUserWorkItem(delegate
            {
                DigitalPsuSnapshot snapshot = null;
                try { snapshot = _nzxtEPsu.ReadSnapshot(); } catch { }
                lock (_directPsuSync)
                {
                    if (!_disposed && snapshot != null)
                    {
                        _nzxtPsuSnapshot = snapshot;
                        _nzxtPsuSnapshotAt = DateTime.UtcNow;
                    }
                    _nzxtPsuPollRunning = false;
                    _nextNzxtPsuPoll = DateTime.UtcNow.AddMilliseconds(750);
                }
            });
        }

        private static bool IsFreshDirectPsuSnapshot(DateTime sampledAt)
        {
            return sampledAt != DateTime.MinValue &&
                   (DateTime.UtcNow - sampledAt).TotalSeconds <= DirectPsuSnapshotRetentionSeconds;
        }

        private void InitializeEnhancedHardware(string phase)
        {
            Computer computer = null;
            try
            {
                if (phase == "processor")
                {
                    computer = new Computer
                    {
                        IsCpuEnabled = true,
                        IsMemoryEnabled = true
                    };
                }
                else if (phase == "graphics")
                {
                    computer = new Computer
                    {
                        IsGpuEnabled = true
                    };
                }
                else if (phase == "board")
                {
                    computer = new Computer
                    {
                        IsMotherboardEnabled = true,
                        IsControllerEnabled = true,
                        IsPsuEnabled = true
                    };
                }
                else
                {
                    computer = new Computer
                    {
                        IsNetworkEnabled = true,
                        IsStorageEnabled = true
                    };
                }
                computer.Open();
                lock (_enhancedSync)
                {
                    if (_disposed)
                    {
                        try { computer.Close(); } catch { }
                    }
                    else
                    {
                        if (phase == "processor") _processorComputer = computer;
                        else if (phase == "graphics") _graphicsComputer = computer;
                        else if (phase == "board") _boardComputer = computer;
                        else _peripheralComputer = computer;
                    }
                    SetEnhancedPhaseInitializing(phase, false);
                }
            }
            catch (Exception error)
            {
                if (computer != null)
                {
                    try { computer.Close(); } catch { }
                }
                lock (_enhancedSync)
                {
                    string warning = phase + " discovery failed: " + error.GetType().Name + ": " + error.Message;
                    _enhancedWarning = String.IsNullOrWhiteSpace(_enhancedWarning)
                        ? warning
                        : _enhancedWarning + " | " + warning;
                    SetEnhancedPhaseInitializing(phase, false);
                }
            }
            finally
            {
                if (phase == "processor") QueueRemainingEnhancedPhases();
            }
        }

        private void QueueRemainingEnhancedPhases()
        {
            lock (_enhancedSync)
            {
                if (_disposed || _remainingEnhancedPhasesQueued) return;
                _remainingEnhancedPhasesQueued = true;
            }
            ThreadPool.QueueUserWorkItem(delegate { InitializeEnhancedHardware("graphics"); });
            ThreadPool.QueueUserWorkItem(delegate { InitializeEnhancedHardware("board"); });
        }

        private void SetEnhancedPhaseInitializing(string phase, bool initializing)
        {
            if (phase == "processor") _enhancedProcessorInitializing = initializing;
            else if (phase == "graphics") _enhancedGraphicsInitializing = initializing;
            else if (phase == "board") _enhancedBoardInitializing = initializing;
            else _enhancedPeripheralInitializing = initializing;
        }

        private void AddCpuAndMemorySensors(List<SensorRecord> sensors)
        {
            double? cpuLoad = _cpuLoad.Sample();
            if (cpuLoad.HasValue)
                sensors.Add(MakeSensor("builtin_os_cpu_load", "CPU Load", Math.Round(cpuLoad.Value, 2), "%", "cpu", "OperatingSystem", "Load"));

            double? cpuClockMhz = ReadAverageCpuClockMhz();
            if (cpuClockMhz.HasValue)
                sensors.Add(MakeSensor("builtin_os_cpu_clock_speed", "CPU Clock Speed", Math.Round(cpuClockMhz.Value, 2), "MHz", "cpu", "OperatingSystem", "Clock"));

            MemoryStatus memory = new MemoryStatus();
            memory.Length = (uint)Marshal.SizeOf(typeof(MemoryStatus));
            if (GlobalMemoryStatusEx(ref memory))
            {
                double totalGb = BytesToGb(memory.TotalPhysical);
                double availableGb = BytesToGb(memory.AvailablePhysical);
                double usedGb = Math.Max(0, totalGb - availableGb);
                sensors.Add(MakeSensor("builtin_os_memory_load", "Memory Usage", memory.MemoryLoad, "%", "ram", "OperatingSystem", "Load"));
                sensors.Add(MakeSensor("builtin_os_memory_used", "Memory Used", Math.Round(usedGb, 3), "GB", "ram", "OperatingSystem", "Data"));
                sensors.Add(MakeSensor("builtin_os_memory_available", "Memory Available", Math.Round(availableGb, 3), "GB", "ram", "OperatingSystem", "Data"));
            }

            double readRate = 0;
            double writeRate = 0;
            try
            {
                double pageSize = Math.Max(1, Environment.SystemPageSize);
                if (_memoryReadActivity != null)
                    readRate = Math.Max(0, Convert.ToDouble(_memoryReadActivity.NextValue())) * pageSize;
                if (_memoryWriteActivity != null)
                    writeRate = Math.Max(0, Convert.ToDouble(_memoryWriteActivity.NextValue())) * pageSize;
            }
            catch
            {
                // Performance counters can be unavailable on stripped-down Windows installations.
            }
            sensors.Add(MakeSensor("builtin_os_memory_read_rate", "Memory Read Speed", Math.Round(readRate, 2), "B/s", "ram", "OperatingSystem", "Throughput"));
            sensors.Add(MakeSensor("builtin_os_memory_write_rate", "Memory Write Speed", Math.Round(writeRate, 2), "B/s", "ram", "OperatingSystem", "Throughput"));
        }

        private static void AddThermaltakePsuSensors(List<SensorRecord> sensors, ThermaltakePsuSnapshot snapshot)
        {
            if (snapshot == null) return;

            string model = String.IsNullOrWhiteSpace(snapshot.Model) ? "Thermaltake PSU" : snapshot.Model;
            sensors.Add(MakeSensor("builtin_thermaltake_psu_ac_input_voltage", model + " AC Input Voltage", Math.Round(snapshot.AcInputVoltage, 3), "V", "psu", "Psu", "Voltage"));
            AddThermaltakeRailSensors(sensors, model, "12v", "+12V", snapshot.Rail12Voltage, snapshot.Rail12Current, snapshot.Rail12Power);
            AddThermaltakeRailSensors(sensors, model, "5v", "+5V", snapshot.Rail5Voltage, snapshot.Rail5Current, snapshot.Rail5Power);
            AddThermaltakeRailSensors(sensors, model, "3v3", "+3.3V", snapshot.Rail33Voltage, snapshot.Rail33Current, snapshot.Rail33Power);
            sensors.Add(MakeSensor("builtin_thermaltake_psu_output_power", model + " Output Power", Math.Round(snapshot.TotalOutputPower, 3), "W", "psu", "Psu", "Power"));
            sensors.Add(MakeSensor("builtin_thermaltake_psu_temperature", model + " Temperature", Math.Round(snapshot.Temperature, 2), "C", "psu", "Psu", "Temperature"));
            sensors.Add(MakeSensor("builtin_thermaltake_psu_fan", model + " Fan", Math.Round(snapshot.FanRpm, 0), "RPM", "psu", "Psu", "Fan"));
        }

        private static void AddThermaltakeRailSensors(List<SensorRecord> sensors, string model, string idPart, string railLabel, double voltage, double current, double power)
        {
            string idPrefix = "builtin_thermaltake_psu_" + idPart;
            string namePrefix = model + " " + railLabel + " Rail ";
            sensors.Add(MakeSensor(idPrefix + "_voltage", namePrefix + "Voltage", Math.Round(voltage, 4), "V", "psu", "Psu", "Voltage"));
            sensors.Add(MakeSensor(idPrefix + "_current", namePrefix + "Current", Math.Round(current, 4), "A", "psu", "Psu", "Current"));
            sensors.Add(MakeSensor(idPrefix + "_power", namePrefix + "Power", Math.Round(power, 4), "W", "psu", "Psu", "Power"));
        }

        private static void AddDigitalPsuSensors(List<SensorRecord> sensors, DigitalPsuSnapshot snapshot, string idFamily)
        {
            if (snapshot == null) return;

            string model = String.IsNullOrWhiteSpace(snapshot.Model) ? "Digital PSU" : snapshot.Model;
            string idPrefix = "builtin_" + Sanitize(idFamily) + "_psu_";
            if (snapshot.InputVoltage.HasValue)
                sensors.Add(MakeSensor(idPrefix + "input_voltage", model + " AC Input Voltage", Math.Round(snapshot.InputVoltage.Value, 3), "V", "psu", "Psu", "Voltage"));
            if (snapshot.InputCurrent.HasValue)
                sensors.Add(MakeSensor(idPrefix + "input_current", model + " AC Input Current", Math.Round(snapshot.InputCurrent.Value, 3), "A", "psu", "Psu", "Current"));

            foreach (PsuRailSnapshot rail in snapshot.Rails)
            {
                string railId = Sanitize(rail.Id);
                string namePrefix = model + " " + rail.Label + " Rail ";
                sensors.Add(MakeSensor(idPrefix + railId + "_voltage", namePrefix + "Voltage", Math.Round(rail.Voltage, 4), "V", "psu", "Psu", "Voltage"));
                sensors.Add(MakeSensor(idPrefix + railId + "_current", namePrefix + "Current", Math.Round(rail.Current, 4), "A", "psu", "Psu", "Current"));
                sensors.Add(MakeSensor(idPrefix + railId + "_power", namePrefix + "Power", Math.Round(rail.Power, 4), "W", "psu", "Psu", "Power"));
            }

            if (snapshot.TotalOutputPower.HasValue)
                sensors.Add(MakeSensor(idPrefix + "output_power", model + " Total Output Power", Math.Round(snapshot.TotalOutputPower.Value, 3), "W", "psu", "Psu", "Power"));
            if (snapshot.Temperature1.HasValue)
                sensors.Add(MakeSensor(idPrefix + "temperature", model + " Temperature", Math.Round(snapshot.Temperature1.Value, 2), "C", "psu", "Psu", "Temperature"));
            if (snapshot.Temperature2.HasValue)
                sensors.Add(MakeSensor(idPrefix + "vrm_temperature", model + " VRM Temperature", Math.Round(snapshot.Temperature2.Value, 2), "C", "psu", "Psu", "Temperature"));
            if (snapshot.FanRpm.HasValue)
                sensors.Add(MakeSensor(idPrefix + "fan", model + " Fan", Math.Round(snapshot.FanRpm.Value, 0), "RPM", "psu", "Psu", "Fan"));
        }

        private static double? ReadAverageCpuClockMhz()
        {
            int processorCount = Math.Max(1, Environment.ProcessorCount);
            int recordSize = Marshal.SizeOf(typeof(ProcessorPowerInformation));
            int bufferSize = checked(recordSize * processorCount);
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                uint status = CallNtPowerInformation(11, IntPtr.Zero, 0, buffer, (uint)bufferSize);
                if (status != 0) return null;

                double totalMhz = 0;
                int validRecords = 0;
                for (int index = 0; index < processorCount; index++)
                {
                    IntPtr recordPointer = IntPtr.Add(buffer, index * recordSize);
                    ProcessorPowerInformation information = (ProcessorPowerInformation)Marshal.PtrToStructure(recordPointer, typeof(ProcessorPowerInformation));
                    if (information.CurrentMhz == 0) continue;
                    totalMhz += information.CurrentMhz;
                    validRecords++;
                }

                return validRecords > 0 ? (double?)(totalMhz / validRecords) : null;
            }
            catch
            {
                return null;
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        private void AddDriveSensors(List<SensorRecord> sensors)
        {
            DateTime now = DateTime.UtcNow;
            if (_cachedDriveSensors.Count > 0 && (now - _lastDriveSample).TotalSeconds < 10)
            {
                sensors.AddRange(_cachedDriveSensors);
                return;
            }

            List<SensorRecord> driveSensors = new List<SensorRecord>();
            foreach (DriveInfo drive in DriveInfo.GetDrives())
            {
                try
                {
                    if (drive.DriveType != DriveType.Fixed && drive.DriveType != DriveType.Removable)
                        continue;
                    if (!drive.IsReady || drive.TotalSize <= 0)
                        continue;

                    string key = Sanitize(drive.Name.TrimEnd('\\', ':'));
                    double totalGb = BytesToGb((ulong)drive.TotalSize);
                    double freeGb = BytesToGb((ulong)drive.AvailableFreeSpace);
                    double usedGb = Math.Max(0, totalGb - freeGb);
                    double usePercent = totalGb > 0 ? (usedGb / totalGb) * 100.0 : 0;
                    string label = drive.Name.TrimEnd('\\') + " Drive";

                    driveSensors.Add(MakeSensor("builtin_os_drive_" + key + "_usage", label + " Usage", Math.Round(usePercent, 2), "%", "drives", "OperatingSystem", "Load"));
                    driveSensors.Add(MakeSensor("builtin_os_drive_" + key + "_used", label + " Used", Math.Round(usedGb, 3), "GB", "drives", "OperatingSystem", "Data"));
                    driveSensors.Add(MakeSensor("builtin_os_drive_" + key + "_free", label + " Free", Math.Round(freeGb, 3), "GB", "drives", "OperatingSystem", "Data"));
                }
                catch
                {
                    // A drive can disappear between enumeration and sampling.
                }
            }
            _cachedDriveSensors = driveSensors;
            _lastDriveSample = now;
            sensors.AddRange(_cachedDriveSensors);
        }

        private void AddNetworkSensors(List<SensorRecord> sensors)
        {
            DateTime now = DateTime.UtcNow;
            NetworkInterface[] adapters = NetworkInterface.GetAllNetworkInterfaces();
            string primaryLanIp = FindPrimaryLanIp(adapters);
            string wanIp = GetWanIp();
            sensors.Add(MakeSensor("builtin_os_network_wan_ip", "WAN IP", wanIp.Length > 0 ? wanIp : "Detecting...", "", "network", "OperatingSystem", "Address"));
            if (!String.IsNullOrWhiteSpace(primaryLanIp))
                sensors.Add(MakeSensor("builtin_os_network_lan_ip", "LAN IP", primaryLanIp, "", "network", "OperatingSystem", "Address"));

            foreach (NetworkInterface adapter in adapters)
            {
                if (adapter.OperationalStatus != OperationalStatus.Up || adapter.NetworkInterfaceType == NetworkInterfaceType.Loopback)
                    continue;

                try
                {
                    IPv4InterfaceStatistics stats = adapter.GetIPv4Statistics();
                    string key = adapter.Id ?? adapter.Name;
                    NetworkSample previous;
                    double downloadRate = 0;
                    double uploadRate = 0;
                    if (_networkSamples.TryGetValue(key, out previous))
                    {
                        double seconds = Math.Max(0.001, (now - previous.Timestamp).TotalSeconds);
                        downloadRate = Math.Max(0, stats.BytesReceived - previous.BytesReceived) / seconds;
                        uploadRate = Math.Max(0, stats.BytesSent - previous.BytesSent) / seconds;
                    }

                    _networkSamples[key] = new NetworkSample
                    {
                        Timestamp = now,
                        BytesReceived = stats.BytesReceived,
                        BytesSent = stats.BytesSent
                    };

                    string id = Sanitize(key);
                    string name = String.IsNullOrWhiteSpace(adapter.Name) ? "Network" : adapter.Name;
                    sensors.Add(MakeSensor("builtin_os_network_" + id + "_download", name + " Download Rate", Math.Round(downloadRate, 2), "B/s", "network", "OperatingSystem", "Throughput"));
                    sensors.Add(MakeSensor("builtin_os_network_" + id + "_upload", name + " Upload Rate", Math.Round(uploadRate, 2), "B/s", "network", "OperatingSystem", "Throughput"));
                }
                catch
                {
                    // Some virtual adapters do not expose IPv4 statistics.
                }
            }
        }

        private static string FindPrimaryLanIp(IEnumerable<NetworkInterface> adapters)
        {
            string fallback = null;
            foreach (NetworkInterface adapter in adapters ?? Enumerable.Empty<NetworkInterface>())
            {
                if (adapter == null || adapter.OperationalStatus != OperationalStatus.Up)
                    continue;
                if (adapter.NetworkInterfaceType == NetworkInterfaceType.Loopback || adapter.NetworkInterfaceType == NetworkInterfaceType.Tunnel)
                    continue;

                try
                {
                    IPInterfaceProperties properties = adapter.GetIPProperties();
                    string address = properties.UnicastAddresses
                        .Where(entry => entry != null && entry.Address != null && entry.Address.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork)
                        .Select(entry => entry.Address.ToString())
                        .FirstOrDefault(value => !String.IsNullOrWhiteSpace(value) && !value.StartsWith("169.254.", StringComparison.Ordinal));
                    if (String.IsNullOrWhiteSpace(address))
                        continue;

                    bool hasIpv4Gateway = properties.GatewayAddresses.Any(entry =>
                        entry != null && entry.Address != null &&
                        entry.Address.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork &&
                        !entry.Address.Equals(IPAddress.Any));
                    if (hasIpv4Gateway)
                        return address;
                    if (fallback == null)
                        fallback = address;
                }
                catch
                {
                    // Ignore adapters that disappear while their addresses are being queried.
                }
            }
            return fallback;
        }

        private int AddEnhancedSensors(List<SensorRecord> sensors, List<FanControlCapability> fanControls)
        {
            lock (_enhancedSync)
            {
                Computer[] computers = new[] { _processorComputer, _graphicsComputer, _boardComputer, _peripheralComputer }
                    .Where(computer => computer != null)
                    .ToArray();
                if (computers.Length == 0)
                    return 0;

                int before = sensors.Count;
                HashSet<string> wanted = CurrentWantedSensorIds();
                _lastHardwareSkipped = 0;
                Stopwatch refreshTimer = Stopwatch.StartNew();
                foreach (Computer computer in computers)
                {
                    string hardwareSummary = "enhanced hardware";
                    try
                    {
                        hardwareSummary = String.Join(", ", computer.Hardware
                            .Select(hardware => hardware.HardwareType.ToString())
                            .Distinct()
                            .ToArray());
                    }
                    catch { }
                    Console.Error.WriteLine("[sensor-host] refresh begin: " + hardwareSummary);
                    try
                    {
                        UpdateComputerSelectively(computer, wanted);
                    }
                    catch (Exception error)
                    {
                        _enhancedWarning = error.GetType().Name + ": " + error.Message;
                    }
                    finally
                    {
                        Console.Error.WriteLine("[sensor-host] refresh complete: " + hardwareSummary);
                    }
                }

                _lastHardwareRefreshMs = refreshTimer.Elapsed.TotalMilliseconds;
                Dictionary<string, ISensor> sensorMap = BuildEnhancedSensorMap(computers);
                lock (_fanControlSync)
                {
                    _latestFanSensorMap = sensorMap;
                    _lastFanSensorRefreshAt = DateTime.UtcNow;
                    EvaluateFanControlsLocked(sensorMap, true);
                    foreach (Computer computer in computers)
                    {
                        foreach (IHardware hardware in computer.Hardware)
                            AddHardwareTree(hardware, sensors, fanControls);
                    }
                }
                return sensors.Count - before;
            }
        }

        private static double Clamp(double value, double minimum, double maximum)
        {
            return Math.Max(minimum, Math.Min(maximum, value));
        }

        private static string SensorId(ISensor sensor)
        {
            return "builtin_lhm_" + Sanitize(sensor.Identifier.ToString());
        }

        private static bool IsAmdGpuFanControl(ISensor sensor)
        {
            return sensor != null && sensor.Hardware != null &&
                sensor.Hardware.HardwareType.ToString().Equals("GpuAmd", StringComparison.OrdinalIgnoreCase);
        }

        private static bool IsProtectedFanControl(IHardware hardware, ISensor sensor)
        {
            string name = ((hardware == null ? "" : hardware.Name) + " " + (sensor == null ? "" : sensor.Name)).ToLowerInvariant();
            string hardwareType = hardware == null ? "" : hardware.HardwareType.ToString();
            return name.Contains("pump") || name.Contains("aio") || name.Contains("water") ||
                name.Contains("power supply") || name.Contains("psu") ||
                hardwareType.Equals("Psu", StringComparison.OrdinalIgnoreCase);
        }

        private static FanControlConfiguration NormalizeFanControlConfiguration(FanControlConfiguration configuration)
        {
            FanControlConfiguration normalized = new FanControlConfiguration
            {
                enabled = configuration != null && configuration.enabled,
                lowRpmSafetyEnabled = configuration == null || configuration.lowRpmSafetyEnabled != false,
                channels = new List<FanControlChannelConfiguration>()
            };
            if (configuration == null || configuration.channels == null)
                return normalized;

            foreach (FanControlChannelConfiguration input in configuration.channels)
            {
                if (input == null || String.IsNullOrWhiteSpace(input.controlId))
                    continue;
                string mode = (input.mode ?? "default").Trim().ToLowerInvariant();
                if (mode != "manual" && mode != "curve") mode = "default";
                string sensorMode = String.Equals(input.sensorMode, "average", StringComparison.OrdinalIgnoreCase)
                    ? "average"
                    : "single";
                List<FanCurvePoint> points = (input.curvePoints ?? new List<FanCurvePoint>())
                    .Where(point => point != null)
                    .Select(point => new FanCurvePoint
                    {
                        temperature = Clamp(point.temperature, 0, 120),
                        percent = Clamp(point.percent, 20, 100)
                    })
                    .OrderBy(point => point.temperature)
                    .Take(8)
                    .ToList();
                if (points.Count < 2)
                {
                    points = new List<FanCurvePoint>
                    {
                        new FanCurvePoint { temperature = 30, percent = 30 },
                        new FanCurvePoint { temperature = 50, percent = 45 },
                        new FanCurvePoint { temperature = 70, percent = 70 },
                        new FanCurvePoint { temperature = 85, percent = 100 }
                    };
                }
                normalized.channels.Add(new FanControlChannelConfiguration
                {
                    controlId = input.controlId.Trim(),
                    mode = mode,
                    offsetPercent = Clamp(input.offsetPercent, -50, 50),
                    manualPercent = Clamp(input.manualPercent <= 0 ? 50 : input.manualPercent, 20, 100),
                    primarySensorId = (input.primarySensorId ?? "").Trim(),
                    secondarySensorId = sensorMode == "average" ? (input.secondarySensorId ?? "").Trim() : "",
                    sensorMode = sensorMode,
                    minimumPercent = Clamp(input.minimumPercent <= 0 ? 30 : input.minimumPercent, 20, 100),
                    hysteresis = Clamp(input.hysteresis < 0 ? 2 : input.hysteresis, 0, 10),
                    emergencyTemperature = Clamp(input.emergencyTemperature <= 0 ? 90 : input.emergencyTemperature, 50, 110),
                    curvePoints = points
                });
            }
            return normalized;
        }

        private static double InterpolateFanCurve(List<FanCurvePoint> points, double temperature)
        {
            if (points == null || points.Count == 0) return 100;
            if (temperature <= points[0].temperature) return points[0].percent;
            if (temperature >= points[points.Count - 1].temperature) return points[points.Count - 1].percent;
            for (int index = 1; index < points.Count; index++)
            {
                FanCurvePoint upper = points[index];
                FanCurvePoint lower = points[index - 1];
                if (temperature > upper.temperature) continue;
                double span = Math.Max(0.001, upper.temperature - lower.temperature);
                double ratio = (temperature - lower.temperature) / span;
                return lower.percent + ((upper.percent - lower.percent) * ratio);
            }
            return points[points.Count - 1].percent;
        }

        private static void AddHardwareSensorsToMap(IHardware hardware, Dictionary<string, ISensor> sensors)
        {
            foreach (ISensor sensor in hardware.Sensors)
                sensors[SensorId(sensor)] = sensor;
            foreach (IHardware subHardware in hardware.SubHardware)
                AddHardwareSensorsToMap(subHardware, sensors);
        }

        private static Dictionary<string, ISensor> BuildEnhancedSensorMap(IEnumerable<Computer> computers)
        {
            Dictionary<string, ISensor> sensors = new Dictionary<string, ISensor>(StringComparer.OrdinalIgnoreCase);
            foreach (Computer computer in computers)
            {
                if (computer == null) continue;
                foreach (IHardware hardware in computer.Hardware)
                    AddHardwareSensorsToMap(hardware, sensors);
            }
            return sensors;
        }

        private static ISensor FindRelatedFanSensor(ISensor controlSensor)
        {
            if (controlSensor == null || controlSensor.Hardware == null) return null;
            ISensor sameIndex = controlSensor.Hardware.Sensors.FirstOrDefault(sensor =>
                sensor.SensorType == SensorType.Fan && sensor.Index == controlSensor.Index);
            if (sameIndex != null) return sameIndex;

            string controlName = (controlSensor.Name ?? "").Replace("Control", "").Trim();
            return controlSensor.Hardware.Sensors.FirstOrDefault(sensor =>
                sensor.SensorType == SensorType.Fan &&
                !String.IsNullOrWhiteSpace(controlName) &&
                (sensor.Name ?? "").IndexOf(controlName, StringComparison.OrdinalIgnoreCase) >= 0);
        }

        private void RestoreFanControlLocked(string controlId, ISensor controlSensor, string status, bool preserveFaultTracking = false)
        {
            if (controlSensor == null)
                _claimedFanControlSensors.TryGetValue(controlId, out controlSensor);
            bool wasClaimed = _claimedFanControlIds.Contains(controlId);
            if (wasClaimed && controlSensor != null && controlSensor.Control != null)
            {
                if (IsAmdGpuFanControl(controlSensor))
                {
                    string restoreError;
                    if (!_amdAdlxFanControl.TryReset(controlSensor.Hardware.Name, out restoreError))
                    {
                        _fanControlRuntime[controlId] = new FanControlRuntimeState { Status = restoreError };
                        return;
                    }
                }
                else
                {
                    try
                    {
                        controlSensor.Control.SetDefault();
                    }
                    catch (Exception exception)
                    {
                        _fanControlRuntime[controlId] = new FanControlRuntimeState
                        {
                            Status = "Automatic-mode restore failed: " + exception.Message
                        };
                        return;
                    }
                }
            }
            _claimedFanControlIds.Remove(controlId);
            _claimedFanControlSensors.Remove(controlId);
            _lastFanControlPercent.Remove(controlId);
            _lastFanControlOffsetPercent.Remove(controlId);
            _lastFanControlTemperature.Remove(controlId);
            _lastFanControlAppliedAt.Remove(controlId);
            if (!preserveFaultTracking)
            {
                _fanStallStartedAt.Remove(controlId);
            }
            _fanControlRuntime[controlId] = new FanControlRuntimeState { Status = status };
        }

        private void RestoreAllFanControlsLocked(Dictionary<string, ISensor> sensorMap, string status)
        {
            foreach (string controlId in _claimedFanControlIds.ToArray())
            {
                ISensor controlSensor;
                sensorMap.TryGetValue(controlId, out controlSensor);
                RestoreFanControlLocked(controlId, controlSensor, status);
            }
        }

        private void EvaluateFanControlsLocked(Dictionary<string, ISensor> sensorMap, bool sensorMapJustRefreshed = false)
        {
            DateTime now = DateTime.UtcNow;
            bool snapshotReadInProgress = Volatile.Read(ref _snapshotReadInProgress) == 1;
            long snapshotStartedAtTicks = Interlocked.Read(ref _snapshotReadStartedAtUtcTicks);
            double snapshotReadSeconds = snapshotReadInProgress && snapshotStartedAtTicks > 0
                ? (now - new DateTime(snapshotStartedAtTicks, DateTimeKind.Utc)).TotalSeconds
                : 0;
            bool snapshotReadGraceActive = snapshotReadInProgress && snapshotReadSeconds <= FanSnapshotReadGraceSeconds;
            bool heartbeatStale = _fanControlConfiguration.enabled &&
                !snapshotReadInProgress &&
                _lastFanControlHeartbeat != DateTime.MinValue &&
                (now - _lastFanControlHeartbeat).TotalSeconds > FanControlHeartbeatTimeoutSeconds;
            bool sensorRefreshStale = _fanControlConfiguration.enabled &&
                !snapshotReadGraceActive &&
                _lastFanSensorRefreshAt != DateTime.MinValue &&
                (now - _lastFanSensorRefreshAt).TotalSeconds > FanSensorRefreshTimeoutSeconds;
            if (!_fanControlConfiguration.enabled || heartbeatStale || sensorRefreshStale)
            {
                string status = heartbeatStale
                    ? "Returned to BIOS: app heartbeat expired."
                    : sensorRefreshStale
                        ? "Returned to BIOS: sensor refresh stalled."
                        : "BIOS / automatic";
                RestoreAllFanControlsLocked(sensorMap, status);
                _lastFanControlEvaluation = now;
                return;
            }
            if (snapshotReadGraceActive && !sensorMapJustRefreshed)
            {
                // Standard/network enumeration can block before enhanced
                // temperatures are refreshed. Keep the last valid command
                // untouched until fresh fan-source data arrives or the
                // bounded snapshot grace period expires.
                _lastFanControlEvaluation = now;
                return;
            }

            HashSet<string> activeControlIds = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (FanControlChannelConfiguration channel in _fanControlConfiguration.channels)
            {
                string controlId = channel.controlId;
                ISensor controlSensor;
                if (!sensorMap.TryGetValue(controlId, out controlSensor) || controlSensor.Control == null)
                {
                    RestoreFanControlLocked(
                        controlId,
                        controlSensor,
                        "Returned to BIOS: control is not currently available.");
                    continue;
                }

                if (channel.mode == "default")
                {
                    RestoreFanControlLocked(controlId, controlSensor, "BIOS / automatic");
                    continue;
                }
                if (IsProtectedFanControl(controlSensor.Hardware, controlSensor))
                {
                    RestoreFanControlLocked(controlId, controlSensor, "Protected pump/AIO/PSU control; left on hardware automatic.");
                    continue;
                }

                activeControlIds.Add(controlId);
                double requestedPercent = channel.manualPercent + channel.offsetPercent;
                double? sourceTemperature = null;
                bool immediateSafetyResponse = false;
                string offsetLabel = Math.Abs(channel.offsetPercent) >= 0.05
                    ? " · offset " + (channel.offsetPercent > 0 ? "+" : "") + channel.offsetPercent.ToString("0.#") + "%"
                    : "";
                string status = "Manual control" + offsetLabel;

                if (channel.mode == "curve")
                {
                    ISensor primary;
                    ISensor secondary = null;
                    bool primaryAvailable = sensorMap.TryGetValue(channel.primarySensorId ?? "", out primary) &&
                        primary.SensorType == SensorType.Temperature && primary.Value.HasValue;
                    bool secondaryRequired = channel.sensorMode == "average";
                    bool secondaryAvailable = !secondaryRequired ||
                        (sensorMap.TryGetValue(channel.secondarySensorId ?? "", out secondary) &&
                         secondary.SensorType == SensorType.Temperature && secondary.Value.HasValue);

                    if (!primaryAvailable || !secondaryAvailable)
                    {
                        RestoreFanControlLocked(
                            controlId,
                            controlSensor,
                            "Returned to BIOS: selected temperature sensor is unavailable; saved curve will resume automatically.");
                        continue;
                    }
                    else
                    {
                        double temperature = primary.Value.Value;
                        if (secondaryRequired)
                            temperature = (temperature + secondary.Value.Value) / 2.0;
                        sourceTemperature = temperature;
                        if (temperature >= channel.emergencyTemperature)
                        {
                            requestedPercent = 100;
                            immediateSafetyResponse = true;
                            status = "Emergency 100%: temperature limit reached.";
                        }
                        else
                        {
                            requestedPercent = InterpolateFanCurve(channel.curvePoints, temperature);
                            double previousTemperature;
                            double previousPercent;
                            if (_lastFanControlTemperature.TryGetValue(controlId, out previousTemperature) &&
                                _lastFanControlPercent.TryGetValue(controlId, out previousPercent) &&
                                Math.Abs(temperature - previousTemperature) < channel.hysteresis)
                            {
                                double previousOffset;
                                if (!_lastFanControlOffsetPercent.TryGetValue(controlId, out previousOffset))
                                    previousOffset = 0;
                                requestedPercent = previousPercent - previousOffset;
                            }
                            status = (channel.sensorMode == "average" ? "Curve · two-sensor average" : "Curve · single sensor") + offsetLabel;
                            _lastFanControlTemperature[controlId] = temperature;
                        }
                    }
                }

                if (channel.mode == "curve" && !immediateSafetyResponse)
                    requestedPercent += channel.offsetPercent;

                bool useAmdAdlx = IsAmdGpuFanControl(controlSensor);
                double backendMinimum = controlSensor.Control.MinSoftwareValue;
                double backendMaximum = controlSensor.Control.MaxSoftwareValue;
                if (useAmdAdlx)
                {
                    string availabilityError;
                    if (!_amdAdlxFanControl.TryGetLimits(controlSensor.Hardware.Name, out backendMinimum, out backendMaximum, out availabilityError))
                    {
                        _fanControlRuntime[controlId] = new FanControlRuntimeState { Status = availabilityError };
                        activeControlIds.Remove(controlId);
                        continue;
                    }
                }

                double minimum = Math.Max(channel.minimumPercent, backendMinimum);
                double maximum = Math.Min(100, backendMaximum);
                requestedPercent = Clamp(requestedPercent, minimum, Math.Max(minimum, maximum));

                ISensor relatedFan = FindRelatedFanSensor(controlSensor);
                if (_fanControlConfiguration.lowRpmSafetyEnabled != false &&
                    relatedFan != null && requestedPercent >= 40 && relatedFan.Value.HasValue && relatedFan.Value.Value < 100)
                {
                    DateTime stallStarted;
                    if (!_fanStallStartedAt.TryGetValue(controlId, out stallStarted))
                        _fanStallStartedAt[controlId] = now;
                    else if ((now - stallStarted).TotalSeconds >= FanStallReleaseSeconds)
                    {
                        RestoreFanControlLocked(
                            controlId,
                            controlSensor,
                            "Returned to BIOS: fan RPM remained below 100 after the 100% safety attempt.",
                            true);
                        continue;
                    }
                    else if ((now - stallStarted).TotalSeconds >= FanStallFailsafeSeconds)
                    {
                        requestedPercent = 100;
                        immediateSafetyResponse = true;
                        status = "Failsafe 100%: fan RPM remained below 100.";
                    }
                }
                else
                {
                    _fanStallStartedAt.Remove(controlId);
                }

                double previousRequested;
                DateTime previousAppliedAt;
                if (!immediateSafetyResponse &&
                    _lastFanControlPercent.TryGetValue(controlId, out previousRequested) &&
                    _lastFanControlAppliedAt.TryGetValue(controlId, out previousAppliedAt))
                {
                    double elapsedSeconds = Clamp((now - previousAppliedAt).TotalSeconds, 0.1, 5);
                    double maximumStep = requestedPercent >= previousRequested ? 25 * elapsedSeconds : 10 * elapsedSeconds;
                    requestedPercent = previousRequested + Clamp(requestedPercent - previousRequested, -maximumStep, maximumStep);
                }

                try
                {
                    if (useAmdAdlx)
                    {
                        string writeError;
                        if (!_amdAdlxFanControl.TrySet(controlSensor.Hardware.Name, requestedPercent, out writeError))
                            throw new InvalidOperationException(writeError);
                        status += " · AMD ADLX";
                    }
                    else if (!_claimedFanControlIds.Contains(controlId) ||
                             controlSensor.Control.ControlMode != ControlMode.Software ||
                             Math.Abs(controlSensor.Control.SoftwareValue - requestedPercent) >= 0.5)
                    {
                        controlSensor.Control.SetSoftware((float)requestedPercent);
                    }
                    _claimedFanControlIds.Add(controlId);
                    _claimedFanControlSensors[controlId] = controlSensor;
                    _lastFanControlPercent[controlId] = requestedPercent;
                    _lastFanControlOffsetPercent[controlId] = channel.offsetPercent;
                    _lastFanControlAppliedAt[controlId] = now;
                    _fanControlRuntime[controlId] = new FanControlRuntimeState
                    {
                        Status = status,
                        RequestedPercent = requestedPercent,
                        SourceTemperature = sourceTemperature
                    };
                }
                catch (Exception error)
                {
                    try { controlSensor.Control.SetDefault(); } catch { }
                    RestoreFanControlLocked(controlId, controlSensor, "Control failed and returned to BIOS: " + error.Message);
                }
            }

            foreach (string controlId in _claimedFanControlIds.Where(id => !activeControlIds.Contains(id)).ToArray())
            {
                ISensor controlSensor;
                sensorMap.TryGetValue(controlId, out controlSensor);
                RestoreFanControlLocked(controlId, controlSensor, "BIOS / automatic");
            }
            _lastFanControlEvaluation = now;
        }

        private void FanControlTimerTick(object state)
        {
            try
            {
                lock (_fanControlSync)
                {
                    if (_disposed) return;
                    if (!_fanControlConfiguration.enabled && _claimedFanControlIds.Count == 0) return;
                    EvaluateFanControlsLocked(_latestFanSensorMap);
                }
            }
            catch (Exception error)
            {
                Console.Error.WriteLine("[sensor-host] fan safety timer error: " + error.GetType().Name + ": " + error.Message);
            }
        }

        private FanControlCapability CreateFanControlCapability(IHardware hardware, ISensor sensor)
        {
            string controlId = SensorId(sensor);
            ISensor relatedFan = FindRelatedFanSensor(sensor);
            FanControlRuntimeState runtime;
            _fanControlRuntime.TryGetValue(controlId, out runtime);
            bool protectedDevice = IsProtectedFanControl(hardware, sensor);
            bool useAmdAdlx = hardware.HardwareType.ToString().Equals("GpuAmd", StringComparison.OrdinalIgnoreCase);
            double minimum = sensor.Control.MinSoftwareValue;
            double maximum = sensor.Control.MaxSoftwareValue;
            string backend = useAmdAdlx
                ? "AMD ADLX"
                : hardware.HardwareType.ToString().Equals("GpuNvidia", StringComparison.OrdinalIgnoreCase)
                    ? "NVIDIA NVAPI"
                    : "LibreHardwareMonitor";
            string backendError = "";
            bool backendAvailable = !useAmdAdlx || _amdAdlxFanControl.TryGetLimits(hardware.Name, out minimum, out maximum, out backendError);
            bool claimed = _claimedFanControlIds.Contains(controlId);
            string idleStatus = protectedDevice
                ? "Protected pump/AIO/PSU control; left on hardware automatic."
                : backendAvailable
                    ? (useAmdAdlx ? "AMD ADLX · BIOS / automatic" : "BIOS / automatic")
                    : backendError;
            return new FanControlCapability
            {
                id = controlId,
                name = sensor.Name ?? controlId,
                hardwareName = hardware.Name ?? "",
                hardwareType = hardware.HardwareType.ToString(),
                backend = backend,
                minSoftwareValue = minimum,
                maxSoftwareValue = maximum,
                softwareValue = useAmdAdlx ? _amdAdlxFanControl.GetLastPercent(hardware.Name) : sensor.Control.ControlMode == ControlMode.Software ? (double?)sensor.Control.SoftwareValue : null,
                currentValue = sensor.Value.HasValue ? (double?)sensor.Value.Value : null,
                controlMode = useAmdAdlx && claimed ? ControlMode.Software.ToString() : sensor.Control.ControlMode.ToString(),
                relatedFanSensorId = relatedFan == null ? "" : SensorId(relatedFan),
                relatedFanRpm = relatedFan != null && relatedFan.Value.HasValue ? (double?)relatedFan.Value.Value : null,
                protectedDevice = protectedDevice,
                available = !protectedDevice && backendAvailable,
                status = runtime == null ? idleStatus : runtime.Status,
                requestedPercent = runtime == null ? null : runtime.RequestedPercent,
                sourceTemperature = runtime == null ? null : runtime.SourceTemperature
            };
        }

        private static string GetCpuCoreSensorKey(string name)
        {
            if (String.IsNullOrWhiteSpace(name)) return null;
            int markerIndex = name.IndexOf("core #", StringComparison.OrdinalIgnoreCase);
            if (markerIndex < 0) return null;

            int numberStart = markerIndex + "core #".Length;
            int numberEnd = numberStart;
            while (numberEnd < name.Length && Char.IsDigit(name[numberEnd]))
                numberEnd++;
            if (numberEnd == numberStart) return null;

            return name.Substring(0, numberEnd).Trim().ToLowerInvariant();
        }

        private static bool TryGetPositiveSensorValue(SensorRecord sensor, out double value)
        {
            value = 0;
            if (sensor == null) return false;
            try
            {
                value = Convert.ToDouble(sensor.value);
                return value > 0 && !Double.IsNaN(value) && !Double.IsInfinity(value);
            }
            catch
            {
                return false;
            }
        }

        private static int ApplyLiveBusClockToCpuCoreClocks(List<SensorRecord> sensors)
        {
            SensorRecord busClockSensor = sensors.FirstOrDefault(sensor =>
                sensor.group == "cpu" &&
                String.Equals(sensor.sensorType, "Clock", StringComparison.OrdinalIgnoreCase) &&
                (sensor.name ?? "").IndexOf("bus speed", StringComparison.OrdinalIgnoreCase) >= 0);
            double busClockMhz;
            if (!TryGetPositiveSensorValue(busClockSensor, out busClockMhz) ||
                busClockMhz < 50 || busClockMhz > 200 || Math.Abs(busClockMhz - 100.0) < 0.05)
                return 0;

            Dictionary<string, double> factorsByCore = new Dictionary<string, double>(StringComparer.OrdinalIgnoreCase);
            foreach (SensorRecord factorSensor in sensors.Where(sensor =>
                sensor.group == "cpu" && String.Equals(sensor.sensorType, "Factor", StringComparison.OrdinalIgnoreCase)))
            {
                string key = GetCpuCoreSensorKey(factorSensor.name);
                double factor;
                if (key != null && TryGetPositiveSensorValue(factorSensor, out factor) && factor < 100)
                    factorsByCore[key] = factor;
            }

            List<SensorRecord> coreClocks = sensors.Where(sensor =>
            {
                if (sensor.group != "cpu" || !String.Equals(sensor.sensorType, "Clock", StringComparison.OrdinalIgnoreCase))
                    return false;
                string lowerName = (sensor.name ?? "").ToLowerInvariant();
                return lowerName.Contains("core #") && !lowerName.Contains("effective") && !lowerName.Contains("average");
            }).ToList();

            int correctedCount = 0;
            foreach (SensorRecord coreClock in coreClocks)
            {
                string key = GetCpuCoreSensorKey(coreClock.name);
                double factor;
                double currentClock;
                if (key == null || !factorsByCore.TryGetValue(key, out factor) ||
                    !TryGetPositiveSensorValue(coreClock, out currentClock))
                    continue;

                double nominalReferenceClock = factor * 100.0;
                double liveBusReferenceClock = factor * busClockMhz;
                double nominalDistance = Math.Abs(currentClock - nominalReferenceClock);
                double liveBusDistance = Math.Abs(currentClock - liveBusReferenceClock);

                // Only compensate clocks that still match a fixed 100 MHz reference. Sensors
                // already calculated from the live bus clock are deliberately left unchanged.
                if (nominalDistance + 0.5 >= liveBusDistance)
                    continue;

                double correctedClock = liveBusReferenceClock;
                if (correctedClock < 100 || correctedClock > 10000)
                    continue;
                coreClock.value = Math.Round(correctedClock, 4);
                correctedCount++;
            }

            if (correctedCount > 0)
            {
                List<double> currentCoreClocks = coreClocks
                    .Select(sensor =>
                    {
                        double value;
                        return TryGetPositiveSensorValue(sensor, out value) ? (double?)value : null;
                    })
                    .Where(value => value.HasValue)
                    .Select(value => value.Value)
                    .ToList();
                if (currentCoreClocks.Count > 0)
                {
                    double correctedAverage = Math.Round(currentCoreClocks.Average(), 4);
                    foreach (SensorRecord averageClock in sensors.Where(sensor =>
                        sensor.group == "cpu" &&
                        String.Equals(sensor.sensorType, "Clock", StringComparison.OrdinalIgnoreCase) &&
                        (sensor.name ?? "").IndexOf("average", StringComparison.OrdinalIgnoreCase) >= 0 &&
                        (sensor.name ?? "").IndexOf("effective", StringComparison.OrdinalIgnoreCase) < 0))
                    {
                        averageClock.value = correctedAverage;
                    }
                }
            }

            return correctedCount;
        }

        private static void UpdateOverallCpuClockFromEnhancedSensors(List<SensorRecord> sensors)
        {
            ApplyLiveBusClockToCpuCoreClocks(sensors);
            SensorRecord overallClock = sensors.FirstOrDefault(sensor => sensor.id == "builtin_os_cpu_clock_speed");
            if (overallClock == null) return;

            SensorRecord fastestCoreClock = sensors
                .Where(sensor => sensor.id != overallClock.id && sensor.group == "cpu" &&
                                 String.Equals(sensor.sensorType, "Clock", StringComparison.OrdinalIgnoreCase))
                .Where(sensor =>
                {
                    string lowerName = (sensor.name ?? "").ToLowerInvariant();
                    return lowerName.Contains("core #") &&
                           !lowerName.Contains("effective") &&
                           !lowerName.Contains("average");
                })
                .Where(sensor =>
                {
                    try { return Convert.ToDouble(sensor.value) > 0; }
                    catch { return false; }
                })
                .OrderByDescending(sensor => Convert.ToDouble(sensor.value))
                .FirstOrDefault();

            SensorRecord enhancedAverage = sensors
                .Where(sensor => sensor.id != overallClock.id && sensor.group == "cpu" &&
                                 String.Equals(sensor.sensorType, "Clock", StringComparison.OrdinalIgnoreCase))
                .Where(sensor =>
                {
                    string lowerName = (sensor.name ?? "").ToLowerInvariant();
                    return lowerName.Contains("average") && !lowerName.Contains("effective");
                })
                .FirstOrDefault(sensor =>
                {
                    try { return Convert.ToDouble(sensor.value) > 0; }
                    catch { return false; }
                });

            SensorRecord preferredClock = fastestCoreClock ?? enhancedAverage;
            if (preferredClock == null) return;
            try
            {
                overallClock.value = Math.Round(Convert.ToDouble(preferredClock.value), 2);
                overallClock.hardwareType = preferredClock.hardwareType;
            }
            catch
            {
                // Keep the Windows-reported clock when an enhanced value cannot be converted.
            }
        }

        private static bool IsPositiveSensorValue(object value)
        {
            try
            {
                return Convert.ToDouble(value) > 0;
            }
            catch
            {
                return false;
            }
        }

        private PresentMonFpsSnapshot AddPresentMonFpsSensors(List<SensorRecord> sensors)
        {
            if (!_presentMonFps.IsAvailable) return null;

            // With no FPS or frame-time sensor in use, PresentMon is stopped instead of
            // searching for a game; the sensors still appear (at 0) for Sensor Selection.
            HashSet<string> wanted = CurrentWantedSensorIds();
            bool fpsWanted = wanted == null || wanted.Any(id => id.StartsWith("builtin_presentmon_", StringComparison.OrdinalIgnoreCase));
            PresentMonFpsSnapshot snapshot = null;
            if (fpsWanted)
                snapshot = _presentMonFps.ReadSnapshot();
            else
                _presentMonFps.Pause();
            double fps = snapshot == null ? 0 : snapshot.FramesPerSecond;
            double frameTime = snapshot == null ? 0 : snapshot.FrameTimeMilliseconds;
            double frameGenerationFps = snapshot == null || !snapshot.FrameGenerationActive
                ? 0
                : snapshot.DisplayedFramesPerSecond;
            string frameGenerationName = BuildFrameGenerationSensorName(
                snapshot == null ? "" : snapshot.FrameGenerationMethod,
                _presentMonFps.GpuVendor);
            sensors.Add(MakeSensor(
                "builtin_presentmon_fps",
                "FPS",
                fps,
                "FPS",
                "fps",
                "WindowsPresentation",
                "Rate"));
            sensors.Add(MakeSensor(
                "builtin_presentmon_frametime",
                "Frame Time",
                frameTime,
                "ms",
                "fps",
                "WindowsPresentation",
                "Time"));
            sensors.Add(MakeSensor(
                "builtin_presentmon_generated_fps",
                frameGenerationName,
                frameGenerationFps,
                "FPS",
                "fps",
                String.IsNullOrWhiteSpace(snapshot == null ? "" : snapshot.FrameGenerationMethod)
                    ? "WindowsPresentation"
                    : snapshot.FrameGenerationMethod,
                "Rate"));
            return snapshot;
        }

        private static string BuildFrameGenerationSensorName(string method, string gpuVendor)
        {
            string detectedMethod = (method ?? "").Trim();
            string vendor = (gpuVendor ?? "").Trim();
            if (detectedMethod.IndexOf("AFMF", StringComparison.OrdinalIgnoreCase) >= 0)
                return "AFMF FPS";
            if (detectedMethod.IndexOf("XeSS", StringComparison.OrdinalIgnoreCase) >= 0)
                return "XeSS-FG FPS";
            if (detectedMethod.IndexOf("DLSS", StringComparison.OrdinalIgnoreCase) >= 0 ||
                detectedMethod.IndexOf("NVIDIA", StringComparison.OrdinalIgnoreCase) >= 0)
                return detectedMethod.IndexOf("Multi", StringComparison.OrdinalIgnoreCase) >= 0
                    ? "DLSS Multi Frame Generation FPS"
                    : "DLSS Frame Generation FPS";
            if (detectedMethod.Length > 0)
                return detectedMethod + " FPS";

            bool hasAmd = vendor.IndexOf("AMD", StringComparison.OrdinalIgnoreCase) >= 0;
            bool hasNvidia = vendor.IndexOf("NVIDIA", StringComparison.OrdinalIgnoreCase) >= 0;
            bool hasIntel = vendor.IndexOf("Intel", StringComparison.OrdinalIgnoreCase) >= 0;
            int vendorCount = (hasAmd ? 1 : 0) + (hasNvidia ? 1 : 0) + (hasIntel ? 1 : 0);
            if (vendorCount == 1 && hasAmd) return "AFMF FPS";
            if (vendorCount == 1 && hasNvidia) return "DLSS Frame Generation FPS";
            if (vendorCount == 1 && hasIntel) return "XeSS-FG FPS";
            return "Frame Generation FPS";
        }

        private void AddHardwareTree(IHardware hardware, List<SensorRecord> sensors, List<FanControlCapability> fanControls)
        {
            string hardwareType = hardware.HardwareType.ToString();
            if (ShouldSkipEnhancedPsu(hardwareType, hardware.Name))
                return;
            foreach (ISensor sensor in hardware.Sensors)
            {
                if (sensor.Control != null)
                    fanControls.Add(CreateFanControlCapability(hardware, sensor));
                if (!sensor.Value.HasValue || Single.IsNaN(sensor.Value.Value) || Single.IsInfinity(sensor.Value.Value))
                    continue;

                string sensorType = sensor.SensorType.ToString();
                if (sensorType.Equals("Temperature", StringComparison.OrdinalIgnoreCase) && sensor.Value.Value <= 0)
                    continue;
                string group = ClassifyGroup(hardwareType, sensorType, hardware.Name, sensor.Name);
                string fullName = BuildSensorName(hardware.Name, sensor.Name, hardwareType, sensorType);
                if (sensorType.Equals("Power", StringComparison.OrdinalIgnoreCase) &&
                    hardwareType.Equals("Cpu", StringComparison.OrdinalIgnoreCase) &&
                    (hardware.Name ?? "").IndexOf("Intel", StringComparison.OrdinalIgnoreCase) >= 0)
                {
                    string powerSensorId = sensor.Identifier.ToString();
                    if (sensor.Value.Value > 0)
                    {
                        _validatedCpuPowerSensorIds.Add(powerSensorId);
                        _unavailableCpuPowerDomains.Remove(fullName);
                    }
                    else if (!_validatedCpuPowerSensorIds.Contains(powerSensorId))
                    {
                        _unavailableCpuPowerDomains.Add(fullName);
                        continue;
                    }
                }
                if (_presentMonFps.IsAvailable && group.Equals("fps", StringComparison.OrdinalIgnoreCase))
                    continue;
                sensors.Add(MakeSensor(
                    "builtin_lhm_" + Sanitize(sensor.Identifier.ToString()),
                    fullName,
                    Math.Round(Convert.ToDouble(sensor.Value.Value), 4),
                    UnitsForSensorType(sensorType, fullName),
                    group,
                    hardwareType,
                    sensorType));
            }

            foreach (IHardware subHardware in hardware.SubHardware)
                AddHardwareTree(subHardware, sensors, fanControls);
        }

        private bool ShouldSkipEnhancedPsu(string hardwareType, string hardwareName)
        {
            if (!String.Equals(hardwareType, "Psu", StringComparison.OrdinalIgnoreCase))
                return false;

            string lowerName = (hardwareName ?? "").ToLowerInvariant();
            lock (_directPsuSync)
            {
                if (_corsairPsuSnapshot != null && IsFreshDirectPsuSnapshot(_corsairPsuSnapshotAt) && lowerName.Contains("corsair")) return true;
                if (_nzxtPsuSnapshot != null && IsFreshDirectPsuSnapshot(_nzxtPsuSnapshotAt) && lowerName.Contains("nzxt")) return true;
                if (_thermaltakePsuSnapshot != null && IsFreshDirectPsuSnapshot(_thermaltakePsuSnapshotAt) && lowerName.Contains("thermaltake")) return true;
            }
            return false;
        }

        private static string BuildSensorName(string hardwareName, string sensorName, string hardwareType, string sensorType)
        {
            string fullName = ((hardwareName ?? "") + " " + (sensorName ?? "")).Trim();
            string lowerName = fullName.ToLowerInvariant();
            bool isGpu = (hardwareType ?? "").StartsWith("Gpu", StringComparison.OrdinalIgnoreCase) || lowerName.Contains("gpu");
            bool isCpu = String.Equals(hardwareType, "Cpu", StringComparison.OrdinalIgnoreCase) || lowerName.Contains("cpu");
            if (!isGpu && !isCpu)
                return fullName;

            string suffix = null;
            switch ((sensorType ?? "").ToLowerInvariant())
            {
                case "clock":
                    if (!lowerName.Contains("clock") && !lowerName.Contains("frequency")) suffix = "Clock";
                    break;
                case "voltage":
                    if (!lowerName.Contains("voltage") && !lowerName.Contains("volt")) suffix = "Voltage";
                    break;
                case "temperature":
                    if (!lowerName.Contains("temperature") && !lowerName.Contains("temp") && !lowerName.Contains("hot spot")) suffix = "Temperature";
                    break;
                case "load":
                    if (!lowerName.Contains("load") && !lowerName.Contains("usage") && !lowerName.Contains("utilization") && !lowerName.Contains("d3d")) suffix = "Load";
                    break;
                case "power":
                    if (!lowerName.Contains("power") && !lowerName.Contains("watt")) suffix = "Power";
                    break;
            }
            return String.IsNullOrWhiteSpace(suffix) ? fullName : (fullName + " " + suffix);
        }

        private static string ClassifyGroup(string hardwareType, string sensorType, string hardwareName, string sensorName)
        {
            string combined = (hardwareType + " " + hardwareName + " " + sensorName).ToLowerInvariant();
            if (combined.Contains("frametime") || combined.Contains("frame time") || combined.Contains(" fps")) return "fps";
            if (combined.Contains("power supply") || combined.Contains("psu")) return "psu";
            if (sensorType.Equals("Fan", StringComparison.OrdinalIgnoreCase) || combined.Contains(" fan")) return "fans";
            if (combined.Contains("gpu")) return "gpu";
            if (IsPowerSupplyRail(hardwareType, sensorType, sensorName)) return "psu";
            if (combined.Contains("cpu") || combined.Contains("processor")) return "cpu";
            if (combined.Contains("memory") || combined.Contains("ram") || combined.Contains("dimm")) return "ram";
            if (combined.Contains("storage") || combined.Contains("hdd") || combined.Contains("ssd") || combined.Contains("nvme")) return "drives";
            if (combined.Contains("network")) return "network";
            return "other";
        }

        private static bool IsPowerSupplyRail(string hardwareType, string sensorType, string sensorName)
        {
            if (!String.Equals(sensorType, "Voltage", StringComparison.OrdinalIgnoreCase)) return false;

            string lowerHardware = (hardwareType ?? "").ToLowerInvariant();
            bool isBoardMonitor = lowerHardware.Contains("motherboard") ||
                                  lowerHardware.Contains("superio") ||
                                  lowerHardware.Contains("embeddedcontroller") ||
                                  lowerHardware.Contains("powermonitor");
            if (!isBoardMonitor) return false;

            string compactName = new string((sensorName ?? "")
                .ToUpperInvariant()
                .Where(character => !Char.IsWhiteSpace(character))
                .ToArray());
            return compactName.Contains("+12V") || compactName == "12V" || compactName.Contains("12VRAIL") ||
                   compactName.Contains("+5V") || compactName == "5V" || compactName.Contains("5VSB") ||
                   compactName.Contains("+3.3V") || compactName.Contains("3.3VRAIL") ||
                   compactName.Contains("3VCC") || compactName.Contains("3VSB") || compactName.Contains("AVCC");
        }

        private static string UnitsForSensorType(string sensorType, string sensorName)
        {
            string lowerName = (sensorName ?? "").ToLowerInvariant();
            if (lowerName.Contains("frametime") || lowerName.Contains("frame time")) return "ms";
            if (lowerName.Contains(" fps")) return "FPS";
            switch (sensorType.ToLowerInvariant())
            {
                case "temperature": return "C";
                case "load": return "%";
                case "control": return "%";
                case "clock": return "MHz";
                case "fan": return "RPM";
                case "power": return "W";
                case "voltage": return "V";
                case "current": return "A";
                case "data": return "GB";
                case "smalldata": return "MB";
                case "throughput": return "B/s";
                case "energy": return "mWh";
                case "frequency": return "Hz";
                default: return "";
            }
        }

        private static SensorRecord MakeSensor(string id, string name, object value, string units, string group, string hardwareType, string sensorType)
        {
            return new SensorRecord
            {
                id = id,
                name = name,
                value = value,
                units = units,
                group = group,
                provider = "builtin",
                hardwareType = hardwareType,
                sensorType = sensorType,
                defaultEnabled = IsDefaultEnabled(id, name, group, sensorType)
            };
        }

        private static bool IsDefaultEnabled(string id, string name, string group, string sensorType)
        {
            string lowerId = (id ?? "").ToLowerInvariant();
            string lowerName = (name ?? "").ToLowerInvariant();
            string lowerType = (sensorType ?? "").ToLowerInvariant();

            if (lowerId == "builtin_os_cpu_load" || lowerId == "builtin_os_cpu_clock_speed" || lowerId == "builtin_os_memory_load" || lowerId == "builtin_os_memory_used" ||
                lowerId == "builtin_os_memory_read_rate" || lowerId == "builtin_os_memory_write_rate") return true;
            if (lowerId == "builtin_os_network_lan_ip" || lowerId == "builtin_os_network_wan_ip") return true;
            if (lowerId.StartsWith("builtin_os_drive_") && lowerId.EndsWith("_usage")) return true;
            if (lowerId.StartsWith("builtin_os_network_") && (lowerId.EndsWith("_download") || lowerId.EndsWith("_upload"))) return true;
            if (group == "fps") return true;
            if (group == "psu") return true;
            if (lowerType == "temperature" || lowerType == "fan") return true;
            if (group == "cpu" && lowerType == "power" && lowerName.Contains("package")) return true;
            if (group == "gpu" && lowerType == "load" && lowerName.Contains("gpu core")) return true;
            if (group == "gpu" && lowerType == "power" && lowerName.Contains("gpu package")) return true;
            if (group == "gpu" && lowerType == "smalldata" && lowerName.EndsWith("gpu memory used")) return true;
            return false;
        }

        private static string Sanitize(string value)
        {
            if (String.IsNullOrWhiteSpace(value))
                return "unknown";
            StringBuilder output = new StringBuilder(value.Length);
            foreach (char character in value.ToLowerInvariant())
                output.Append(Char.IsLetterOrDigit(character) ? character : '_');
            return output.ToString().Trim('_');
        }

        private static double BytesToGb(ulong bytes)
        {
            return bytes / 1024.0 / 1024.0 / 1024.0;
        }

        public void Dispose()
        {
            Computer processorComputer = null;
            Computer graphicsComputer = null;
            Computer boardComputer = null;
            Computer peripheralComputer = null;
            PerformanceCounter memoryReadActivity = null;
            PerformanceCounter memoryWriteActivity = null;
            Timer fanControlTimer = null;
            lock (_enhancedSync)
            {
                _disposed = true;
                fanControlTimer = _fanControlTimer;
                _fanControlTimer = null;
                processorComputer = _processorComputer;
                graphicsComputer = _graphicsComputer;
                boardComputer = _boardComputer;
                peripheralComputer = _peripheralComputer;
                _processorComputer = null;
                _graphicsComputer = null;
                _boardComputer = null;
                _peripheralComputer = null;
                memoryReadActivity = _memoryReadActivity;
                memoryWriteActivity = _memoryWriteActivity;
                _memoryReadActivity = null;
                _memoryWriteActivity = null;
            }
            if (fanControlTimer != null) fanControlTimer.Dispose();
            lock (_fanControlSync)
            {
                RestoreAllFanControlsLocked(_latestFanSensorMap, "Returned to BIOS: sensor host closed.");
                _fanControlConfiguration = new FanControlConfiguration
                {
                    enabled = false,
                    channels = new List<FanControlChannelConfiguration>()
                };
            }
            lock (_directPsuSync)
            {
                _thermaltakePsuSnapshot = null;
                _corsairPsuSnapshot = null;
                _nzxtPsuSnapshot = null;
                _thermaltakePsuSnapshotAt = DateTime.MinValue;
                _corsairPsuSnapshotAt = DateTime.MinValue;
                _nzxtPsuSnapshotAt = DateTime.MinValue;
            }
            if (processorComputer != null)
            {
                try { processorComputer.Close(); } catch { }
            }
            if (graphicsComputer != null)
            {
                try { graphicsComputer.Close(); } catch { }
            }
            if (boardComputer != null)
            {
                try { boardComputer.Close(); } catch { }
            }
            if (peripheralComputer != null)
            {
                try { peripheralComputer.Close(); } catch { }
            }
            if (memoryReadActivity != null) memoryReadActivity.Dispose();
            if (memoryWriteActivity != null) memoryWriteActivity.Dispose();
            _thermaltakePsu.Dispose();
            _corsairPsu.Dispose();
            _nzxtEPsu.Dispose();
            _presentMonFps.Dispose();
            _amdAdlxFanControl.Dispose();
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct ProcessorPowerInformation
        {
            public uint Number;
            public uint MaxMhz;
            public uint CurrentMhz;
            public uint MhzLimit;
            public uint MaxIdleState;
            public uint CurrentIdleState;
        }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
        private struct MemoryStatus
        {
            public uint Length;
            public uint MemoryLoad;
            public ulong TotalPhysical;
            public ulong AvailablePhysical;
            public ulong TotalPageFile;
            public ulong AvailablePageFile;
            public ulong TotalVirtual;
            public ulong AvailableVirtual;
            public ulong AvailableExtendedVirtual;
        }

        private sealed class NetworkSample
        {
            public DateTime Timestamp;
            public long BytesReceived;
            public long BytesSent;
        }

        [DllImport("kernel32.dll", CharSet = CharSet.Auto, SetLastError = true)]
        private static extern bool GlobalMemoryStatusEx(ref MemoryStatus buffer);

        [DllImport("powrprof.dll", SetLastError = false)]
        private static extern uint CallNtPowerInformation(int informationLevel, IntPtr inputBuffer, uint inputBufferLength, IntPtr outputBuffer, uint outputBufferLength);
    }

    internal static class Program
    {
        private static readonly JavaScriptSerializer Json = new JavaScriptSerializer { MaxJsonLength = Int32.MaxValue };

        public static int Main(string[] args)
        {
            bool enhanced = args.Any(arg => arg.Equals("--enhanced", StringComparison.OrdinalIgnoreCase));
            Console.InputEncoding = Encoding.UTF8;
            Console.OutputEncoding = new UTF8Encoding(false);

            using (SensorCollector collector = new SensorCollector(enhanced))
            {
                WriteMessage(new Dictionary<string, object>
                {
                    { "type", "ready" },
                    { "version", "0.1.0" },
                    { "enhancedRequested", enhanced }
                });

                string line;
                while ((line = Console.ReadLine()) != null)
                {
                    if (String.IsNullOrWhiteSpace(line))
                        continue;

                    object requestId = null;
                    try
                    {
                        Dictionary<string, object> request = Json.Deserialize<Dictionary<string, object>>(line);
                        if (request.ContainsKey("id")) requestId = request["id"];
                        string command = request.ContainsKey("command") ? Convert.ToString(request["command"]) : "snapshot";
                        if (command.Equals("shutdown", StringComparison.OrdinalIgnoreCase))
                        {
                            string restoreError;
                            bool restored = collector.RestoreFanControlsForShutdown(out restoreError);
                            WriteMessage(Response(requestId, restored, null, restoreError));
                            break;
                        }

                        if (request.ContainsKey("fanControl") && request["fanControl"] != null)
                        {
                            string fanControlJson = Json.Serialize(request["fanControl"]);
                            FanControlConfiguration fanControl = Json.Deserialize<FanControlConfiguration>(fanControlJson);
                            collector.UpdateFanControlConfiguration(fanControl);
                        }

                        if (request.ContainsKey("activeSensorIds"))
                        {
                            System.Collections.IEnumerable active = request["activeSensorIds"] as System.Collections.IEnumerable;
                            collector.UpdateActiveSensorIds(active == null || active is string
                                ? null
                                : active.Cast<object>().Where(value => value != null).Select(value => Convert.ToString(value)));
                        }

                        Snapshot snapshot = collector.ReadSnapshot();
                        WriteMessage(Response(requestId, true, snapshot, null));
                    }
                    catch (Exception error)
                    {
                        WriteMessage(Response(requestId, false, null, error.GetType().Name + ": " + error.Message));
                    }
                }
            }

            return 0;
        }

        private static Dictionary<string, object> Response(object id, bool ok, Snapshot snapshot, string error)
        {
            Dictionary<string, object> response = new Dictionary<string, object>();
            response["id"] = id;
            response["ok"] = ok;
            if (snapshot != null) response["snapshot"] = snapshot;
            if (!String.IsNullOrWhiteSpace(error)) response["error"] = error;
            return response;
        }

        private static void WriteMessage(object message)
        {
            Console.WriteLine(Json.Serialize(message));
            Console.Out.Flush();
        }
    }
}
