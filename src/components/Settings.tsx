import { Moon, Sun } from 'lucide-react';
import { useState } from 'react';
import type { FormEvent } from 'react';
import { preferenceBounds, validPreference } from '../lib/settings';
import type { NumericPreference, Preferences } from '../lib/settings';
import { Panel } from './Panel';

const numericLabels: Record<NumericPreference, string> = {
  refreshSeconds: 'Sampling interval',
  historyMinutes: 'History window',
  cpuThreshold: 'CPU threshold',
  memoryThreshold: 'Memory threshold',
};

export function Settings({ preferences, save, desktopAvailable }: {
  preferences: Preferences;
  save: (next: Preferences) => Promise<void>;
  desktopAvailable: boolean;
}) {
  const [draft, setDraft] = useState(preferences);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const dirty = (Object.keys(draft) as (keyof Preferences)[]).some((key) => draft[key] !== preferences[key]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving || !dirty) return;
    const fields = Object.keys(preferenceBounds) as NumericPreference[];
    const invalid = fields.find((key) => !validPreference(key, draft[key]));
    if (invalid) {
      const { min, max } = preferenceBounds[invalid];
      setStatus(`${numericLabels[invalid]} must be a whole number from ${min} to ${max}.`);
      return;
    }
    setSaving(true);
    setStatus(null);
    try {
      await save(draft);
      setStatus('Settings saved for this session.');
    } catch {
      setStatus('Settings could not be saved. Try again from the desktop app.');
    } finally {
      setSaving(false);
    }
  }

  function numberField(key: NumericPreference, unit: string, disabled = false) {
    const { min, max } = preferenceBounds[key];
    return (
      <label className="setting-row">
        <span>{numericLabels[key]}<small>{min}–{max} {unit}</small></span>
        <input
          type="number"
          min={min}
          max={max}
          step={1}
          disabled={disabled || saving}
          required
          value={Number.isNaN(draft[key]) ? '' : draft[key]}
          onChange={(event) => {
            const value = event.currentTarget.valueAsNumber;
            setDraft((current) => ({ ...current, [key]: value }));
            setStatus(null);
          }}
        />
      </label>
    );
  }

  return (
    <form className="stack" onSubmit={submit} noValidate>
      <div className="settings-grid">
        <Panel title="Telemetry" description="Collection and history for this session.">
          {numberField('refreshSeconds', 'seconds', !desktopAvailable)}
          {numberField('historyMinutes', 'minutes')}
          <label className="setting-row">
            <span>Performance mode<small>Adaptive CPU &amp; RAM budget</small></span>
            <select
              disabled={!desktopAvailable || saving}
              value={draft.performanceMode ?? 'live'}
              onChange={(event) => {
                const performanceMode = event.currentTarget.value as Preferences['performanceMode'];
                setDraft((current) => ({ ...current, performanceMode }));
                setStatus(null);
              }}
            >
              <option value="live">Live (fast updates)</option>
              <option value="balanced">Balanced (adaptive)</option>
              <option value="ultra_light">Ultra-light (essential)</option>
              <option value="background">Background (minimal)</option>
            </select>
          </label>
          <p className="note">Charts keep up to 300 samples in memory.</p>
        </Panel>
        <Panel title="Alert thresholds" description="Record crossings for CPU and physical memory usage.">
          {numberField('cpuThreshold', 'percent')}
          {numberField('memoryThreshold', 'percent')}
        </Panel>
        <Panel title="Appearance">
          <fieldset className="theme-control" disabled={saving}>
            <legend className="sr-only">Color theme</legend>
            {(['dark', 'light'] as const).map((theme) => {
              const Icon = theme === 'dark' ? Moon : Sun;
              return (
                <label key={theme}>
                  <input
                    name="theme"
                    type="radio"
                    value={theme}
                    checked={draft.theme === theme}
                    onChange={() => {
                      setDraft((current) => ({ ...current, theme }));
                      setStatus(null);
                    }}
                  />
                  <Icon size={15} aria-hidden="true" />{theme === 'dark' ? 'Dark' : 'Light'}
                </label>
              );
            })}
          </fieldset>
        </Panel>
      </div>
      <div className="settings-actions">
        <button type="submit" className="primary-button" disabled={saving || !dirty}>
          {saving ? 'Saving…' : 'Save settings'}
        </button>
        {status && <p role="status">{status}</p>}
      </div>
    </form>
  );
}
