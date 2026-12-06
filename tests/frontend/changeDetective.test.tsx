import { invoke } from '@tauri-apps/api/core';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { ChangeDetectivePage } from '../../src/components/ChangeDetectivePage';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

it('selects the closest captures around an incident and filters the differences', async () => {
  const call = vi.mocked(invoke);
  call.mockResolvedValueOnce([
    { id: 4, capturedAtMs: 400_000 }, { id: 3, capturedAtMs: 300_000 },
    { id: 2, capturedAtMs: 200_000 }, { id: 1, capturedAtMs: 100_000 },
  ]).mockResolvedValueOnce({
    incompleteCategories: ['hardware'],
    truncated: false,
    changes: [
      { category: 'applications', kind: 'added', before: null, after: { name: 'Example editor', detail: '1.0' } },
      { category: 'services', kind: 'removed', before: { name: 'Example service', detail: 'Running' }, after: null },
    ],
  });
  render(<ChangeDetectivePage available incident={250_000} />);
  expect((screen.getByRole('button', { name: 'Capture current system' }) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(await screen.findByRole('button', { name: 'Compare captures' }));
  await waitFor(() => expect(call).toHaveBeenCalledWith('compare_system_changes', { previous: 2, latest: 3 }));
  expect(await screen.findByText('Example editor')).toBeDefined();
  expect(screen.getByText(/Insufficient observations for Hardware/)).toBeDefined();
  fireEvent.change(screen.getByRole('textbox', { name: 'Search differences' }), { target: { value: 'Running' } });
  expect(screen.queryByText('Example editor')).toBeNull();
  expect(screen.getByText('Example service')).toBeDefined();
});
