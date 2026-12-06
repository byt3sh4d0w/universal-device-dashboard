import { invoke, isTauri } from '@tauri-apps/api/core';
import type { InventoryEntry, Metric, Snapshot } from '../types/telemetry';
import { readDeviceResponse, readInventoryResponse, readSnapshotResponse } from './telemetryWire';

export type InventoryKind = 'services' | 'applications';

export interface PairingSession {
  code: string | null;
  address: string;
  expiresAtMs: number;
  codeExpiresAtMs: number | null;
  trustedViewers: string[];
  persistentTrust: boolean;
  discoveryAvailable: boolean;
  lastReadAtMs: number | null;
}

interface RemoteSharing {
  suggestedAddress: string | null;
  session: PairingSession | null;
  savedViewers: string[];
}

let snapshotRequest: Promise<Snapshot | null> | undefined;
const inventoryRequests: Partial<Record<InventoryKind, Promise<Metric<InventoryEntry[]>>>> = {};

export const desktop = {
  available: isTauri,
  snapshot() {
    // React may restart an effect before its first IPC response arrives.
    snapshotRequest ??= invoke<unknown>('get_snapshot').then(readSnapshotResponse).finally(() => {
      snapshotRequest = undefined;
    });
    return snapshotRequest;
  },
  devices: () => invoke<unknown>('list_devices').then(readDeviceResponse),
  inventory(kind: InventoryKind) {
    inventoryRequests[kind] ??= invoke<unknown>('list_inventory', { kind }).then(readInventoryResponse)
      .finally(() => { delete inventoryRequests[kind]; });
    return inventoryRequests[kind];
  },
  refresh: (seconds: number) => invoke<void>('set_refresh_interval', { seconds }),
  requestProcessEnd: (pid: number, startTime: number) => invoke<boolean>('request_process_end', { pid, startTime }),
  remoteSharing: () => invoke<RemoteSharing>('remote_sharing'),
  startRemoteSharing: (address: string, durationMinutes: number) => invoke<PairingSession>('start_remote_sharing', { address, durationMinutes }),
  stopRemoteSharing: () => invoke<void>('stop_remote_sharing'),
  revokeRemoteViewer: (id: string) => invoke<void>('revoke_remote_viewer', { id }),
  createRemoteInvitation: () => invoke<PairingSession>('create_remote_invitation'),
};
