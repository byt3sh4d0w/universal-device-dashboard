import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { RemoteDevices } from '../../src/components/RemoteDevices';
import { desktop } from '../../src/lib/desktop';

vi.mock('../../src/lib/desktop', () => ({ desktop: {
  remoteSharing: vi.fn(), startRemoteSharing: vi.fn(), stopRemoteSharing: vi.fn(), revokeRemoteViewer: vi.fn(),
} }));

afterEach(() => { cleanup(); vi.resetAllMocks(); });

it('starts sharing only on request and clears the code after stopping', async () => {
  vi.mocked(desktop.remoteSharing).mockResolvedValue({ suggestedAddress: '192.168.1.20', session: null, savedViewers: [] });
  vi.mocked(desktop.startRemoteSharing).mockResolvedValue({
    address: '192.168.1.20', code: 'UDD2-example', expiresAtMs: Date.now() + 600_000,
    codeExpiresAtMs: Date.now() + 60_000, trustedViewers: [], persistentTrust: true, discoveryAvailable: true, lastReadAtMs: null,
  });
  vi.mocked(desktop.stopRemoteSharing).mockResolvedValue();
  render(<RemoteDevices available />);
  const address = await screen.findByDisplayValue('192.168.1.20');
  expect(address).toBeDefined();
  expect(desktop.startRemoteSharing).not.toHaveBeenCalled();
  fireEvent.change(screen.getByLabelText('Sharing duration'), { target: { value: '120' } });
  fireEvent.click(screen.getByRole('button', { name: 'Start sharing' }));
  expect(await screen.findByDisplayValue('UDD2-example')).toBeDefined();
  expect(desktop.startRemoteSharing).toHaveBeenCalledExactlyOnceWith('192.168.1.20', 120);
  fireEvent.click(screen.getByRole('button', { name: 'Show QR code' }));
  expect(screen.getByRole('img', { name: 'Pairing QR code' }).getAttribute('src')).toMatch(/^data:image\/gif;base64,/);
  fireEvent.click(screen.getByRole('button', { name: 'Stop sharing' }));
  expect(await screen.findByRole('button', { name: 'Start sharing' })).toBeDefined();
  expect(screen.queryByDisplayValue('UDD2-example')).toBeNull();
  expect(screen.queryByRole('img', { name: 'Pairing QR code' })).toBeNull();
});

it('revokes a paired phone while retaining the sharing controls', async () => {
  const expiration = Date.now() + 600_000;
  vi.mocked(desktop.remoteSharing).mockResolvedValue({ suggestedAddress: null, savedViewers: [], session: {
    address: '192.168.1.20', code: null, expiresAtMs: expiration, codeExpiresAtMs: expiration - 60_000,
    trustedViewers: ['ab01ab01ab01ab01'], persistentTrust: true, discoveryAvailable: true, lastReadAtMs: Date.now(),
  } });
  vi.mocked(desktop.revokeRemoteViewer).mockResolvedValue();
  render(<RemoteDevices available />);
  fireEvent.click(await screen.findByRole('button', { name: 'Revoke phone access' }));
  expect(await screen.findByText('Phone access revoked.')).toBeDefined();
  expect(desktop.revokeRemoteViewer).toHaveBeenCalledExactlyOnceWith('ab01ab01ab01ab01');
  expect(screen.queryByLabelText('Pairing code')).toBeNull();
  expect(screen.getByRole('button', { name: 'Stop sharing' })).toBeDefined();
});
