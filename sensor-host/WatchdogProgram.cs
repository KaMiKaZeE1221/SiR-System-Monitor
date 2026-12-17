using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Management;
using System.Text;
using System.Threading;

namespace SiR.SystemMonitor.Watchdog
{
    internal static class WatchdogProgram
    {
        private const int CheckIntervalMs = 2000;
        private const int ResumeGraceSeconds = 30;
        private const int RecoveryWindowMinutes = 5;
        private const int MaximumRecoveriesPerWindow = 3;

        private sealed class Options
        {
            public int ParentProcessId;
            public string ExecutablePath = string.Empty;
            public string WorkingDirectory = string.Empty;
            public string HeartbeatPath = string.Empty;
            public string ShutdownPath = string.Empty;
            public string RecoveryStatePath = string.Empty;
            public string LogPath = string.Empty;
            public int TimeoutSeconds = 75;
            public readonly List<string> Arguments = new List<string>();
            public bool SelfTest;
        }

        public static int Main(string[] args)
        {
            Options options;
            try
            {
                options = ParseOptions(args ?? new string[0]);
                if (options.SelfTest)
                {
                    Console.WriteLine("SiR.Watchdog self-test passed.");
                    return 0;
                }
                Validate(options);
            }
            catch (Exception error)
            {
                Console.Error.WriteLine(error.Message);
                return 2;
            }

            WriteLog(options, "Watchdog started for main process " + options.ParentProcessId + ".");
            var previousCheckUtc = DateTime.UtcNow;
            var graceUntilUtc = previousCheckUtc.AddSeconds(10);
            var staleChecks = 0;

            while (true)
            {
                Thread.Sleep(CheckIntervalMs);
                var nowUtc = DateTime.UtcNow;
                if ((nowUtc - previousCheckUtc).TotalSeconds > 10)
                {
                    graceUntilUtc = nowUtc.AddSeconds(ResumeGraceSeconds);
                    staleChecks = 0;
                    WriteLog(options, "A sleep/resume gap was detected; recovery checks are temporarily paused.");
                }
                previousCheckUtc = nowUtc;

                if (File.Exists(options.ShutdownPath))
                {
                    WriteLog(options, "Normal shutdown signal received.");
                    CleanupSignalFiles(options);
                    return 0;
                }

                Process parent = null;
                try
                {
                    parent = Process.GetProcessById(options.ParentProcessId);
                    if (parent.HasExited) parent = null;
                }
                catch
                {
                    parent = null;
                }

                if (parent == null)
                {
                    return Recover(options, "The main application process exited unexpectedly.");
                }

                if (nowUtc < graceUntilUtc)
                {
                    staleChecks = 0;
                    continue;
                }

                var heartbeatAge = GetHeartbeatAge(options.HeartbeatPath, nowUtc);
                if (heartbeatAge.TotalSeconds > options.TimeoutSeconds)
                {
                    staleChecks++;
                    if (staleChecks < 3) continue;

                    WriteLog(options, "Main application heartbeat stalled for " + Math.Round(heartbeatAge.TotalSeconds) + " seconds. Terminating the stalled application processes.");
                    KillApplicationProcesses(options.ParentProcessId);
                    Thread.Sleep(1500);
                    return Recover(options, "The application stopped responding.");
                }
                else
                {
                    staleChecks = 0;
                }
            }
        }

        private static Options ParseOptions(string[] args)
        {
            var options = new Options();
            for (var index = 0; index < args.Length; index++)
            {
                var token = args[index] ?? string.Empty;
                if (string.Equals(token, "--self-test", StringComparison.OrdinalIgnoreCase))
                {
                    options.SelfTest = true;
                    continue;
                }

                if (index + 1 >= args.Length) continue;
                var value = args[index + 1] ?? string.Empty;
                switch (token)
                {
                    case "--parent":
                        int.TryParse(value, out options.ParentProcessId);
                        index++;
                        break;
                    case "--executable":
                        options.ExecutablePath = value;
                        index++;
                        break;
                    case "--working-directory":
                        options.WorkingDirectory = value;
                        index++;
                        break;
                    case "--heartbeat":
                        options.HeartbeatPath = value;
                        index++;
                        break;
                    case "--shutdown":
                        options.ShutdownPath = value;
                        index++;
                        break;
                    case "--state":
                        options.RecoveryStatePath = value;
                        index++;
                        break;
                    case "--log":
                        options.LogPath = value;
                        index++;
                        break;
                    case "--timeout":
                        int parsedTimeout;
                        if (int.TryParse(value, out parsedTimeout)) options.TimeoutSeconds = Math.Max(30, Math.Min(300, parsedTimeout));
                        index++;
                        break;
                    case "--argument":
                        options.Arguments.Add(value);
                        index++;
                        break;
                }
            }
            return options;
        }

        private static void Validate(Options options)
        {
            if (options.ParentProcessId <= 0) throw new ArgumentException("A valid --parent process ID is required.");
            if (string.IsNullOrWhiteSpace(options.ExecutablePath) || !File.Exists(options.ExecutablePath)) throw new FileNotFoundException("The application executable was not found.", options.ExecutablePath);
            if (string.IsNullOrWhiteSpace(options.HeartbeatPath)) throw new ArgumentException("A --heartbeat path is required.");
            if (string.IsNullOrWhiteSpace(options.ShutdownPath)) throw new ArgumentException("A --shutdown path is required.");
            if (string.IsNullOrWhiteSpace(options.RecoveryStatePath)) throw new ArgumentException("A --state path is required.");
        }

        private static TimeSpan GetHeartbeatAge(string heartbeatPath, DateTime nowUtc)
        {
            try
            {
                if (!File.Exists(heartbeatPath)) return TimeSpan.MaxValue;
                return nowUtc - File.GetLastWriteTimeUtc(heartbeatPath);
            }
            catch
            {
                return TimeSpan.MaxValue;
            }
        }

        private static int Recover(Options options, string reason)
        {
            if (File.Exists(options.ShutdownPath))
            {
                CleanupSignalFiles(options);
                return 0;
            }

            var nowUtc = DateTime.UtcNow;
            var recentRecoveries = ReadRecentRecoveries(options.RecoveryStatePath, nowUtc);
            if (recentRecoveries.Count >= MaximumRecoveriesPerWindow)
            {
                WriteLog(options, reason + " Automatic restart was stopped because the crash-loop limit was reached.");
                CleanupSignalFiles(options);
                return 3;
            }

            recentRecoveries.Add(nowUtc);
            WriteRecoveryState(options.RecoveryStatePath, recentRecoveries);
            WriteLog(options, reason + " Restarting SiR System Monitor.");
            try
            {
                var startInfo = new ProcessStartInfo
                {
                    FileName = options.ExecutablePath,
                    Arguments = JoinArguments(options.Arguments),
                    WorkingDirectory = string.IsNullOrWhiteSpace(options.WorkingDirectory)
                        ? Path.GetDirectoryName(options.ExecutablePath)
                        : options.WorkingDirectory,
                    UseShellExecute = true
                };
                Process.Start(startInfo);
                CleanupSignalFiles(options);
                return 0;
            }
            catch (Exception error)
            {
                WriteLog(options, "Automatic restart failed: " + error);
                CleanupSignalFiles(options);
                return 4;
            }
        }

        private static List<DateTime> ReadRecentRecoveries(string statePath, DateTime nowUtc)
        {
            var cutoff = nowUtc.AddMinutes(-RecoveryWindowMinutes);
            var values = new List<DateTime>();
            try
            {
                if (!File.Exists(statePath)) return values;
                foreach (var line in File.ReadAllLines(statePath))
                {
                    DateTime parsed;
                    if (DateTime.TryParse(line, CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal | DateTimeStyles.AssumeUniversal, out parsed) && parsed >= cutoff)
                    {
                        values.Add(parsed.ToUniversalTime());
                    }
                }
            }
            catch
            {
            }
            return values;
        }

        private static void WriteRecoveryState(string statePath, IEnumerable<DateTime> recoveries)
        {
            try
            {
                Directory.CreateDirectory(Path.GetDirectoryName(statePath));
                File.WriteAllLines(statePath, recoveries.Select(value => value.ToUniversalTime().ToString("O", CultureInfo.InvariantCulture)).ToArray());
            }
            catch
            {
            }
        }

        private static void KillApplicationProcesses(int processId)
        {
            var watchdogProcessId = Process.GetCurrentProcess().Id;
            var descendants = new List<int>();
            try
            {
                var childMap = new Dictionary<int, List<int>>();
                using (var searcher = new ManagementObjectSearcher("SELECT ProcessId, ParentProcessId FROM Win32_Process"))
                using (var results = searcher.Get())
                {
                    foreach (ManagementObject item in results)
                    {
                        var childId = Convert.ToInt32((uint)item["ProcessId"]);
                        var parentId = Convert.ToInt32((uint)item["ParentProcessId"]);
                        List<int> children;
                        if (!childMap.TryGetValue(parentId, out children))
                        {
                            children = new List<int>();
                            childMap[parentId] = children;
                        }
                        children.Add(childId);
                    }
                }

                var queue = new Queue<int>();
                queue.Enqueue(processId);
                while (queue.Count > 0)
                {
                    var parentId = queue.Dequeue();
                    List<int> children;
                    if (!childMap.TryGetValue(parentId, out children)) continue;
                    foreach (var childId in children)
                    {
                        if (childId == watchdogProcessId) continue;
                        descendants.Add(childId);
                        queue.Enqueue(childId);
                    }
                }
            }
            catch
            {
            }

            descendants.Reverse();
            foreach (var descendantId in descendants)
            {
                TryKillProcess(descendantId);
            }
            TryKillProcess(processId);
        }

        private static void TryKillProcess(int processId)
        {
            try
            {
                using (var process = Process.GetProcessById(processId))
                {
                    if (!process.HasExited) process.Kill();
                }
            }
            catch
            {
            }
        }

        private static string JoinArguments(IEnumerable<string> arguments)
        {
            return string.Join(" ", arguments.Select(QuoteArgument).ToArray());
        }

        private static string QuoteArgument(string value)
        {
            if (string.IsNullOrEmpty(value)) return "\"\"";
            if (!value.Any(character => char.IsWhiteSpace(character) || character == '"')) return value;
            var builder = new StringBuilder("\"");
            var backslashes = 0;
            foreach (var character in value)
            {
                if (character == '\\')
                {
                    backslashes++;
                    continue;
                }
                if (character == '"')
                {
                    builder.Append('\\', (backslashes * 2) + 1);
                    builder.Append('"');
                    backslashes = 0;
                    continue;
                }
                builder.Append('\\', backslashes);
                backslashes = 0;
                builder.Append(character);
            }
            builder.Append('\\', backslashes * 2);
            builder.Append('"');
            return builder.ToString();
        }

        private static void WriteLog(Options options, string message)
        {
            if (string.IsNullOrWhiteSpace(options.LogPath)) return;
            try
            {
                Directory.CreateDirectory(Path.GetDirectoryName(options.LogPath));
                File.AppendAllText(options.LogPath, "[" + DateTime.UtcNow.ToString("O", CultureInfo.InvariantCulture) + "] [INFO] [Watchdog] " + message + Environment.NewLine, Encoding.UTF8);
            }
            catch
            {
            }
        }

        private static void CleanupSignalFiles(Options options)
        {
            TryDelete(options.HeartbeatPath);
            TryDelete(options.ShutdownPath);
        }

        private static void TryDelete(string filePath)
        {
            try
            {
                if (!string.IsNullOrWhiteSpace(filePath) && File.Exists(filePath)) File.Delete(filePath);
            }
            catch
            {
            }
        }
    }
}
