import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { BlackBoxPage } from '../../src/components/BlackBoxPage';
import { blackBox } from '../../src/lib/blackBox';

vi.mock('../../src/components/HistoryChart', () => ({
  default: ({ label }: { label: string }) => <div role="img" aria-label={label} />,
}));
vi.mock('../../src/lib/blackBox', async (importOriginal) => ({
  ...await importOriginal<typeof import('../../src/lib/blackBox')>(),
  blackBox: {
    status: vi.fn(), sessions: vi.fn(), configure: vi.fn(), read: vi.fn(), diagnose: vi.fn(), bookmark: vi.fn(),
  },
}));

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

it('starts opt-in recording with the configured retention', async () => {
  const status = { preferences: { enabled: false, retentionDays: 7 }, activeSession: null, storageBytes: 8192, writeFailed: false };
  vi.mocked(blackBox.status).mockResolvedValueOnce(status).mockResolvedValue({
    ...status, preferences: { enabled: true, retentionDays: 3 },
  });
  vi.mocked(blackBox.sessions).mockResolvedValue([]);
  vi.mocked(blackBox.configure).mockResolvedValue({ ...status, preferences: { enabled: true, retentionDays: 3 } });
  render(<BlackBoxPage available theme="dark" />);
  const start = await screen.findByRole('button', { name: 'Start recording' });
  expect(blackBox.configure).not.toHaveBeenCalled();
  fireEvent.change(screen.getByRole('spinbutton', { name: /retention/i }), { target: { value: '3' } });
  fireEvent.click(start);
  await waitFor(() => expect(blackBox.configure).toHaveBeenCalledWith({ enabled: true, retentionDays: 3 }));
  expect(await screen.findByRole('button', { name: 'Stop recording' })).toBeDefined();
});

it('charts an observed zero and reports gaps separately', async () => {
  const now = Date.now();
  vi.mocked(blackBox.status).mockResolvedValue({
    preferences: { enabled: true, retentionDays: 7 }, activeSession: 4, storageBytes: 8192, writeFailed: false,
  });
  vi.mocked(blackBox.sessions).mockResolvedValue([{ id: 4, startedAtMs: now - 30_000 }]);
  vi.mocked(blackBox.read).mockResolvedValue({ truncated: false, bookmarks: [], observations: [
    { timestampMs: now - 20_000, metric: 'cpu_percent', status: 'ok', value: 0 },
    { timestampMs: now - 10_000, metric: 'cpu_percent', status: 'gap' },
  ] });
  render(<BlackBoxPage available theme="dark" />);
  expect(await screen.findByRole('img', { name: 'CPU utilization' })).toBeDefined();
  expect(screen.getByText('1 gaps or stale readings in this range.')).toBeDefined();
});
