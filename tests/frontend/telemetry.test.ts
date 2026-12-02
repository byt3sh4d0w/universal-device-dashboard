import { describe, expect, it } from 'vitest';
import { filterProcesses, processIdentity } from '../../src/lib/processes';
import { defaultPreferences, validPreference } from '../../src/lib/settings';
import { acceptSnapshot, initialData, isStale, MAX_HISTORY, readings, trimHistory } from '../../src/lib/telemetry';
import { makeProcess, makeSnapshot, ok } from './fixtures';

describe('history', () => {
  it('derives percentages and preserves unavailable interface rates', () => {
    const point = readings(makeSnapshot({
      cpu: { status: 'warming_up', value: null, reason: null },
      network: ok([
        { name: 'eth0', receivedBytes: 123, transmittedBytes: 321, receiveBytesPerSecond: 1, transmitBytesPerSecond: 0 },
        { name: 'eth1', receivedBytes: 10, transmittedBytes: 20, receiveBytesPerSecond: null, transmitBytesPerSecond: 0 },
      ]),
    }));
    expect(point).toMatchObject({ cpu: null, memory: 25, storage: 75, rx: null, tx: 0 });
  });

  it('ignores duplicate cache reads and preserves gaps while storage is unavailable', () => {
    const first = acceptSnapshot(initialData, makeSnapshot(), defaultPreferences);
    const duplicate = acceptSnapshot(first, makeSnapshot(), defaultPreferences);
    expect(duplicate).toBe(first);
    const second = acceptSnapshot(first, makeSnapshot({
      sequence: 2,
      sampledAtMs: 71_000,
      disks: { status: 'permission_denied', value: null, reason: null },
    }), defaultPreferences);
    expect(second.history.map(({ time, cpu, storage }) => [time, cpu, storage])).toEqual([
      [60_000, 12, 75],
      [60_001, null, null],
      [71_000, 12, null],
    ]);
    const third = acceptSnapshot(second, makeSnapshot({
      sequence: 3,
      sampledAtMs: 72_000,
      disks: ok([{ id: 'new mount', name: 'test', mountPoint: '/', fileSystem: 'ext4', totalBytes: 1_000, availableBytes: 500 }]),
    }), defaultPreferences);
    expect(third.history.map(({ storage }) => storage)).toEqual([null, null, null, 50]);
  });

  it('limits history by capacity and requested time', () => {
    let state = initialData;
    const preferences = { ...defaultPreferences, historyMinutes: 30 };
    for (let index = 1; index <= 360; index += 1) {
      state = acceptSnapshot(state, makeSnapshot({ sampledAtMs: index * 1_000, sequence: index }), preferences);
    }
    expect(state.history).toHaveLength(MAX_HISTORY);
    expect(state.history[0].time).toBe(61_000);
    expect(trimHistory(state.history, 360_000, 1)[0].time).toBe(300_000);
    expect(isStale(60_000, 65_999, 2)).toBe(false);
    expect(isStale(60_000, 66_000, 2)).toBe(true);
  });

  it('records bounded crossings, ignores repeated readings, and rearms after recovery', () => {
    let state = initialData;
    for (let sequence = 1; sequence <= 205; sequence += 1) {
      state = acceptSnapshot(state, makeSnapshot({
        sequence,
        sampledAtMs: sequence * 1_000,
        cpu: ok({ usagePercent: sequence % 2 ? 95 : 50, logicalCores: 1, perCorePercent: [0] }),
      }), defaultPreferences);
    }
    expect(state.alerts).toHaveLength(100);
    expect(state.alerts.at(-1)).toMatchObject({ sequence: 205, metric: 'cpu', value: 95, threshold: 90 });
    state = acceptSnapshot(state, makeSnapshot({
      sequence: 206,
      sampledAtMs: 206_000,
      cpu: ok({ usagePercent: 96, logicalCores: 1, perCorePercent: [96] }),
    }), defaultPreferences);
    expect(state.alerts.at(-1)?.sequence).toBe(205);
  });
});

describe('process and settings models', () => {
  it('sorts a filtered copy, puts null readings last, and distinguishes reused PIDs', () => {
    const first = makeProcess({ name: 'Editor', pid: 42, cpuPercent: null });
    const second = makeProcess({ name: 'editor worker', pid: 43, cpuPercent: 0 });
    const third = makeProcess({ name: 'other', pid: 44, cpuPercent: 44 });
    const input = [first, second, third];
    expect(filterProcesses(input, 'eDiToR', { column: 'cpuPercent', direction: 'desc' })).toEqual([second, first]);
    expect(filterProcesses(input, '44', { column: 'name', direction: 'asc' })).toEqual([third]);
    expect(input[0]).toBe(first);
    expect(processIdentity(first)).not.toBe(processIdentity({ ...first, startTime: first.startTime + 1 }));
  });

  it('rejects invalid refresh interval, history duration, and threshold values', () => {
    expect(validPreference('refreshSeconds', 1)).toBe(true);
    expect(validPreference('refreshSeconds', 10)).toBe(true);
    expect(validPreference('refreshSeconds', 1.5)).toBe(false);
    expect(validPreference('historyMinutes', 31)).toBe(false);
    expect(validPreference('cpuThreshold', 0)).toBe(false);
    expect(validPreference('memoryThreshold', NaN)).toBe(false);
  });
});
