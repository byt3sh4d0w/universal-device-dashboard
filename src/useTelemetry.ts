import { useCallback, useEffect, useRef, useState } from 'react';
import { desktop } from './lib/desktop';
import type { Preferences } from './lib/settings';
import { acceptSnapshot, initialData, isStale } from './lib/telemetry';
import type { Device } from './types/telemetry';

const QUICK_POLL_MS = 250;
const COLLECTION_GRACE_MS = 75;
const STARTUP_DELAY_MS = 12_000;

export function useTelemetry(preferences: Preferences, includeProcesses = true) {
  const [available] = useState(desktop.available);
  const [data, setData] = useState(initialData);
  const [devices, setDevices] = useState<Device[] | null>(null);
  const [deviceError, setDeviceError] = useState(false);
  const [connectionError, setConnectionError] = useState(false);
  const [startupDelayed, setStartupDelayed] = useState(false);
  const [stale, setStale] = useState(false);
  const activePreferences = useRef(preferences);
  const includeProcessesRef = useRef(includeProcesses);
  const lastSequenceRef = useRef<number | null>(null);
  const retrySnapshot = useRef<() => void>(undefined);
  const retryDevices = useRef<() => void>(undefined);

  useEffect(() => {
    const intervalChanged = activePreferences.current.refreshSeconds !== preferences.refreshSeconds;
    const modeChanged = activePreferences.current.performanceMode !== preferences.performanceMode;
    activePreferences.current = preferences;
    if (modeChanged && typeof desktop.setPerformanceMode === 'function' && !document.hidden) {
      void desktop.setPerformanceMode(preferences.performanceMode ?? 'live');
    }
    if (intervalChanged) retrySnapshot.current?.();
  }, [preferences]);

  useEffect(() => {
    const becameIncluded = !includeProcessesRef.current && includeProcesses;
    includeProcessesRef.current = includeProcesses;
    if (becameIncluded) {
      lastSequenceRef.current = null;
      retrySnapshot.current?.();
    }
  }, [includeProcesses]);

  useEffect(() => {
    if (!available) return;
    let disposed = false;
    let running = false;
    let checkingDevices = false;
    let timer: number | undefined;
    let consecutiveFailures = 0;
    let lastSampleAt: number | undefined;
    const startedAt = Date.now();

    async function poll() {
      if (running || disposed) return;
      window.clearTimeout(timer);
      running = true;
      try {
        const snapshot = typeof desktop.snapshotIfNewer === 'function'
          ? await desktop.snapshotIfNewer(lastSequenceRef.current, includeProcessesRef.current)
          : await desktop.snapshot();
        if (disposed) return;
        consecutiveFailures = 0;
        setConnectionError(false);
        if (snapshot) {
          lastSampleAt = snapshot.sampledAtMs;
          lastSequenceRef.current = snapshot.sequence;
          const preferences = activePreferences.current;
          setData((current) => acceptSnapshot(current, snapshot, preferences));
        }
      } catch {
        if (!disposed) {
          consecutiveFailures += 1;
          setConnectionError(true);
        }
      } finally {
        running = false;
        if (!disposed) {
          const seconds = activePreferences.current.refreshSeconds;
          const interval = seconds * 1_000;
          const now = Date.now();
          let delay = interval;
          if (consecutiveFailures) {
            delay = Math.min(interval * 2 ** Math.min(consecutiveFailures, 4), 15_000);
          } else if (lastSampleAt === undefined) {
            if (now - startedAt < STARTUP_DELAY_MS) delay = QUICK_POLL_MS;
          } else if (!isStale(lastSampleAt, now, seconds)) {
            // Published readings start on the worker's cadence, plus collection time.
            delay = Math.min(interval, Math.max(QUICK_POLL_MS, lastSampleAt + interval + COLLECTION_GRACE_MS - now));
          }
          timer = window.setTimeout(poll, delay);
        }
      }
    }

    async function discoverDevices() {
      if (checkingDevices || disposed) return;
      checkingDevices = true;
      try {
        const registry = await desktop.devices();
        if (!disposed) {
          setDevices(registry);
          setDeviceError(false);
        }
      } catch {
        if (!disposed) setDeviceError(true);
      } finally {
        checkingDevices = false;
      }
    }

    const onVisibility = () => {
      if (typeof desktop.setPerformanceMode === 'function') {
        const targetMode = document.hidden
          ? 'background'
          : (activePreferences.current.performanceMode ?? 'live');
        void desktop.setPerformanceMode(targetMode);
      }
      if (!document.hidden) {
        void poll();
      }
    };

    retrySnapshot.current = poll;
    retryDevices.current = discoverDevices;
    window.addEventListener('focus', poll);
    document.addEventListener('visibilitychange', onVisibility);
    void poll();
    void discoverDevices();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
      window.removeEventListener('focus', poll);
      document.removeEventListener('visibilitychange', onVisibility);
      retrySnapshot.current = undefined;
      retryDevices.current = undefined;
    };
  }, [available]);

  const lastSampleAt = data.snapshot?.sampledAtMs;
  const { refreshSeconds } = preferences;
  useEffect(() => {
    if (!available || lastSampleAt !== undefined) return;
    const timer = window.setTimeout(() => setStartupDelayed(true), STARTUP_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [available, lastSampleAt]);

  useEffect(() => {
    if (lastSampleAt === undefined) return;
    const now = Date.now();
    const expired = isStale(lastSampleAt, now, refreshSeconds);
    setStale(expired);
    if (expired) return;
    const freshnessMs = Math.max(5_000, refreshSeconds * 3_000);
    const timer = window.setTimeout(() => setStale(true), freshnessMs - (now - lastSampleAt));
    return () => window.clearTimeout(timer);
  }, [lastSampleAt, refreshSeconds]);

  const retry = useCallback(() => {
    retrySnapshot.current?.();
    if (deviceError) retryDevices.current?.();
  }, [deviceError]);

  const localDevice = data.snapshot?.device;
  const registry = localDevice && !devices?.some((device) => device.id === localDevice.id)
    ? [...(devices ?? []), localDevice]
    : devices;
  return {
    available,
    data,
    devices: registry,
    deviceError,
    connectionError,
    stale,
    startupDelayed: startupDelayed && lastSampleAt === undefined,
    retry,
  };
}
