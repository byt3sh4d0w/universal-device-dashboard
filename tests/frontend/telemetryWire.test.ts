import { invoke } from '@tauri-apps/api/core';
import { describe, expect, it, vi } from 'vitest';
import { desktop } from '../../src/lib/desktop';
import { readSnapshotResponse } from '../../src/lib/telemetryWire';
import { makeSnapshot, ok } from './fixtures';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: () => true }));

describe('telemetry IPC boundary', () => {
  it('rejects a malformed collection before handing it to the UI and retries on the next request', async () => {
    const valid = makeSnapshot();
    const ipc = vi.mocked(invoke);
    ipc.mockResolvedValueOnce({ ...valid, network: ok({ name: 'invalid array' }) });
    ipc.mockResolvedValueOnce(valid);
    const first = desktop.snapshot();
    expect(desktop.snapshot()).toBe(first);
    await expect(first).rejects.toThrow('Invalid telemetry snapshot response');
    await expect(desktop.snapshot()).resolves.toBe(valid);
    expect(ipc).toHaveBeenNthCalledWith(1, 'get_snapshot');
    expect(ipc).toHaveBeenNthCalledWith(2, 'get_snapshot');
  });

  it('accepts a starting collector, real zeroes and missing metrics', () => {
    const valid = makeSnapshot();
    expect(readSnapshotResponse(null)).toBeNull();
    expect(readSnapshotResponse(valid)).toBe(valid);
    expect(() => readSnapshotResponse({ ...valid, schemaVersion: 2 })).toThrow();
    expect(() => readSnapshotResponse({ ...valid, sampledAtMs: Number.MAX_SAFE_INTEGER })).toThrow();
    expect(() => readSnapshotResponse({ ...valid, gpu: { status: 'ok', value: null, reason: null } })).toThrow();
  });

  it('rejects invalid devices while preserving an empty starting registry', async () => {
    const ipc = vi.mocked(invoke);
    ipc.mockResolvedValueOnce([{ ...makeSnapshot().device, status: 'made up' }]);
    ipc.mockResolvedValueOnce([]);
    await expect(desktop.devices()).rejects.toThrow('Invalid local device response');
    await expect(desktop.devices()).resolves.toEqual([]);
  });
});
