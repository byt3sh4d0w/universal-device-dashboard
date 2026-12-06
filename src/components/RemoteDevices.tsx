import { Plug } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import qrcode from 'qrcode-generator';
import { desktop, type PairingSession } from '../lib/desktop';
import { Panel } from './Panel';
import { StatusBadge } from './Status';

export function RemoteDevices({ available }: { available: boolean }) {
  const [address, setAddress] = useState('');
  const [duration, setDuration] = useState(60);
  const [session, setSession] = useState<PairingSession | null>(null);
  const [savedViewers, setSavedViewers] = useState<string[]>([]);
  const [busy, setBusy] = useState(available);
  const [notice, setNotice] = useState('');
  const [showQr, setShowQr] = useState(false);
  const code = session?.code;
  const qrImage = useMemo(() => {
    if (!code || !showQr) return null;
    const qr = qrcode(0, 'M');
    qr.addData(code);
    qr.make();
    return qr.createDataURL(6, 24);
  }, [code, showQr]);

  useEffect(() => {
    if (!available) return;
    let current = true;
    void desktop.remoteSharing().then((result) => {
      if (!current) return;
      setAddress(result.suggestedAddress ?? result.session?.address.split(':')[0] ?? '');
      setSession(result.session);
      setSavedViewers(result.savedViewers);
    }, () => {
      if (current) setNotice('Could not check remote sharing.');
    }).finally(() => {
      if (current) setBusy(false);
    });
    return () => { current = false; };
  }, [available]);

  const expiration = session?.expiresAtMs;
  useEffect(() => {
    if (!expiration || busy) return;
    let current = true;
    let checking = false;
    const interval = window.setInterval(() => {
      if (checking) return;
      checking = true;
      void desktop.remoteSharing().then(({ session: latest, savedViewers: saved }) => {
        if (!current) return;
        if (!latest) {
          setSavedViewers(saved);
          setNotice('Sharing has ended. Start sharing to reconnect.');
        } else if (latest.persistentTrust) {
          setSavedViewers(latest.trustedViewers);
        }
        setSession((previous) => previous?.expiresAtMs === expiration ? latest : previous);
      }, () => { /* Keep the current session and its expiry visible. */ }).finally(() => { checking = false; });
    }, 2_000);
    return () => { current = false; window.clearInterval(interval); };
  }, [expiration, busy]);

  async function changeSharing() {
    setBusy(true);
    setNotice('');
    setShowQr(false);
    try {
      if (session) {
        await desktop.stopRemoteSharing();
        setSavedViewers(session.persistentTrust ? session.trustedViewers : []);
        setSession(null);
      } else {
        setSession(await desktop.startRemoteSharing(address.trim(), duration));
      }
    } catch (error) {
      setNotice(typeof error === 'string' ? error : 'Could not change remote sharing.');
    } finally {
      setBusy(false);
    }
  }

  async function copyCode() {
    if (!session?.code) return;
    try {
      await navigator.clipboard.writeText(session.code);
      setNotice('Pairing code copied. Paste it into UDD Viewer on your phone.');
    } catch {
      setNotice('Select the pairing code and copy it manually.');
    }
  }

  async function revokeViewer(id: string) {
    setBusy(true);
    try {
      await desktop.revokeRemoteViewer(id);
      setSession((previous) => previous && {
        ...previous, trustedViewers: previous.trustedViewers.filter((viewer) => viewer !== id),
        lastReadAtMs: null,
      });
      setSavedViewers((previous) => previous.filter((viewer) => viewer !== id));
      setNotice('Phone access revoked.');
    } catch (error) {
      setNotice(typeof error === 'string' ? error : 'Could not revoke phone access.');
    } finally {
      setBusy(false);
    }
  }

  async function newInvitation() {
    setBusy(true);
    setShowQr(false);
    try {
      setSession(await desktop.createRemoteInvitation());
      setNotice('');
    } catch (error) {
      setNotice(typeof error === 'string' ? error : 'Could not create a pairing code.');
    } finally {
      setBusy(false);
    }
  }

  const trustedViewers = session?.trustedViewers ?? savedViewers;
  return <Panel title="Remote devices" action={<Plug size={18} className="panel-icon" aria-hidden="true" />}>
    {!available ? <p className="note">Open the desktop app to share with UDD Viewer.</p> : (
      <form className="remote-sharing" onSubmit={(event) => { event.preventDefault(); void changeSharing(); }}>
        <StatusBadge tone={session ? 'positive' : 'neutral'}>{session ? 'Sharing' : 'Off'}</StatusBadge>
        {session ? <>
          <p className="note">Monitoring ends at {new Date(session.expiresAtMs).toLocaleTimeString()}.</p>
          <p className="note">{session.lastReadAtMs ? `Phone last read at ${new Date(session.lastReadAtMs).toLocaleTimeString()}`
            : session.trustedViewers.length > 0 ? 'Waiting for a trusted phone to connect.' : 'Waiting for a phone to pair.'}</p>
          {!session.persistentTrust && <p className="note">The OS credential store is unavailable. Phone trust ends when sharing stops.</p>}
          {!session.discoveryAvailable && <p className="note">Use the pairing code or QR if the phone doesn’t find this PC.</p>}
          {session.code && session.codeExpiresAtMs !== null && <>
          <p className="note">Paste this single-use code into UDD Viewer before {new Date(session.codeExpiresAtMs).toLocaleTimeString()}.</p>
          <label className="search-control"><input aria-label="Pairing code" readOnly value={session.code}
            onFocus={(event) => event.currentTarget.select()} autoComplete="off" spellCheck={false} /></label>
          {qrImage && <img className="remote-pairing-qr" src={qrImage} alt="Pairing QR code" />}
          </>}
          <div className="remote-sharing-actions">
            {session.code && <button type="button" className="primary-button" disabled={busy} onClick={() => void copyCode()}>Copy code</button>}
            {session.code && <button type="button" className="text-button" disabled={busy} aria-expanded={showQr}
              onClick={() => setShowQr(!showQr)}>{showQr ? 'Hide QR code' : 'Show QR code'}</button>}
            <button type="button" className="text-button" disabled={busy} onClick={() => void newInvitation()}>
              {session.code ? 'Replace pairing code' : 'Create pairing code'}
            </button>
            <button type="submit" className="text-button" disabled={busy}>Stop sharing</button>
          </div>
        </> : <>
          <p className="note">Share this PC’s live readings with Android on the same Wi-Fi.</p>
          <label className="remote-sharing-address">PC IPv4 address
            <span className="search-control"><input value={address} disabled={busy} placeholder="192.168.1.25"
              autoComplete="off" spellCheck={false} onChange={(event) => setAddress(event.currentTarget.value)} /></span>
          </label>
          <label className="remote-sharing-address">Sharing duration
            <select value={duration} disabled={busy} onChange={(event) => setDuration(Number(event.currentTarget.value))}>
              <option value={30}>30 minutes</option><option value={60}>1 hour</option>
              <option value={120}>2 hours</option><option value={480}>8 hours</option>
            </select>
          </label>
          <button type="submit" className="primary-button" disabled={busy || !address.trim()}>Start sharing</button>
        </>}
        {trustedViewers.length > 0 && <div className="remote-trusted-devices">
          <h3>Trusted phones</h3>
          {trustedViewers.map((viewer) => <div className="remote-trusted-device" key={viewer}>
            <span>Phone {viewer.slice(0, 8).toUpperCase()}</span>
            <button type="button" className="text-button" disabled={busy} onClick={() => void revokeViewer(viewer)}>
              Revoke phone access
            </button>
          </div>)}
        </div>}
        {notice && <p className="note" role="status">{notice}</p>}
      </form>
    )}
  </Panel>;
}
