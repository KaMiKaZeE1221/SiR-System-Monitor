const fs = require('fs');
const path = require('path');

const DEFAULT_MAX_BYTES = 5 * 1024 * 1024;
const DEFAULT_BACKUPS = 3;

function stringifyError(error) {
  if (!error) return '';
  if (error instanceof Error) return `${error.stack || error.message || String(error)}`;
  if (typeof error === 'string') return error;
  try {
    return JSON.stringify(error);
  } catch (serializationError) {
    return String(error);
  }
}

class AppLogger {
  constructor(options = {}) {
    this.preferredDirectory = options.preferredDirectory || '';
    this.fallbackDirectory = options.fallbackDirectory || '';
    this.fileName = options.fileName || 'logs.txt';
    this.maxBytes = Math.max(64 * 1024, Number(options.maxBytes) || DEFAULT_MAX_BYTES);
    this.backups = Math.max(1, Math.min(10, Number(options.backups) || DEFAULT_BACKUPS));
    this.enabled = false;
    this.filePath = '';
    this.usingFallback = false;
    this.fallbackReason = '';
  }

  configure(options = {}) {
    if (typeof options.preferredDirectory === 'string') this.preferredDirectory = options.preferredDirectory;
    if (typeof options.fallbackDirectory === 'string') this.fallbackDirectory = options.fallbackDirectory;
    if (typeof options.fileName === 'string' && options.fileName.trim()) this.fileName = options.fileName.trim();
    if (Number.isFinite(Number(options.maxBytes))) this.maxBytes = Math.max(64 * 1024, Number(options.maxBytes));
    if (Number.isFinite(Number(options.backups))) this.backups = Math.max(1, Math.min(10, Number(options.backups)));
    if (this.enabled) this.resolveWritableTarget();
    return this.getStatus();
  }

  testDirectory(directory) {
    if (!directory) throw new Error('No log directory is configured.');
    fs.mkdirSync(directory, { recursive: true });
    const probePath = path.join(directory, `.sir-log-probe-${process.pid}-${Date.now()}.tmp`);
    fs.writeFileSync(probePath, 'ok', 'utf8');
    fs.unlinkSync(probePath);
    return path.join(directory, this.fileName);
  }

  resolveWritableTarget() {
    this.filePath = '';
    this.usingFallback = false;
    this.fallbackReason = '';
    try {
      this.filePath = this.testDirectory(this.preferredDirectory);
      return this.filePath;
    } catch (preferredError) {
      this.fallbackReason = stringifyError(preferredError).split(/\r?\n/)[0];
    }

    this.filePath = this.testDirectory(this.fallbackDirectory);
    this.usingFallback = true;
    return this.filePath;
  }

  setEnabled(enabled) {
    this.enabled = enabled === true;
    if (!this.enabled) return this.getStatus();
    try {
      this.resolveWritableTarget();
      this.log('INFO', 'Logger', 'Readable file logging enabled.');
    } catch (error) {
      this.enabled = false;
      this.filePath = '';
      this.fallbackReason = stringifyError(error).split(/\r?\n/)[0];
    }
    return this.getStatus();
  }

  rotateIfNeeded(incomingBytes = 0) {
    if (!this.filePath || !fs.existsSync(this.filePath)) return;
    const currentBytes = fs.statSync(this.filePath).size;
    if ((currentBytes + incomingBytes) <= this.maxBytes) return;

    for (let index = this.backups; index >= 1; index -= 1) {
      const source = index === 1
        ? this.filePath
        : path.join(path.dirname(this.filePath), `logs.${index - 1}.txt`);
      const target = path.join(path.dirname(this.filePath), `logs.${index}.txt`);
      if (!fs.existsSync(source)) continue;
      if (fs.existsSync(target)) fs.unlinkSync(target);
      fs.renameSync(source, target);
    }
  }

  log(level, source, message, error = null) {
    if (!this.enabled) return false;
    try {
      if (!this.filePath) this.resolveWritableTarget();
      const suffix = error ? `\n${stringifyError(error)}` : '';
      const line = `[${new Date().toISOString()}] [${String(level || 'INFO').toUpperCase()}] [${String(source || 'App')}] ${String(message || '')}${suffix}\n`;
      this.rotateIfNeeded(Buffer.byteLength(line, 'utf8'));
      fs.appendFileSync(this.filePath, line, 'utf8');
      return true;
    } catch (writeError) {
      return false;
    }
  }

  clear() {
    if (!this.filePath && this.enabled) this.resolveWritableTarget();
    if (!this.filePath) return false;
    fs.mkdirSync(path.dirname(this.filePath), { recursive: true });
    fs.writeFileSync(this.filePath, '', 'utf8');
    this.log('INFO', 'Logger', 'Log file cleared.');
    return true;
  }

  readTail(maxBytes = 512 * 1024) {
    try {
      if (!this.filePath || !fs.existsSync(this.filePath)) return '';
      const stats = fs.statSync(this.filePath);
      const length = Math.min(stats.size, Math.max(1024, Number(maxBytes) || 512 * 1024));
      if (length <= 0) return '';
      const buffer = Buffer.alloc(length);
      const descriptor = fs.openSync(this.filePath, 'r');
      try {
        fs.readSync(descriptor, buffer, 0, length, Math.max(0, stats.size - length));
      } finally {
        fs.closeSync(descriptor);
      }
      return buffer.toString('utf8');
    } catch (error) {
      return '';
    }
  }

  getStatus() {
    return {
      ok: true,
      enabled: this.enabled,
      filePath: this.filePath,
      directory: this.filePath ? path.dirname(this.filePath) : '',
      usingFallback: this.usingFallback,
      fallbackReason: this.fallbackReason,
      maxBytes: this.maxBytes,
      backups: this.backups
    };
  }
}

module.exports = {
  AppLogger,
  stringifyError
};
