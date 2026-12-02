export interface Preferences {
  refreshSeconds: number;
  historyMinutes: number;
  cpuThreshold: number;
  memoryThreshold: number;
  theme: 'dark' | 'light';
}

export const preferenceBounds = {
  refreshSeconds: { min: 1, max: 10 },
  historyMinutes: { min: 1, max: 30 },
  cpuThreshold: { min: 1, max: 100 },
  memoryThreshold: { min: 1, max: 100 },
} as const;

export type NumericPreference = keyof typeof preferenceBounds;

export const defaultPreferences: Preferences = {
  refreshSeconds: 1,
  historyMinutes: 1,
  cpuThreshold: 90,
  memoryThreshold: 90,
  theme: 'dark',
};

export function validPreference(key: NumericPreference, value: number) {
  const { min, max } = preferenceBounds[key];
  return Number.isInteger(value) && value >= min && value <= max;
}
