import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ProcessTable } from '../../src/components/ProcessTable';
import { buildProcessTree, exportProcessesCsv, groupApplications } from '../../src/lib/processes';
import type { Process } from '../../src/types/telemetry';
import { makeProcess, ok } from './fixtures';

afterEach(() => cleanup());

describe('Process Control Center', () => {
  it('groups applications, builds process tree, and exports CSV', () => {
    const procs: Process[] = [
      { ...makeProcess({ pid: 100, name: 'firefox', cpuPercent: 12, memoryBytes: 512_000_000 }), ppid: 1, iconKey: 'firefox', isForeground: true },
      { ...makeProcess({ pid: 101, name: 'firefox', cpuPercent: 8, memoryBytes: 256_000_000 }), ppid: 100, iconKey: 'firefox', isForeground: false },
      { ...makeProcess({ pid: 200, name: 'bash', cpuPercent: 0.5, memoryBytes: 12_000_000 }), ppid: 1, iconKey: 'bash', isForeground: false },
    ];
    const groups = groupApplications(procs, '', { column: 'cpuPercent', direction: 'desc' });
    expect(groups).toHaveLength(2);
    expect(groups[0].name).toBe('firefox');
    expect(groups[0].processCount).toBe(2);
    expect(groups[0].cpuPercent).toBe(20);
    expect(groups[0].isForeground).toBe(true);

    const tree = buildProcessTree(procs, new Set(), { column: 'cpuPercent', direction: 'desc' });
    expect(tree.map((r) => [r.process.pid, r.depth])).toEqual([[100, 0], [101, 1], [200, 0]]);

    const collapsed = buildProcessTree(procs, new Set([100]), { column: 'cpuPercent', direction: 'desc' });
    expect(collapsed.map((r) => r.process.pid)).toEqual([100, 200]);

    const csv = exportProcessesCsv(procs);
    expect(csv.split('\n')).toHaveLength(4);
    expect(csv).toContain('firefox');
  });

  it('requires cancel-default confirmation before terminating a process', async () => {
    const executeAction = vi.fn().mockResolvedValue({
      targeted: 1, succeeded: [100], remaining: [], failed: [], message: 'Ended PID 100',
    });
    const procs: Process[] = [
      { ...makeProcess({ pid: 100, name: 'test-app', startTime: 1000 }), isProtected: false },
    ];
    render(
      <ProcessTable
        metric={ok(procs)}
        selected={null}
        select={vi.fn()}
        executeAction={executeAction}
      />,
    );
    fireEvent.click(screen.getByRole('button', { name: 'Actions for test-app, PID 100' }));
    fireEvent.click(screen.getByRole('button', { name: 'End process…' }));
    const dialog = screen.getByRole('alertdialog');
    expect(dialog).toBeDefined();
    expect(document.activeElement?.textContent).toBe('Cancel');
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(executeAction).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: 'Actions for test-app, PID 100' }));
    fireEvent.click(screen.getByRole('button', { name: 'End process…' }));
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }));
    expect(executeAction).toHaveBeenCalledWith(100, 1000, 'graceful_close', undefined);
  });
});
