(() => {
  'use strict';

  const tauriInvoke = window.__TAURI__?.core?.invoke;
  if (typeof tauriInvoke !== 'function') {
    throw new Error('The SiR Rust bridge requires the Tauri runtime.');
  }

  const modules = Object.create(null);
  const listeners = new Map();
  let monitoringTimer = null;

  function emit(channel, payload) {
    for (const listener of listeners.get(channel) || []) {
      try {
        listener({ sender: ipcRenderer }, payload);
      } catch (error) {
        console.error(`Rust bridge listener failed for ${channel}`, error);
      }
    }
  }

  if (window.__TAURI__?.event?.listen) {
    void window.__TAURI__.event.listen('sir-ipc', (event) => {
      const message = event?.payload || {};
      if (message.channel) emit(String(message.channel), message.payload);
    });
  }

  async function invokeChannel(channel, ...args) {
    if (channel === 'monitoring:set-refresh-interval') {
      const result = await tauriInvoke('bridge_invoke', { channel, args });
      const intervalMs = Math.max(250, Number(result?.intervalMs) || 1000);
      if (monitoringTimer) window.clearInterval(monitoringTimer);
      monitoringTimer = window.setInterval(() => {
        emit('monitoring:tick', { timestamp: Date.now(), intervalMs });
      }, intervalMs);
      return result;
    }
    return tauriInvoke('bridge_invoke', { channel, args });
  }

  const ipcRenderer = {
    invoke: invokeChannel,
    send(channel, ...args) {
      void invokeChannel(channel, ...args).catch((error) => {
        console.debug(`Rust bridge send failed for ${channel}: ${error}`);
      });
    },
    on(channel, listener) {
      if (!listeners.has(channel)) listeners.set(channel, new Set());
      listeners.get(channel).add(listener);
      return ipcRenderer;
    },
    once(channel, listener) {
      const wrapper = (event, payload) => {
        ipcRenderer.removeListener(channel, wrapper);
        listener(event, payload);
      };
      return ipcRenderer.on(channel, wrapper);
    },
    removeListener(channel, listener) {
      listeners.get(channel)?.delete(listener);
      return ipcRenderer;
    }
  };

  window.__sirRegisterModule = (id, factory) => {
    const module = { exports: {} };
    factory(module, module.exports, window.require);
    modules[id] = module.exports;
  };
  window.require = (id) => {
    if (Object.prototype.hasOwnProperty.call(modules, id)) return modules[id];
    throw new Error(`Rust compatibility module is unavailable: ${id}`);
  };
  window.__dirname = '.';

  const shell = {
    openExternal(url) {
      return invokeChannel('app-update:open-url', String(url || ''));
    },
    openPath(target) {
      return invokeChannel('shell:open-path', String(target || ''));
    }
  };

  const nodePath = {
    join(...parts) {
      return parts.filter((part) => part !== null && part !== undefined && String(part)).join('\\').replace(/[\\/]+/g, '\\');
    }
  };
  const nodeFs = {
    existsSync() { return false; },
    readFileSync() { throw new Error('Synchronous file access is unavailable in the Rust renderer.'); }
  };
  const nodeOs = { networkInterfaces() { return {}; } };
  const nodeCrypto = {
    randomBytes(length) {
      const bytes = new Uint8Array(Math.max(0, Number(length) || 0));
      window.crypto.getRandomValues(bytes);
      bytes.toString = (encoding) => encoding === 'hex'
        ? Array.from(bytes, (value) => value.toString(16).padStart(2, '0')).join('')
        : String.fromCharCode(...bytes);
      return bytes;
    }
  };
  const childProcess = {
    execFile(command, args, _options, callback) {
      const done = typeof _options === 'function' ? _options : callback;
      if (String(command).toLowerCase() !== 'ping') {
        queueMicrotask(() => done?.(new Error(`Unsupported Rust renderer command: ${command}`), '', ''));
        return { kill() {} };
      }
      const host = Array.isArray(args) ? String(args[args.length - 1] || '') : '';
      void invokeChannel('ping:host', host).then((result) => {
        done?.(result?.ok ? null : new Error(result?.error || 'Ping failed'), result?.stdout || '', result?.stderr || '');
      }).catch((error) => done?.(error, '', String(error)));
      return { kill() {} };
    }
  };
  const nodeHttp = {
    createServer() {
      const handlers = new Map();
      return {
        on(event, handler) { handlers.set(event, handler); return this; },
        listen() {
          queueMicrotask(() => handlers.get('error')?.(new Error('The Rust Web Monitor service has not been migrated yet.')));
          return this;
        },
        close(callback) { queueMicrotask(() => callback?.()); },
        address() { return null; }
      };
    }
  };

  modules.electron = { shell, ipcRenderer };
  modules.path = nodePath;
  modules.fs = nodeFs;
  modules.os = nodeOs;
  modules.crypto = nodeCrypto;
  modules.http = nodeHttp;
  modules.child_process = childProcess;
  modules['./package.json'] = {
    name: 'sir-system-monitor-rust',
    productName: 'SiR System Monitor Rust Preview',
    version: '0.1.0',
    repository: { type: 'git', url: 'https://github.com/KaMiKaZeE1221/SiR-System-Monitor' }
  };

  const GROUPS = ['fps', 'cpu', 'gpu', 'ram', 'psu', 'fans', 'network', 'drives', 'latency', 'app', 'other'];
  const createBuckets = () => Object.fromEntries(GROUPS.map((group) => [group, []]));
  const numericValue = (sensor) => {
    const value = Number(sensor?.value);
    return Number.isFinite(value) ? value : null;
  };

  class RustSensorReader {
    constructor() {
      this.fanControl = { enabled: false, lowRpmSafetyEnabled: true, channels: [] };
    }

    setFanControlConfiguration(configuration) {
      this.fanControl = configuration && typeof configuration === 'object'
        ? configuration
        : { enabled: false, lowRpmSafetyEnabled: true, channels: [] };
    }

    createBuiltinProviderData(snapshot) {
      if (!snapshot || !Array.isArray(snapshot.sensors)) return null;
      const groupedSensors = createBuckets();
      const availableSensors = [];
      for (const raw of snapshot.sensors) {
        if (!raw || !raw.id) continue;
        const number = Number(raw.value);
        if (!Number.isFinite(number) && typeof raw.value !== 'string') continue;
        const group = Object.prototype.hasOwnProperty.call(groupedSensors, raw.group) ? raw.group : 'other';
        const sensor = {
          id: String(raw.id),
          name: String(raw.name || raw.id),
          value: Number.isFinite(number) ? number : raw.value,
          units: String(raw.units || ''),
          group,
          provider: String(raw.provider || 'builtin'),
          hardwareType: String(raw.hardwareType || ''),
          sensorType: String(raw.sensorType || ''),
          defaultEnabled: raw.defaultEnabled !== false
        };
        groupedSensors[group].push(sensor);
        availableSensors.push(sensor);
      }

      const findById = (id) => availableSensors.find((sensor) => sensor.id === id);
      const findByName = (group, pattern, units = '') => (groupedSensors[group] || []).find((sensor) => {
        const unitMatch = !units || String(sensor.units).toLowerCase() === units.toLowerCase();
        return unitMatch && pattern.test(String(sensor.name || ''));
      });
      const findType = (group, type) => (groupedSensors[group] || []).filter((sensor) =>
        String(sensor.sensorType || '').toLowerCase() === String(type).toLowerCase()
      );
      const positive = (sensor) => {
        const value = numericValue(sensor);
        return value !== null && value > 0 ? value : null;
      };
      const cpuPowers = findType('cpu', 'Power');
      const cpuPower = cpuPowers.find((sensor) => /package/i.test(sensor.name)) || cpuPowers[0];
      const fps = findByName('fps', /\bfps\b/i, 'FPS');
      const frameTime = findByName('fps', /frame\s*time|frametime/i, 'ms');

      return {
        fps: numericValue(fps) || 0,
        frameTime: numericValue(frameTime) || 0,
        cpuTemp: positive(findByName('cpu', /tctl|tdie|package|cpu.*temp/i, 'C')),
        cpuLoad: numericValue(findById('builtin_os_cpu_load')),
        cpuPower: numericValue(cpuPower),
        cpuFreq: positive(findByName('cpu', /average|cpu.*clock|cpu.*frequency/i, 'MHz')),
        gpuTemp: positive(findByName('gpu', /gpu core|gpu.*temp/i, 'C')),
        gpuLoad: numericValue(findByName('gpu', /gpu core|gpu.*load/i, '%')),
        gpuMemory: numericValue(findByName('gpu', /gpu memory used/i)),
        gpuPower: numericValue(findByName('gpu', /gpu package|gpu.*power/i, 'W')),
        gpuFreq: positive(findByName('gpu', /gpu core|gpu.*clock/i, 'MHz')),
        ramUsage: numericValue(findById('builtin_os_memory_load')),
        psuTemp: positive(findByName('psu', /temp/i, 'C')),
        fanSpeeds: (groupedSensors.fans || [])
          .filter((sensor) => String(sensor.units).toLowerCase() === 'rpm')
          .map((sensor) => ({ name: sensor.name, value: sensor.value, units: sensor.units })),
        availableSensors,
        groupedSensors,
        timestamp: Number(snapshot.timestamp) || Date.now(),
        source: snapshot.diagnostics?.enhancedAvailable ? 'builtin+enhanced' : 'builtin',
        diagnostics: snapshot.diagnostics || {},
        fanControls: Array.isArray(snapshot.fanControls) ? snapshot.fanControls : []
      };
    }

    async getEnhancedData(_mode = 'builtin', options = {}) {
      const providers = options.providers || {};
      if (providers.builtin === false) {
        return { cpu: null, gpu: null, fans: null, psu: null, motherboard: null, external: null, memory: null, system: null };
      }
      const snapshot = await tauriInvoke('get_snapshot', {
        enhanced: providers.enhanced === true,
        fanControl: this.fanControl
      });
      return {
        cpu: null,
        gpu: null,
        fans: null,
        psu: null,
        motherboard: null,
        external: this.createBuiltinProviderData(snapshot),
        memory: null,
        system: null
      };
    }

    async close() {
      await tauriInvoke('shutdown_sensor_host');
    }
  }

  modules['./sensorReader'] = RustSensorReader;

  window.addEventListener('error', (event) => {
    ipcRenderer.send('logging:renderer-event', {
      level: 'ERROR',
      source: 'Rust Renderer',
      message: event.message || 'Unhandled renderer error',
      detail: event.error?.stack || ''
    });
  });
  window.addEventListener('unhandledrejection', (event) => {
    ipcRenderer.send('logging:renderer-event', {
      level: 'ERROR',
      source: 'Rust Renderer',
      message: String(event.reason?.message || event.reason || 'Unhandled promise rejection'),
      detail: event.reason?.stack || ''
    });
  });
  window.addEventListener('beforeunload', () => {
    if (monitoringTimer) window.clearInterval(monitoringTimer);
    void tauriInvoke('shutdown_sensor_host').catch(() => {});
  });

  window.addEventListener('DOMContentLoaded', () => {
    if (/overlay-rust\.html$/i.test(window.location.pathname)) return;
    const badge = document.createElement('div');
    badge.className = 'rust-migration-badge';
    badge.textContent = 'RUST PREVIEW';
    badge.title = 'Rust/Tauri migration build. Some system integrations are still being ported.';
    document.body.appendChild(badge);
  });
})();
