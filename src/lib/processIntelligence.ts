import type { Process } from '../types/telemetry';

export type ProcessCategory =
  | 'User application'
  | 'Background application'
  | 'Optional service'
  | 'Important system service'
  | 'Critical system process'
  | 'Protected desktop session process'
  | 'Kernel thread'
  | 'Unknown or unverified process';

export type SafetyTone = 'positive' | 'warning' | 'negative' | 'neutral';

export interface ProcessIntelligence {
  category: ProcessCategory;
  description: string;
  belongsToOs: boolean;
  isService: boolean;
  sessionImportance: string;
  impact: string;
  terminationPermitted: boolean;
  protectionReason: string | null;
  mayRestart: boolean;
  recommendation: string;
  tone: SafetyTone;
  fallbackKind: 'shield' | 'cpu' | 'service' | 'terminal' | 'app';
}

const KNOWN_APPS: Record<string, { label: string; impact: string; desc: string }> = {
  firefox: { label: 'Mozilla Firefox web browser', impact: 'Closing may interrupt open tabs, downloads, and unsaved web work.', desc: 'Web browser rendering and networking process.' },
  chromium: { label: 'Chromium web browser', impact: 'Closing may interrupt open tabs, downloads, and unsaved web work.', desc: 'Web browser process.' },
  chrome: { label: 'Google Chrome web browser', impact: 'Closing may interrupt open tabs, downloads, and unsaved web work.', desc: 'Web browser process.' },
  helium: { label: 'Helium web browser', impact: 'Closing may interrupt downloads and unsaved work.', desc: 'User web browser process.' },
  code: { label: 'Visual Studio Code', impact: 'Closing may lose unsaved editor buffers or interrupt active tasks.', desc: 'Code editor and language server host.' },
  kitty: { label: 'Kitty terminal emulator', impact: 'Closing terminates the terminal window and shell sessions inside it.', desc: 'GPU-accelerated terminal emulator.' },
  alacritty: { label: 'Alacritty terminal emulator', impact: 'Closing terminates the terminal window and shell sessions inside it.', desc: 'Terminal emulator.' },
  wezterm: { label: 'WezTerm terminal emulator', impact: 'Closing terminates the terminal window and shell sessions inside it.', desc: 'Terminal emulator.' },
};

const TERMINALS = new Set(['bash', 'zsh', 'fish', 'sh', 'dash', 'kitty', 'alacritty', 'wezterm', 'foot', 'konsole', 'gnome-terminal']);
const SESSION_COMPOSITOR = new Set(['hyprland', 'sway', 'gnome-shell', 'kwin_wayland', 'kwin_x11', 'xorg', 'xwayland']);
const IMPORTANT_SERVICES = new Set(['networkmanager', 'pipewire', 'wireplumber', 'pulseaudio', 'bluetoothd', 'wpa_supplicant', 'systemd-resolved', 'cupsd']);

export function classifyProcess(process: Process, childCount: number): ProcessIntelligence {
  const lower = process.name.toLowerCase();
  const exe = process.exePath?.toLowerCase() ?? '';

  if (process.pid <= 2 || process.ppid === 2 || (!process.exePath && (lower.startsWith('kworker') || lower.startsWith('ksoftirqd') || lower.startsWith('migration') || lower === 'kthreadd'))) {
    return {
      category: 'Kernel thread',
      description: 'Linux kernel worker or scheduling thread.',
      belongsToOs: true,
      isService: false,
      sessionImportance: 'Critical kernel infrastructure',
      impact: 'Kernel threads cannot and must not be terminated from user space.',
      terminationPermitted: false,
      protectionReason: 'Kernel thread protected by the operating system and dashboard.',
      mayRestart: false,
      recommendation: 'Do not terminate. Managed exclusively by the OS kernel.',
      tone: 'negative',
      fallbackKind: 'service',
    };
  }

  if (SESSION_COMPOSITOR.has(lower)) {
    return {
      category: 'Protected desktop session process',
      description: 'Active graphical compositor or display server.',
      belongsToOs: false,
      isService: true,
      sessionImportance: 'Essential for the active graphical session',
      impact: 'Terminating may immediately end your graphical desktop session and close all open windows.',
      terminationPermitted: false,
      protectionReason: 'Protected desktop session compositor.',
      mayRestart: false,
      recommendation: 'Active desktop compositor. Terminating may end the graphical session.',
      tone: 'negative',
      fallbackKind: 'service',
    };
  }

  if (process.isProtected) {
    return {
      category: 'Critical system process',
      description: 'Core operating system, init, or dashboard self-protection process.',
      belongsToOs: true,
      isService: true,
      sessionImportance: 'Critical to system stability or UDD itself',
      impact: 'Stopping this process can destabilize the OS session or terminate the dashboard.',
      terminationPermitted: false,
      protectionReason: 'Protected by dashboard safety policy.',
      mayRestart: true,
      recommendation: 'Protected system or dashboard process. Termination is blocked.',
      tone: 'negative',
      fallbackKind: 'service',
    };
  }

  if (IMPORTANT_SERVICES.has(lower)) {
    return {
      category: 'Important system service',
      description: 'Core system daemon providing networking, audio, or hardware coordination.',
      belongsToOs: true,
      isService: true,
      sessionImportance: 'High — supports networking, audio, or peripherals',
      impact: 'Stopping may disconnect network access, mute audio, or interrupt peripherals.',
      terminationPermitted: true,
      protectionReason: null,
      mayRestart: true,
      recommendation: `${process.name}: Important system service. Stopping may interrupt networking or audio and systemd may restart it.`,
      tone: 'warning',
      fallbackKind: 'service',
    };
  }

  const knownKey = Object.keys(KNOWN_APPS).find((k) => lower.includes(k));
  if (knownKey) {
    const info = KNOWN_APPS[knownKey];
    return {
      category: process.isForeground ? 'User application' : 'Background application',
      description: info.desc,
      belongsToOs: false,
      isService: false,
      sessionImportance: process.isForeground ? 'Active foreground application' : 'User application process',
      impact: info.impact,
      terminationPermitted: true,
      protectionReason: null,
      mayRestart: false,
      recommendation: `${info.label}. ${info.impact}`,
      tone: 'positive',
      fallbackKind: 'app',
    };
  }

  if (TERMINALS.has(lower)) {
    return {
      category: 'User application',
      description: 'Interactive shell or terminal emulator.',
      belongsToOs: false,
      isService: false,
      sessionImportance: childCount > 0 ? `Hosts ${childCount} child process(es)` : 'User shell session',
      impact: 'Closing will terminate the shell and any foreground jobs running inside it.',
      terminationPermitted: true,
      protectionReason: null,
      mayRestart: false,
      recommendation: 'User shell or terminal. Safe to close if no active work is running inside it.',
      tone: 'positive',
      fallbackKind: 'terminal',
    };
  }

  if (exe.startsWith('/usr/lib/systemd') || exe.startsWith('/usr/sbin/') || process.user === 'root') {
    return {
      category: 'Optional service',
      description: 'System or background daemon running under system privileges.',
      belongsToOs: true,
      isService: true,
      sessionImportance: 'Background system service',
      impact: 'Stopping may disable a background capability or require elevated privileges.',
      terminationPermitted: true,
      protectionReason: null,
      mayRestart: true,
      recommendation: 'Background system service. Verify its role before stopping; may require root permissions.',
      tone: 'warning',
      fallbackKind: 'service',
    };
  }

  if (process.exePath) {
    return {
      category: process.isForeground ? 'User application' : 'Background application',
      description: `User-space executable (${process.exePath}).`,
      belongsToOs: false,
      isService: false,
      sessionImportance: process.isForeground ? 'Active foreground window' : 'User background process',
      impact: childCount > 0 ? `Has ${childCount} child process(es) that may also be affected.` : 'Closing ends this user-space process.',
      terminationPermitted: true,
      protectionReason: null,
      mayRestart: false,
      recommendation: 'Verified user-space executable. Review unsaved work before ending.',
      tone: 'neutral',
      fallbackKind: 'app',
    };
  }

  return {
    category: 'Unknown or unverified process',
    description: 'Executable path could not be verified from user space.',
    belongsToOs: false,
    isService: false,
    sessionImportance: 'Unverified',
    impact: 'Purpose could not be verified. Investigate before terminating.',
    terminationPermitted: true,
    protectionReason: null,
    mayRestart: false,
    recommendation: 'Purpose could not be verified. Investigate before terminating.',
    tone: 'warning',
    fallbackKind: 'app',
  };
}
