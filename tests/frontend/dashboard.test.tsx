import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../src/App';
import { ProcessTable } from '../../src/components/ProcessTable';
import { Settings } from '../../src/components/Settings';
import { Facts, PerformancePage } from '../../src/components/TelemetryPages';
import { desktop } from '../../src/lib/desktop';
import { defaultPreferences } from '../../src/lib/settings';
import { useTelemetry } from '../../src/useTelemetry';
import { makeProcess, makeSnapshot, ok } from './fixtures';

vi.mock('../../src/components/HistoryChart', () => ({
  default: ({ label }: { label: string }) => <div role="img" aria-label={label} />,
}));
vi.mock('../../src/lib/desktop', () => ({
  desktop: {
    available: vi.fn(),
    snapshot: vi.fn(),
    devices: vi.fn(),
    remoteSharing: vi.fn().mockResolvedValue({ suggestedAddress: null, session: null }),
    refresh: vi.fn(),
  },
}));

beforeEach(() => {
  vi.resetAllMocks();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('dashboard states', () => {
  it('opens the expanded System details from a sidebar tab and links to Hardware', async () => {
    vi.mocked(desktop.available).mockReturnValue(true);
    const sample = makeSnapshot();
    vi.mocked(desktop.snapshot).mockResolvedValue(sample);
    vi.mocked(desktop.devices).mockResolvedValue([sample.device]);
    render(<App />);

    const sidebar = screen.getByRole('complementary', { name: 'Dashboard sidebar' });
    const system = within(sidebar).getByRole('button', { name: 'System' });
    fireEvent.click(system);
    expect(system.getAttribute('aria-current')).toBe('page');
    const main = within(screen.getByRole('main'));
    expect(main.getByRole('heading', { name: 'System', level: 1 })).toBeDefined();
    expect(await main.findByText('Test host')).toBeDefined();
    expect(main.getByText('Test CPU')).toBeDefined();
    expect(main.getByText('Physical RAM')).toBeDefined();
    expect(main.getByText('Graphics adapters')).toBeDefined();
    fireEvent.click(main.getByRole('button', { name: 'Hardware details' }));
    expect(screen.getByRole('heading', { name: 'Hardware', level: 1 })).toBeDefined();
  });

  it('starts on Performance with all five metrics and keeps process rows in their own tab', async () => {
    vi.mocked(desktop.available).mockReturnValue(true);
    const sample = makeSnapshot({
      gpu: ok([{ id: 'adapter', name: 'Test graphics adapter', usagePercent: 0,
        dedicatedTotalBytes: 4 * 1024 ** 3, dedicatedUsedBytes: null,
        sharedTotalBytes: null, sharedUsedBytes: null, engines: [{ name: '3D', usagePercent: 0 }] }]),
      storageActivity: [{ id: 'disk0', name: 'Disk 0', capacityBytes: 100_000, activePercent: 7, responseMs: 1.5,
        readBytesPerSecond: 0, writeBytesPerSecond: 1_024, systemDisk: true, pageFile: null, mediaType: 'SSD' }],
      networkDetails: [{ name: 'eth0', description: 'Test adapter', connectionType: 'Ethernet', ssid: null,
        ipv4: ['192.0.2.42'], ipv6: ['2001:db8::1', '2001:db8::2'], signalPercent: null, linkReceiveBitsPerSecond: null, linkTransmitBitsPerSecond: null }],
    });
    vi.mocked(desktop.snapshot).mockResolvedValue(sample);
    vi.mocked(desktop.devices).mockResolvedValue([sample.device]);
    render(<App />);
    expect(screen.getByRole('heading', { name: 'Performance', level: 1 })).toBeDefined();
    expect(screen.queryByRole('button', { name: 'Overview' })).toBeNull();
    expect(screen.queryByRole('region', { name: 'Process list' })).toBeNull();
    for (const metric of ['CPU', 'Memory', 'GPU', 'Storage', 'Network']) {
      expect(screen.getByRole('region', { name: metric })).toBeDefined();
    }
    const cpu = screen.getByRole('region', { name: 'CPU' });
    expect(await within(cpu).findByText('Test CPU')).toBeDefined();
    expect(within(cpu).getByText('12%')).toBeDefined();
    const gpu = screen.getByRole('region', { name: 'GPU' });
    expect(within(gpu).getByText('Test graphics adapter')).toBeDefined();
    expect(within(gpu).getByText('0%')).toBeDefined();
    expect(within(gpu).getByText('4 GiB dedicated')).toBeDefined();
    expect(within(screen.getByRole('region', { name: 'Memory' })).getByText(/available/)).toBeDefined();
    fireEvent.click(within(gpu).getByRole('button', { name: 'Open gpu details' }));
    expect(screen.getByRole('heading', { name: 'GPU details', level: 1 })).toBeDefined();
    expect(within(screen.getByRole('region', { name: '3D' })).getByText('0%')).toBeDefined();
    const adapter = screen.getByRole('region', { name: 'Test graphics adapter' });
    expect(within(adapter).getByText('Temperature').nextElementSibling?.textContent).toBe('Unavailable');
    expect(within(adapter).getByText('Dedicated memory used / capacity').nextElementSibling?.textContent).toBe('— / 4 GiB');
    fireEvent.click(screen.getByRole('button', { name: 'Back to Performance' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open cpu details' }));
    expect(screen.getByRole('region', { name: 'Processor specifications' })).toBeDefined();
    fireEvent.click(screen.getByRole('button', { name: 'Back to Performance' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open memory details' }));
    expect(screen.getByRole('progressbar', { name: 'Percentage of physical RAM in use' }).getAttribute('value')).toBe('25');
    fireEvent.click(screen.getByRole('button', { name: 'Back to Performance' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open storage details' }));
    expect(screen.getByRole('heading', { name: 'Storage', level: 1 })).toBeDefined();
    expect(screen.getByRole('region', { name: 'Active time' }).nextElementSibling).toBe(screen.getByRole('region', { name: 'Storage' }));
    expect(screen.getByRole('region', { name: 'Disk transfer rate' })).toBeDefined();
    expect(screen.getByText('1.5 ms')).toBeDefined();
    fireEvent.click(screen.getByRole('button', { name: 'Performance' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open network details' }));
    expect(screen.getByRole('heading', { name: 'Network', level: 1 })).toBeDefined();
    const networkSummary = screen.getByRole('region', { name: 'eth0 throughput' }).nextElementSibling;
    expect(networkSummary?.contains(screen.getByRole('region', { name: 'Network' }))).toBe(true);
    expect(screen.getByText('192.0.2.42')).toBeDefined();
    const ipv6 = screen.getByText('IPv6 addresses').nextElementSibling;
    expect(ipv6).not.toBeNull();
    expect(within(ipv6 as HTMLElement).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['2001:db8::1', '2001:db8::2']);
    fireEvent.click(screen.getByRole('button', { name: 'Performance' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open network details' }));
    expect(screen.getByRole('heading', { name: 'Network', level: 1 })).toBeDefined();
    fireEvent.click(screen.getByRole('button', { name: 'Processes' }));
    expect(screen.getByRole('region', { name: 'Process list' })).toBeDefined();
  });

  it('shows the desktop requirement and keeps the capability pages navigable in a browser', async () => {
    vi.mocked(desktop.available).mockReturnValue(false);
    render(<App />);
    expect(screen.getByText('Desktop app required')).toBeDefined();
    expect(desktop.snapshot).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Services' }));
    expect(screen.getByRole('heading', { name: 'System services' })).toBeDefined();
    expect(screen.getByText('Open the desktop app to read this device’s inventory.')).toBeDefined();
    fireEvent.click(screen.getByRole('button', { name: 'Applications' }));
    expect(screen.getByRole('heading', { name: 'Installed applications' })).toBeDefined();
    fireEvent.click(screen.getByRole('button', { name: 'Devices' }));
    expect(screen.getByRole('heading', { name: 'Local device registry' })).toBeDefined();
    fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    expect(screen.getByRole<HTMLInputElement>('spinbutton', { name: /Sampling interval/ }).disabled).toBe(true);
    await act(async () => {});
  });

  it('shows the platform-appropriate memory accounting and preserves numeric zero fields', async () => {
    const snapshot = makeSnapshot();
    const data = { snapshot, history: [], end: snapshot.sampledAtMs, preferences: defaultPreferences };
    const openResource = vi.fn();
    const { rerender } = render(<PerformancePage data={data} openResource={openResource} />);
    expect(screen.getByText('Swap used')).toBeDefined();
    const windows = { ...snapshot, device: { ...snapshot.device, platform: 'windows' } };
    rerender(<PerformancePage data={{ ...data, snapshot: windows }} openResource={openResource} />);
    expect(screen.getByText('Commit beyond physical')).toBeDefined();
    expect(screen.getByText('Page-file commit allowance')).toBeDefined();
    expect(screen.queryByText('Swap used')).toBeNull();
    await screen.findByRole('img', { name: /^CPU over/ });
    rerender(<Facts values={[[ 'Test count', 0 ]]} />);
    expect(screen.getByText('0')).toBeDefined();
  });

  it('keeps the last snapshot when IPC fails and recovers a local device after an empty registry', async () => {
    vi.useFakeTimers();
    vi.setSystemTime(60_000);
    vi.mocked(desktop.available).mockReturnValue(true);
    vi.mocked(desktop.devices).mockResolvedValue([]);
    const sample = makeSnapshot();
    vi.mocked(desktop.snapshot).mockResolvedValueOnce(null).mockResolvedValueOnce(sample).mockRejectedValue('failed');
    const { result } = renderHook(() => useTelemetry(defaultPreferences));
    await act(async () => {});
    expect(result.current.devices).toEqual([]);
    expect(result.current.data.snapshot).toBeNull();
    await act(async () => { await vi.advanceTimersByTimeAsync(250); });
    expect(result.current.devices).toEqual([sample.device]);
    expect(result.current.data.snapshot).toBe(sample);
    await act(async () => { await vi.advanceTimersByTimeAsync(1_000); });
    expect(result.current.connectionError).toBe(true);
    expect(result.current.data.snapshot?.sampledAtMs).toBe(60_000);
    await act(async () => { await vi.advanceTimersByTimeAsync(3_750); });
    expect(result.current.stale).toBe(true);
  });

  it('checks again promptly when the poll lands before the collector publishes', async () => {
    vi.useFakeTimers();
    vi.setSystemTime(60_000);
    vi.mocked(desktop.available).mockReturnValue(true);
    vi.mocked(desktop.devices).mockResolvedValue([]);
    const first = makeSnapshot({ sampledAtMs: 59_950 });
    const second = makeSnapshot({ sequence: 2, sampledAtMs: 61_950 });
    vi.mocked(desktop.snapshot).mockResolvedValueOnce(first).mockResolvedValueOnce(first).mockResolvedValue(second);
    const { result } = renderHook(() => useTelemetry({ ...defaultPreferences, refreshSeconds: 2 }));
    await act(async () => { await vi.advanceTimersByTimeAsync(2_000); });
    expect(result.current.data.snapshot).toBe(first);
    await act(async () => { await vi.advanceTimersByTimeAsync(250); });
    expect(result.current.data.snapshot).toBe(second);
    expect(result.current.data.history).toHaveLength(2);
  });

  it('marks a collector without a first sample as delayed and avoids overlapping IPC polls', async () => {
    vi.useFakeTimers();
    vi.mocked(desktop.available).mockReturnValue(true);
    vi.mocked(desktop.devices).mockResolvedValue([]);
    let resolve: (value: null) => void = () => {};
    vi.mocked(desktop.snapshot).mockImplementationOnce(() => new Promise((finish) => { resolve = finish; }));
    const { result } = renderHook(() => useTelemetry(defaultPreferences));
    act(() => { result.current.retry(); });
    await act(async () => { await vi.advanceTimersByTimeAsync(12_000); });
    expect(desktop.snapshot).toHaveBeenCalledTimes(1);
    expect(result.current.startupDelayed).toBe(true);
    await act(async () => { resolve(null); });
  });

  it('applies a faster polling interval without waiting for the old timer', async () => {
    vi.useFakeTimers();
    vi.mocked(desktop.available).mockReturnValue(true);
    vi.mocked(desktop.devices).mockResolvedValue([]);
    vi.mocked(desktop.snapshot).mockResolvedValue(null);
    const slow = { ...defaultPreferences, refreshSeconds: 10 };
    const { rerender } = renderHook(useTelemetry, { initialProps: slow });
    await act(async () => {});
    rerender({ ...slow, refreshSeconds: 1 });
    await act(async () => { await vi.advanceTimersByTimeAsync(1_000); });
    expect(vi.mocked(desktop.snapshot).mock.calls.length).toBeGreaterThanOrEqual(2);
  });

  it('refreshes a stale snapshot when the window regains focus', async () => {
    vi.useFakeTimers();
    vi.setSystemTime(60_000);
    vi.mocked(desktop.available).mockReturnValue(true);
    vi.mocked(desktop.devices).mockResolvedValue([]);
    const oldSample = makeSnapshot({ sampledAtMs: 1 });
    const newSample = makeSnapshot({ sequence: 2 });
    vi.mocked(desktop.snapshot).mockResolvedValueOnce(oldSample).mockResolvedValueOnce(newSample);
    const { result } = renderHook(() => useTelemetry(defaultPreferences));
    await act(async () => {});
    expect(result.current.stale).toBe(true);
    await act(async () => { window.dispatchEvent(new Event('focus')); });
    expect(result.current.data.snapshot).toBe(newSample);
    expect(result.current.stale).toBe(false);
  });
});

describe('process inspection', () => {
  it('opens the header picker and applies column and memory display choices', () => {
    render(<ProcessTable metric={ok([makeProcess({ memoryBytes: 512 })])} selected={null}
      select={() => {}} cpuUsage={28} memoryUsed={1024} memoryCapacity={2048} />);
    const table = screen.getByRole('table');
    expect(within(table).getByText('28%')).toBeDefined();
    expect(within(table).getByText('50%')).toBeDefined();
    fireEvent.contextMenu(within(table).getByRole('columnheader', { name: /CPU/ }));
    const dialog = screen.getByRole('dialog', { name: 'Process columns' });
    const cpu = within(dialog).getByRole<HTMLInputElement>('checkbox', { name: 'CPU' });
    expect(document.activeElement).toBe(cpu);
    expect(within(dialog).getByRole<HTMLInputElement>('checkbox', { name: 'GPU' }).disabled).toBe(true);
    fireEvent.click(cpu);
    expect(within(table).queryByRole('columnheader', { name: /CPU/ })).toBeNull();
    expect(within(table).getByRole('columnheader', { name: 'Name' }).getAttribute('aria-sort')).toBe('ascending');
    fireEvent.click(within(dialog).getByRole('checkbox', { name: 'Memory as % of RAM' }));
    expect(within(table).getByRole('cell', { name: '25%' })).toBeDefined();
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Columns' }));
  });

  it('opens process actions and ignores a replacement process with the same PID', () => {
    const process = makeProcess({ pid: 33, name: 'Worker' });
    const select = vi.fn();
    const { rerender } = render(<ProcessTable metric={ok([process])} selected={null} select={select} />);
    fireEvent.contextMenu(screen.getByRole('button', { name: 'Inspect Worker, PID 33' }));
    fireEvent.click(screen.getByRole('button', { name: 'View process details' }));
    expect(select).toHaveBeenCalledWith(`33:${process.startTime}`);

    fireEvent.click(screen.getByRole('button', { name: 'Actions for Worker, PID 33' }));
    rerender(<ProcessTable metric={ok([{ ...process, startTime: process.startTime + 1 }])} selected={null} select={select} />);
    expect(screen.getByText('Process is no longer available.')).toBeDefined();
    expect(screen.queryByRole('button', { name: 'Copy PID' })).toBeNull();
  });

  it('copies the chosen PID and reports clipboard failures', async () => {
    const writeText = vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error('denied'));
    const clipboard = Object.getOwnPropertyDescriptor(navigator, 'clipboard');
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } });
    try {
      render(<ProcessTable metric={ok([makeProcess({ pid: 33, name: 'Worker' })])} selected={null} select={() => {}} />);
      const actions = screen.getByRole('button', { name: 'Actions for Worker, PID 33' });
      fireEvent.click(actions);
      fireEvent.click(screen.getByRole('button', { name: 'Copy PID' }));
      expect(await screen.findByText('PID copied.')).toBeDefined();
      expect(writeText).toHaveBeenCalledWith('33');
      fireEvent.click(actions);
      fireEvent.click(screen.getByRole('button', { name: 'Copy process name' }));
      expect(await screen.findByText('Could not copy process name.')).toBeDefined();
    } finally {
      if (clipboard) Object.defineProperty(navigator, 'clipboard', clipboard);
      else Reflect.deleteProperty(navigator, 'clipboard');
    }
  });

  it('keeps every process in one scrollable list and preserves selection and filtering', async () => {
    const processes = Array.from({ length: 16 }, (_, index) => makeProcess({
      pid: index + 1, name: `Worker ${index + 1}`, cpuPercent: index,
    }));
    const select = vi.fn();
    const { rerender } = render(<ProcessTable metric={ok(processes)} selected={null} select={select} />);
    const list = screen.getByRole('region', { name: 'Process list' });
    expect(list.tabIndex).toBe(0);
    expect(within(list).getAllByRole('row')).toHaveLength(17);
    expect(within(list).getByRole('button', { name: 'Inspect Worker 1, PID 1' })).toBeDefined();
    expect(screen.queryByRole('button', { name: 'Next process page' })).toBeNull();
    list.scrollTop = 120;
    rerender(<ProcessTable metric={ok(processes.map((process) => ({ ...process, cpuPercent: 0 })))} selected={null} select={select} />);
    expect(list.scrollTop).toBe(120);
    fireEvent.change(screen.getByRole('searchbox', { name: 'Search processes' }), { target: { value: 'worker 13' } });
    const process = await screen.findByRole('button', { name: 'Inspect Worker 13, PID 13' });
    fireEvent.click(process);
    expect(select).toHaveBeenCalledWith('13:100');
    expect(screen.getByText('1 of 16 processes')).toBeDefined();
    expect(list.scrollTop).toBe(0);
  });

  it('escapes process names received from the operating system and displays permission failures', () => {
    const name = '<img id="injected" src="x" onerror="alert(1)">';
    const { container, rerender } = render(<ProcessTable metric={ok([makeProcess({ name })])} selected={null} select={() => {}} />);
    expect(screen.getByText(name).textContent).toBe(name);
    expect(container.querySelector('#injected')).toBeNull();
    rerender(<ProcessTable metric={{ status: 'permission_denied', value: null, reason: 'Source is restricted' }} selected={null} select={() => {}} />);
    const state = within(screen.getByRole('table'));
    expect(state.getByText('Permission denied')).toBeDefined();
    expect(state.getByText('Source is restricted')).toBeDefined();
  });
});

describe('session settings', () => {
  it('validates before saving and reports failed desktop updates', async () => {
    const save = vi.fn().mockRejectedValueOnce('desktop error');
    render(<Settings preferences={defaultPreferences} save={save} desktopAvailable />);
    const interval = screen.getByRole('spinbutton', { name: /Sampling interval/ });
    const button = screen.getByRole('button', { name: 'Save settings' });
    fireEvent.change(interval, { target: { value: '11' } });
    fireEvent.click(button);
    expect(screen.getByRole('status').textContent).toContain('whole number from 1 to 10');
    expect(save).not.toHaveBeenCalled();
    fireEvent.change(interval, { target: { value: '3' } });
    fireEvent.click(button);
    expect(save).toHaveBeenCalledWith({ ...defaultPreferences, refreshSeconds: 3 });
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('could not be saved'));
  });
});
