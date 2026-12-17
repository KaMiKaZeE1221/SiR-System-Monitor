'use strict';

const assert = require('assert');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const readerSource = fs.readFileSync(path.join(root, 'sensor-host', 'PresentMonFpsReader.cs'), 'utf8');
const hostSource = fs.readFileSync(path.join(root, 'sensor-host', 'Program.cs'), 'utf8');
const buildSource = fs.readFileSync(path.join(root, 'scripts', 'build-sensor-host.ps1'), 'utf8');
const appSource = fs.readFileSync(path.join(root, 'app.js'), 'utf8');
const htmlSource = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
const expectedHash = 'D74183E7AE630F72CD3690BE0373ECBFDC6CBB86578148AAB8FA2A7166068F34';

assert(
  buildSource.includes('PresentMon-2.4.1-x64.exe') && buildSource.includes(expectedHash),
  'The official PresentMon binary is not pinned and hash-verified.'
);
assert(
  readerSource.includes('--v1_metrics') &&
    readerSource.includes('--v2_metrics') &&
    readerSource.includes('--no_track_gpu --no_track_input --track_frame_type') &&
    readerSource.includes('FrameGenerationProbeDurationMilliseconds') &&
    readerSource.includes('FrameGenerationProbeIntervalMilliseconds') &&
    readerSource.includes('RestartCaptureLocked(true)') &&
    readerSource.includes('RestartCaptureLocked(false)') &&
    readerSource.includes('GetHeldSnapshotLocked') &&
    readerSource.includes('private const int RetryDelayMilliseconds = 1250') &&
    readerSource.includes('private const int SnapshotHoldMilliseconds = 12000') &&
    readerSource.includes('CaptureStallRecoveryMilliseconds') &&
    readerSource.includes('CaptureRecoveryCooldownMilliseconds') &&
    readerSource.includes('TryRecoverStalledCaptureLocked') &&
    readerSource.includes('CompleteFrameGenerationProbeLocked') &&
    readerSource.includes('FrameGenerationStateRetentionMilliseconds') &&
    readerSource.includes('UpdateFrameGenerationStateLocked') &&
    readerSource.includes('IsSiRProcess(foregroundProcessId)') &&
    readerSource.includes('IsProcessAlive(_lastSnapshot.ProcessId)') &&
    readerSource.includes('DetectGpuAdapters()') &&
    readerSource.includes('FrameType') &&
    readerSource.includes('GeneratedFramesPerSecond') &&
    readerSource.includes('IsGeneratedFrameType') &&
    readerSource.includes('MsBetweenDisplayChange') &&
    readerSource.includes('MsBetweenPresents') &&
    readerSource.includes('CleanupOrphanedTraceSessions') &&
    readerSource.includes('LegacyGeneratedFramesSessionPrefix') &&
    readerSource.includes('LegacyDiagnosticSessionNames') &&
    readerSource.includes('SiRHeaderProbeV2') &&
    readerSource.includes('--stop_existing_session') &&
    readerSource.includes('GetForegroundProcessId()') &&
    readerSource.includes('_lastActiveProcessId') &&
    readerSource.includes('TrimSamples(swapChain, newestQpcMilliseconds - SampleRetentionMilliseconds)') &&
    !readerSource.includes('FrameGenerationSessionPrefix') &&
    !readerSource.includes('_frameGenerationProcess') &&
    !readerSource.includes('Stopwatch.GetTimestamp()'),
  'The single-session adaptive FPS and frame-generation capture path is incomplete.'
);
assert(
  hostSource.includes('builtin_presentmon_fps') &&
    hostSource.includes('builtin_presentmon_frametime') &&
    hostSource.includes('builtin_presentmon_generated_fps') &&
    hostSource.includes('nativeFpsRunning') &&
    hostSource.includes('nativeFpsGpuVendor') &&
    hostSource.includes('nativeFpsCaptureMethod') &&
    hostSource.includes('nativeFpsCaptureRecoveries') &&
    hostSource.includes('nativeFrameGenerationActive') &&
    hostSource.includes('nativeFrameGenerationMethod') &&
    hostSource.includes('nativeFrameGenerationTrackingRunning') &&
    hostSource.includes('nativeFpsRecoveredTraceSessions') &&
    hostSource.includes('BuildFrameGenerationSensorName') &&
    hostSource.includes('"AFMF FPS"') &&
    hostSource.includes('"XeSS-FG FPS"') &&
    hostSource.includes('"DLSS Frame Generation FPS"') &&
    hostSource.includes('snapshot.DisplayedFramesPerSecond'),
  'Native FPS sensors or GPU-aware diagnostics are missing from the native host.'
);
assert(
  htmlSource.includes('id="nativeFpsStatus"') &&
    htmlSource.includes('data-section-key="monitoring_sensor_sources"') &&
    !htmlSource.includes('<div class="settings-group-title">Data Sources</div>') &&
    appSource.includes('FPS capture active'),
  'Native FPS runtime status is not exposed under Monitoring > Sensor Sources.'
);

const executablePath = path.join(root, 'sensor-host', 'bin', 'PresentMon.exe');
if (fs.existsSync(executablePath)) {
  const actualHash = crypto.createHash('sha256').update(fs.readFileSync(executablePath)).digest('hex').toUpperCase();
  assert.strictEqual(actualHash, expectedHash, 'The built PresentMon payload hash is incorrect.');
}

console.log('Vendor-neutral native FPS support checks passed.');
