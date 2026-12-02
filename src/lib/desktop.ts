import { invoke, isTauri } from '@tauri-apps/api/core';
import type { Device, Snapshot } from '../types/telemetry';

let snapshotRequest: Promise<Snapshot | null> | undefined;

export const desktop = {
  available: isTauri,
  snapshot() {
    // React may restart an effect before its first IPC response arrives.
    snapshotRequest ??= invoke<Snapshot | null>('get_snapshot').finally(() => {
      snapshotRequest = undefined;
    });
    return snapshotRequest;
  },
  devices: () => invoke<Device[]>('list_devices'),
  refresh: (seconds: number) => invoke<void>('set_refresh_interval', { seconds }),
};
