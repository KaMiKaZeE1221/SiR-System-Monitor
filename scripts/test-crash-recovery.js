const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { AppLogger } = require('../appLogger');

const root = path.resolve(__dirname, '..');
const mainSource = fs.readFileSync(path.join(root, 'main.js'), 'utf8');
const rendererSource = fs.readFileSync(path.join(root, 'app.js'), 'utf8');
const sensorSource = fs.readFileSync(path.join(root, 'sensorReader.js'), 'utf8');
const htmlSource = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
const watchdogSource = fs.readFileSync(path.join(root, 'sensor-host', 'WatchdogProgram.cs'), 'utf8');

assert(mainSource.includes("spawn(watchdogPath"), 'Main process does not start the external watchdog.');
assert(mainSource.includes("mainWindow.webContents.on('render-process-gone'"), 'Renderer crash recovery is missing.');
assert(mainSource.includes("app.on('child-process-gone'"), 'GPU/child-process recovery is missing.');
assert(mainSource.includes("ipcMain.on('app:health-ack'"), 'Main process does not receive renderer health acknowledgements.');
assert(rendererSource.includes("ipcRenderer.on('app:health-check'"), 'Renderer health acknowledgement is missing.');
assert(sensorSource.includes('terminateUnresponsiveHost(requestChild, timeoutError)'), 'Timed-out native sensor hosts are not terminated.');
assert(sensorSource.includes('this.recoveryCount += 1'), 'Native collector recoveries are not tracked.');
assert(sensorSource.includes('const HOST_SNAPSHOT_HOLD_MS = 30000;'), 'The last valid sensor snapshot is not retained through enhanced-host recovery.');
assert(htmlSource.includes('id="enableFileLogging"'), 'Readable logging setting is missing.');
assert(mainSource.includes('enableFileLogging: settings?.enableFileLogging === true'), 'Main-process logging preference normalization is missing.');
assert(rendererSource.includes('enableFileLogging: input?.enableFileLogging === true'), 'Renderer logging preference normalization is missing.');
assert(mainSource.includes("ipcMain.on('logging:activity'"), 'Readable renderer activity is not forwarded to the main-process logger.');
assert(rendererSource.includes('function logSensorRuntimeStatus('), 'Sensor discovery and runtime milestones are not written to the readable log.');
assert(rendererSource.includes("logReadableActivity(\n    'Fan Control'"), 'Fan-control configuration changes are not written to the readable log.');
assert(rendererSource.includes('Sensor sources changed:'), 'Sensor provider changes are not written to the readable log.');
assert(mainSource.includes("'logs.txt'"), 'Readable logs are not included in support bundles.');
assert(watchdogSource.includes('MaximumRecoveriesPerWindow = 3'), 'Watchdog crash-loop protection is missing.');
assert(watchdogSource.includes('ResumeGraceSeconds'), 'Watchdog sleep/resume protection is missing.');
assert(watchdogSource.includes('childId == watchdogProcessId'), 'Watchdog does not exclude itself when terminating a hung application tree.');

const tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'sir-logger-test-'));
const preferredDirectory = path.join(tempRoot, 'preferred');
const fallbackDirectory = path.join(tempRoot, 'fallback');
try {
  const logger = new AppLogger({ preferredDirectory, fallbackDirectory, maxBytes: 64 * 1024, backups: 2 });
  const status = logger.setEnabled(true);
  assert.strictEqual(status.enabled, true, 'Logger could not be enabled.');
  assert.strictEqual(status.usingFallback, false, 'Logger unexpectedly used its fallback directory.');
  assert(logger.log('INFO', 'Test', 'Readable logging test entry.'), 'Logger did not write a test entry.');
  assert(logger.readTail().includes('Readable logging test entry.'), 'Logger tail did not contain the test entry.');
  assert(logger.clear(), 'Logger could not clear the current log.');
  assert(logger.readTail().includes('Log file cleared.'), 'Logger did not record the clear operation.');
} finally {
  fs.rmSync(tempRoot, { recursive: true, force: true });
}

const watchdogPath = path.join(root, 'sensor-host', 'bin', 'SiR.Watchdog.exe');
if (fs.existsSync(watchdogPath)) {
  const result = spawnSync(watchdogPath, ['--self-test'], { encoding: 'utf8', windowsHide: true });
  assert.strictEqual(result.status, 0, `Watchdog self-test failed: ${result.stderr || result.stdout}`);
}

console.log('Crash recovery and readable logging tests passed.');
