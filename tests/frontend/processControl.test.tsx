import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../src/App';
import { ProcessTable } from '../../src/components/ProcessTable';
import { buildProcessTree, exportProcessesCsv, groupApplications } from '../../src/lib/processes';
import type { Process } from '../../src/types/telemetry';
import { makeProcess, ok } from './fixtures';

afterEach(() => cleanup());

describe('Process Control Center', () => {
  it('places search and action controls in the Processes page header without duplicating them in the panel', () => {
    const { container } = render(<App />);
    fireEvent.click(screen.getByRole('button', { name: 'Processes' }));

    const header = container.querySelector('.page-heading.process-page-heading');
    const panel = container.querySelector('.process-panel');
    expect(header).not.toBeNull();
    expect(panel).not.toBeNull();

    const searchInputs = screen.getAllByRole('searchbox', { name: 'Search processes' });
    expect(searchInputs).toHaveLength(1);
    expect(header!.contains(searchInputs[0])).toBe(true);
    expect(panel!.contains(searchInputs[0])).toBe(false);

    for (const label of ['Processes', 'Applications', 'Tree', 'FG only', 'CSV', 'Columns']) {
      const btn = within(header as HTMLElement).getByRole('button', { name: label });
      expect(btn).toBeDefined();
      expect(within(panel as HTMLElement).queryByRole('button', { name: label })).toBeNull();
    }

    const freshness = container.querySelector('.freshness');
    expect(freshness).not.toBeNull();
    expect(header!.contains(freshness)).toBe(true);
  });

  it('uses gear fallback for kernel workers and shows a separate protection shield badge', () => {
    const procs: Process[] = [
      { ...makeProcess({ pid: 2, name: 'kthreadd', startTime: 1, memoryBytes: null }), ppid: 0, isProtected: true },
    ];
    const { container } = render(
      <ProcessTable metric={ok(procs)} selected={null} select={vi.fn()} externalHeader />,
    );
    expect(container.querySelector('.process-toolbar')).toBeNull();
    expect(container.querySelector('.process-header-controls')).toBeNull();
    expect(container.querySelector('.process-icon svg.lucide-cog')).not.toBeNull();
    expect(container.querySelector('.process-protected-badge svg.lucide-shield')).not.toBeNull();
  });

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
