import { Cog, Shield, X } from 'lucide-react';
import { memo, useEffect, useMemo, useState } from 'react';
import { desktop, type InventoryKind, type ServiceAction } from '../lib/desktop';
import type { InventoryEntry, Metric } from '../types/telemetry';
import { Panel } from './Panel';
import { MetricState, StatusBadge } from './Status';

const PROTECTED_SERVICE_PREFIXES = [
  'systemd-journald', 'systemd-udevd', 'systemd-logind', 'dbus',
  'networkmanager', 'display-manager', 'gdm', 'sddm', 'lightdm', 'polkit',
];

function isProtectedService(id: string) {
  const lower = id.toLowerCase();
  return PROTECTED_SERVICE_PREFIXES.some((prefix) => lower.startsWith(prefix));
}

export const InventoryPage = memo(function InventoryPage({ kind, available }: {
  kind: InventoryKind;
  available: boolean;
}) {
  const [inventory, setInventory] = useState<Metric<InventoryEntry[]> | null>(null);
  const [loading, setLoading] = useState(true);
  const [request, setRequest] = useState(0);
  const [search, setSearch] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [actionBusy, setActionBusy] = useState(false);
  const [actionNote, setActionNote] = useState<string | null>(null);
  const [confirmAction, setConfirmAction] = useState<ServiceAction | null>(null);
  const isService = kind === 'services';
  const title = isService ? 'System services' : 'Installed applications';

  useEffect(() => {
    if (!available) return;
    let current = true;
    void desktop.inventory(kind).then((result) => {
      if (current) setInventory(result);
    }, () => {
      if (current) setInventory({ status: 'error', value: null, reason: 'The inventory request failed. Refresh to try again.' });
    }).finally(() => {
      if (current) setLoading(false);
    });
    return () => { current = false; };
  }, [available, kind, request]);

  const rows = useMemo(() => {
    const query = search.trim().toLocaleLowerCase();
    return (inventory?.value ?? []).filter((row) => [row.id, row.name, row.detail, row.state]
      .some((field) => field?.toLocaleLowerCase().includes(query)));
  }, [inventory, search]);

  const selected = isService && selectedId ? rows.find((r) => r.id === selectedId) : undefined;
  const protectedSvc = selected ? isProtectedService(selected.id) : false;

  async function runServiceAction(action: ServiceAction) {
    if (!selected || actionBusy || typeof desktop.controlService !== 'function') return;
    setActionBusy(true);
    setActionNote(null);
    try {
      const msg = await desktop.controlService(selected.id, action);
      setActionNote(msg);
      setRequest((v) => v + 1);
    } catch (err) {
      setActionNote(typeof err === 'string' ? err : 'Service action failed.');
    } finally {
      setActionBusy(false);
    }
  }

  const refresh = <button type="button" className="primary-button" disabled={!available || loading}
    onClick={() => { setLoading(true); setRequest((value) => value + 1); }}>Refresh</button>;
  const tablePanel = <Panel title={title} action={refresh}>
    {!available ? <p className="note">Open the desktop app to read this device’s inventory.</p>
      : loading ? <p className="note" role="status">Reading {kind}…</p>
        : inventory?.status !== 'ok' || !inventory.value?.length
          ? <MetricState metric={inventory ?? undefined} empty={`No ${kind} reported`} />
          : <>
            <div className="process-toolbar">
              <label className="search-control">
                <input type="search" aria-label={`Search ${kind}`} placeholder={`Search ${kind}`}
                  value={search} onChange={(event) => setSearch(event.currentTarget.value)} />
              </label>
              <span className="count-tag">{rows.length.toLocaleString()} of {inventory.value.length.toLocaleString()}</span>
            </div>
            <div className="table-scroll" role="region" aria-label={title} tabIndex={0}>
              <table className="data-table">
                <thead><tr><th scope="col">Name</th><th scope="col">{isService ? 'Service ID' : 'Details'}</th>
                  {isService && <th scope="col">State</th>}</tr></thead>
                <tbody>{rows.map((row) => <tr key={row.id} data-selected={selectedId === row.id}>
                  <td>
                    {isService ? (
                      <button type="button" className="process-inspect" onClick={() => {
                        setSelectedId(selectedId === row.id ? null : row.id);
                        setActionNote(null);
                        setConfirmAction(null);
                      }}>
                        <span className="process-icon"><Cog size={13} aria-hidden="true" /></span>
                        <span>{row.name}</span>
                      </button>
                    ) : row.name}
                  </td>
                  <td>{isService ? row.id : row.detail ?? '—'}</td>
                  {isService && <td>{row.state ?? 'Unavailable'}</td>}
                </tr>)}</tbody>
              </table>
              {!rows.length && <p className="note" role="status">No {kind} match your search.</p>}
            </div>
          </>}
  </Panel>;

  if (!selected) return tablePanel;

  return (
    <div className="process-page process-layout">
      {tablePanel}
      <Panel
        title="Service details"
        className="process-detail"
        action={<button className="icon-button" type="button" aria-label="Close service details" onClick={() => setSelectedId(null)}><X size={16} aria-hidden="true" /></button>}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '6px' }}>
          <Cog size={18} aria-hidden="true" />
          <h3 style={{ margin: 0 }}>{selected.name}</h3>
        </div>
        <dl className="fact-list">
          <div><dt>Service ID</dt><dd>{selected.id}</dd></div>
          <div><dt>Status</dt><dd>{selected.state ?? 'Unavailable'}</dd></div>
          {selected.detail && <div><dt>Description</dt><dd>{selected.detail}</dd></div>}
          <div><dt>Protection</dt><dd>{protectedSvc ? 'Protected core service' : 'Standard service'}</dd></div>
        </dl>
        <div className="process-detail-section">
          <h4>Importance &amp; impact</h4>
          <StatusBadge tone={protectedSvc ? 'negative' : 'neutral'}>
            {protectedSvc ? <><Shield size={12} aria-hidden="true" /> Core service</> : 'System / background service'}
          </StatusBadge>
          <p className="note" style={{ marginTop: '6px' }}>
            {protectedSvc
              ? 'This core system service is protected from modification inside UDD.'
              : 'Modifying system services may require administrative privileges and can interrupt background functionality.'}
          </p>
        </div>
        <div className="process-detail-section">
          <h4>Service controls</h4>
          {confirmAction && (
            <div className="notice notice-warning" role="alertdialog" style={{ marginBottom: '8px' }}>
              <div><strong>Confirm {confirmAction}</strong><p>Apply {confirmAction} to {selected.id}?</p></div>
              <div style={{ display: 'flex', gap: '6px' }}>
                <button className="text-button" type="button" onClick={() => setConfirmAction(null)}>Cancel</button>
                <button className="text-button" type="button" disabled={actionBusy} onClick={() => {
                  const act = confirmAction;
                  setConfirmAction(null);
                  void runServiceAction(act);
                }}>Confirm</button>
              </div>
            </div>
          )}
          {actionNote && <p className="note" role="status">{actionNote}</p>}
          <div className="detail-actions-grid">
            <button type="button" disabled={actionBusy || protectedSvc} onClick={() => void runServiceAction('start')}>Start</button>
            <button type="button" className="danger" disabled={actionBusy || protectedSvc} onClick={() => setConfirmAction('stop')}>Stop</button>
            <button type="button" disabled={actionBusy || protectedSvc} onClick={() => setConfirmAction('restart')}>Restart</button>
          </div>
        </div>
      </Panel>
    </div>
  );
});
