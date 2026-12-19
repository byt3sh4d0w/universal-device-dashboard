import { invoke, isTauri } from '@tauri-apps/api/core';
import type { InventoryEntry, Metric, PerformanceMode, Snapshot } from '../types/telemetry';
import { readDeviceResponse, readInventoryResponse, readSnapshotResponse } from './telemetryWire';

export type InventoryKind = 'services' | 'applications';
export type ProcessActionKind =
  | 'graceful_close'
  | 'force_terminate'
  | 'suspend'
  | 'resume'
  | 'set_priority'
  | 'end_tree'
  | 'end_application';
export type ProcessPriority = 'low' | 'below_normal' | 'normal' | 'above_normal' | 'high';
export type ServiceAction = 'start' | 'stop' | 'restart';

export interface ProcessActionReport {
  targeted: number;
  succeeded: number[];
  remaining: number[];
  failed: { pid: number; reason: string }[];
  message: string;
}

export interface StartupEntry {
  id: string;
  name: string;
  command: string | null;
  enabled: boolean;
  source: string;
  canToggle: boolean;
}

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
  snapshotIfNewer(lastSequence: number | null, includeProcesses: boolean) {
    snapshotRequest ??= invoke<unknown>('get_snapshot_if_newer', { lastSequence, includeProcesses })
      .then((res) => (res === null ? null : readSnapshotResponse(res)))
      .finally(() => {
        snapshotRequest = undefined;
      });
    return snapshotRequest;
  },
  setPerformanceMode: (mode: PerformanceMode) => invoke<void>('set_performance_mode', { mode }),
  devices: () => invoke<unknown>('list_devices').then(readDeviceResponse),
  inventory(kind: InventoryKind) {
    inventoryRequests[kind] ??= invoke<unknown>('list_inventory', { kind }).then(readInventoryResponse)
      .finally(() => { delete inventoryRequests[kind]; });
    return inventoryRequests[kind];
  },
  refresh: (seconds: number) => invoke<void>('set_refresh_interval', { seconds }),
  requestProcessEnd: (pid: number, startTime: number) => invoke<boolean>('request_process_end', { pid, startTime }),
  executeProcessAction: (
    pid: number,
    startTime: number,
    action: ProcessActionKind,
    priority?: ProcessPriority,
  ) => invoke<ProcessActionReport>('execute_process_action', { pid, startTime, action, priority }),
  openProcessLocation: (pid: number, startTime: number) => invoke<void>('open_process_location', { pid, startTime }),
  getProcessPss: (pids: number[]) => invoke<number | null>('get_process_pss', { pids }),
  getProcessIcons: (keys: string[]) => invoke<Record<string, string>>('get_process_icons', { keys }),
  listStartupEntries: () => invoke<StartupEntry[]>('list_startup_entries'),
  setStartupEnabled: (id: string, enabled: boolean) => invoke<StartupEntry>('set_startup_enabled', { id, enabled }),
  controlService: (unitName: string, action: ServiceAction) => invoke<string>('control_service', { unitName, action }),
  remoteSharing: () => invoke<RemoteSharing>('remote_sharing'),
  startRemoteSharing: (address: string, durationMinutes: number) => invoke<PairingSession>('start_remote_sharing', { address, durationMinutes }),
  stopRemoteSharing: () => invoke<void>('stop_remote_sharing'),
  revokeRemoteViewer: (id: string) => invoke<void>('revoke_remote_viewer', { id }),
  createRemoteInvitation: () => invoke<PairingSession>('create_remote_invitation'),
};
