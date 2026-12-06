import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { InventoryPage } from '../../src/components/InventoryPage';
import { ProcessTable } from '../../src/components/ProcessTable';
import { desktop } from '../../src/lib/desktop';
import { readInventoryResponse } from '../../src/lib/telemetryWire';
import { makeProcess, ok } from './fixtures';

vi.mock('../../src/lib/desktop', () => ({ desktop: { inventory: vi.fn() } }));
afterEach(() => { cleanup(); vi.resetAllMocks(); });

it('loads, filters and refreshes the selected local inventory', async () => {
  vi.mocked(desktop.inventory).mockResolvedValueOnce(ok([
    { id: 'Spooler', name: 'Print Spooler', detail: null, state: 'Running' },
    { id: 'Time', name: 'Windows Time', detail: null, state: 'Stopped' },
  ])).mockResolvedValueOnce({ status: 'permission_denied', value: null, reason: 'OS permissions denied' });
  render(<InventoryPage kind="services" available />);
  expect(await screen.findByText('Print Spooler')).toBeDefined();
  fireEvent.change(screen.getByRole('searchbox', { name: 'Search services' }), { target: { value: 'Stopped' } });
  expect(screen.queryByText('Print Spooler')).toBeNull();
  expect(screen.getByText('Windows Time')).toBeDefined();
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }));
  expect(await screen.findByText('Permission denied')).toBeDefined();
  expect(desktop.inventory).toHaveBeenNthCalledWith(2, 'services');
});

it('keeps browser inventory inert and rejects malformed replies', () => {
  render(<InventoryPage kind="applications" available={false} />);
  expect(desktop.inventory).not.toHaveBeenCalled();
  expect(() => readInventoryResponse(ok([{ id: 'f', name: 'Foo', detail: 1, state: null }]))).toThrow();
});

it('sends the selected process identity to native confirmation and shows cancellation', async () => {
  const endProcess = vi.fn().mockResolvedValue(false);
  const metric = ok([makeProcess()]);
  const view = render(<ProcessTable metric={metric} selected={null} select={() => {}} />);
  const showActions = () => fireEvent.click(screen.getByRole('button', { name: 'Actions for terminal, PID 42' }));
  showActions();
  expect(screen.queryByRole('button', { name: 'End process…' })).toBeNull();
  fireEvent.keyDown(document, { key: 'Escape' });
  view.rerender(<ProcessTable metric={metric} selected={null} select={() => {}} endProcess={endProcess} />);
  showActions();
  fireEvent.click(screen.getByRole('button', { name: 'End process…' }));
  expect(await screen.findByText('Process action cancelled.')).toBeDefined();
  expect(endProcess).toHaveBeenCalledExactlyOnceWith(42, 100);
});
