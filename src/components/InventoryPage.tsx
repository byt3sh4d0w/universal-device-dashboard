import { memo, useEffect, useMemo, useState } from 'react';
import { desktop, type InventoryKind } from '../lib/desktop';
import type { InventoryEntry, Metric } from '../types/telemetry';
import { Panel } from './Panel';
import { MetricState } from './Status';

export const InventoryPage = memo(function InventoryPage({ kind, available }: {
  kind: InventoryKind;
  available: boolean;
}) {
  const [inventory, setInventory] = useState<Metric<InventoryEntry[]> | null>(null);
  const [loading, setLoading] = useState(true);
  const [request, setRequest] = useState(0);
  const [search, setSearch] = useState('');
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

  const refresh = <button type="button" className="primary-button" disabled={!available || loading}
    onClick={() => { setLoading(true); setRequest((value) => value + 1); }}>Refresh</button>;
  return <Panel title={title} action={refresh}>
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
                <tbody>{rows.map((row) => <tr key={row.id}>
                  <td>{row.name}</td><td>{isService ? row.id : row.detail ?? '—'}</td>
                  {isService && <td>{row.state ?? 'Unavailable'}</td>}
                </tr>)}</tbody>
              </table>
              {!rows.length && <p className="note" role="status">No {kind} match your search.</p>}
            </div>
          </>}
  </Panel>;
});
