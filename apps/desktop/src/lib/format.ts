import type { Platform, RouteKind } from './types';

export function formatDeviceCode(raw: string): string {
  const clean = raw.replace(/[^A-Za-z0-9]/g, '').toUpperCase();
  const groups: string[] = [];
  for (let i = 0; i < clean.length; i += 6) groups.push(clean.slice(i, i + 6));
  return groups.join('-');
}

export function normalizeTarget(raw: string): string {
  const t = raw.trim();
  if (t.includes('.') || t.includes(':') || t.startsWith('[') || /^\d+$/.test(t)) return t;
  return formatDeviceCode(t);
}

export function isAddressLike(raw: string): boolean {
  const t = raw.trim();
  return t.includes(':') || t.includes('.') || t.startsWith('[');
}

const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

export function relativeTime(ts: number | null | undefined, now = Date.now()): string {
  if (!ts) return '从未连接';
  const d = Math.max(0, now - ts);
  if (d < MIN) return '刚刚';
  if (d < HOUR) return `${Math.floor(d / MIN)} 分钟前`;
  if (d < DAY) return `${Math.floor(d / HOUR)} 小时前`;
  if (d < 2 * DAY) return '昨天';
  if (d < 7 * DAY) return `${Math.floor(d / DAY)} 天前`;
  return new Date(ts).toLocaleDateString('zh-CN', { month: 'long', day: 'numeric' });
}

export function formatClock(ts: number): string {
  return new Date(ts).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' });
}

export function formatDateLabel(ts: number, now = Date.now()): string {
  const d = new Date(ts);
  const n = new Date(now);
  if (d.toDateString() === n.toDateString()) return '今天';
  const y = new Date(now - DAY);
  if (d.toDateString() === y.toDateString()) return '昨天';
  return d.toLocaleDateString('zh-CN', { month: 'long', day: 'numeric' });
}

export function formatDuration(ms: number): string {
  if (ms < 1000) return '不到 1 秒';
  const totalSec = Math.floor(ms / 1000);
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  if (h > 0) return `${h} 小时 ${m} 分`;
  if (m > 0) return `${m} 分 ${s.toString().padStart(2, '0')} 秒`;
  return `${s} 秒`;
}

export function formatTimer(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  const mm = m.toString().padStart(2, '0');
  const ss = s.toString().padStart(2, '0');
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

export function formatBitrate(kbps: number): string {
  if (kbps >= 1000) return `${(kbps / 1000).toFixed(1)} Mbps`;
  return `${Math.round(kbps)} kbps`;
}

export function greeting(now = new Date()): string {
  const h = now.getHours();
  if (h < 5) return '夜深了';
  if (h < 11) return '早上好';
  if (h < 13) return '中午好';
  if (h < 18) return '下午好';
  return '晚上好';
}

export const PLATFORM_TONE: Record<Platform, { bg: string; fg: string; border: string }> = {
  windows: {
    bg: 'color-mix(in oklab, #4f7cff 11%, transparent)',
    fg: '#4f6ef2',
    border: 'color-mix(in oklab, #4f7cff 22%, transparent)',
  },
  macos: {
    bg: 'color-mix(in oklab, #8a857a 12%, transparent)',
    fg: '#6f6a5e',
    border: 'color-mix(in oklab, #8a857a 24%, transparent)',
  },
  linux: {
    bg: 'color-mix(in oklab, #c2903c 13%, transparent)',
    fg: '#a7762b',
    border: 'color-mix(in oklab, #c2903c 26%, transparent)',
  },
};

export const ROUTE_TONE: Record<string, { dot: string; text: string; bg: string; border: string }> = {
  green: {
    dot: '#3e8f6a',
    text: '#31775a',
    bg: 'color-mix(in oklab, #3e8f6a 10%, transparent)',
    border: 'color-mix(in oklab, #3e8f6a 22%, transparent)',
  },
  blue: {
    dot: '#4f7cc4',
    text: '#3f66a6',
    bg: 'color-mix(in oklab, #4f7cc4 10%, transparent)',
    border: 'color-mix(in oklab, #4f7cc4 22%, transparent)',
  },
  violet: {
    dot: '#8571bb',
    text: '#6c5aa0',
    bg: 'color-mix(in oklab, #8571bb 11%, transparent)',
    border: 'color-mix(in oklab, #8571bb 24%, transparent)',
  },
  amber: {
    dot: '#b98a35',
    text: '#8f6a24',
    bg: 'color-mix(in oklab, #b98a35 12%, transparent)',
    border: 'color-mix(in oklab, #b98a35 25%, transparent)',
  },
  orange: {
    dot: '#c06a3e',
    text: '#a0522d',
    bg: 'color-mix(in oklab, #c06a3e 11%, transparent)',
    border: 'color-mix(in oklab, #c06a3e 24%, transparent)',
  },
  teal: {
    dot: '#3d908c',
    text: '#2f746f',
    bg: 'color-mix(in oklab, #3d908c 11%, transparent)',
    border: 'color-mix(in oklab, #3d908c 23%, transparent)',
  },
  gray: {
    dot: '#8a857a',
    text: '#6b665c',
    bg: 'color-mix(in oklab, #8a857a 11%, transparent)',
    border: 'color-mix(in oklab, #8a857a 22%, transparent)',
  },
  neutral: {
    dot: '#8a857a',
    text: '#6b665c',
    bg: 'color-mix(in oklab, #8a857a 10%, transparent)',
    border: 'color-mix(in oklab, #8a857a 20%, transparent)',
  },
};

/** Only direct/IPv6 addresses are user-supplied and safe to display. */
export function routeShowsAddress(kind?: RouteKind): boolean {
  return kind === 'direct' || kind === 'ipv6';
}

/** Mode description used instead of an address for private underlays. */
export function routeModeNote(kind?: RouteKind): string {
  switch (kind) {
    case 'lan':
      return '同一局域网';
    case 'easytier':
      return 'EasyTier 虚拟局域网';
    case 'n2n':
      return 'N2N 虚拟局域网';
    case 'relay':
      return '服务器中继';
    case 'frp':
      return 'FRP 映射';
    case 'rendezvous':
      return 'P2P 打洞';
    case 'cache':
      return '上次成功路径';
    case 'direct':
      return '直接连接';
    case 'ipv6':
      return 'IPv6 直连';
    default:
      return '加密通道';
  }
}

export function routeTone(kind: RouteKind) {
  const tone =
    kind === 'lan'
      ? 'green'
      : kind === 'ipv6'
        ? 'blue'
        : kind === 'easytier'
          ? 'violet'
          : kind === 'n2n'
            ? 'amber'
            : kind === 'frp'
              ? 'orange'
              : kind === 'rendezvous'
                ? 'teal'
                : kind === 'relay'
                  ? 'gray'
                  : 'neutral';
  return ROUTE_TONE[tone] ?? ROUTE_TONE.neutral;
}

export function rttTone(rtt?: number): 'ok' | 'warn' | 'bad' | 'muted' {
  if (rtt == null) return 'muted';
  if (rtt < 40) return 'ok';
  if (rtt < 120) return 'warn';
  return 'bad';
}
