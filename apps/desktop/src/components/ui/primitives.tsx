import React from 'react';
import { Loader2 } from 'lucide-react';
import { ROUTE_META, type Platform, type RouteKind } from '../../lib/types';
import { PLATFORM_TONE, routeTone } from '../../lib/format';

export function cn(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(' ');
}

/* ------------------------------ Button ------------------------------ */

type Variant = 'primary' | 'secondary' | 'ghost' | 'soft' | 'danger' | 'dark';
type Size = 'sm' | 'md' | 'lg' | 'icon' | 'icon-sm';

const variantClass: Record<Variant, string> = {
  primary:
    'bg-accent text-[#fffdf9] shadow-[inset_0_1px_0_rgba(255,255,255,0.16),0_1px_2px_rgba(110,45,20,0.22)] hover:bg-accent-hover active:bg-accent-hover',
  secondary:
    'bg-surface border border-line text-ink shadow-[0_1px_1px_rgba(31,30,29,0.03)] hover:border-line-2 hover:bg-surface-2/70',
  ghost: 'text-ink-2 hover:bg-inset hover:text-ink',
  soft: 'bg-accent-soft text-accent-ink hover:bg-accent-soft/75',
  danger: 'text-bad hover:bg-bad-soft',
  dark: 'bg-ink text-bg hover:opacity-90',
};

const sizeClass: Record<Size, string> = {
  sm: 'h-8 px-3 text-[12.5px] rounded-[8px] gap-1.5',
  md: 'h-10 px-4 text-[13.5px] rounded-[10px] gap-2',
  lg: 'h-11 px-5 text-[14px] rounded-[11px] gap-2',
  icon: 'h-10 w-10 rounded-[10px]',
  'icon-sm': 'h-8 w-8 rounded-[8px]',
};

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
  loading?: boolean;
  icon?: React.ReactNode;
  trailing?: React.ReactNode;
}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = 'secondary', size = 'md', loading, icon, trailing, className, children, disabled, ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      disabled={disabled || loading}
      className={cn(
        'inline-flex select-none items-center justify-center font-medium transition-[background-color,border-color,color,box-shadow,transform] duration-150 active:scale-[0.985] focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-accent/25 disabled:pointer-events-none disabled:opacity-45',
        variantClass[variant],
        sizeClass[size],
        className,
      )}
      {...rest}
    >
      {loading ? <Loader2 size={15} className="anim-spin" /> : icon}
      {children}
      {trailing}
    </button>
  );
});

/* ------------------------------ Badge ------------------------------ */

export function Badge({
  tone = 'neutral',
  dot,
  pulse,
  children,
  className,
}: {
  tone?: 'neutral' | 'ok' | 'warn' | 'bad' | 'accent' | 'violet' | 'blue';
  dot?: boolean;
  pulse?: boolean;
  children: React.ReactNode;
  className?: string;
}) {
  const tones: Record<string, string> = {
    neutral: 'bg-inset text-ink-3 border-line/70',
    ok: 'bg-ok-soft text-ok border-ok/15',
    warn: 'bg-warn-soft text-warn border-warn/15',
    bad: 'bg-bad-soft text-bad border-bad/15',
    accent: 'bg-accent-soft text-accent-ink border-accent/15',
    violet: 'bg-[#ede9f7] text-[#6b5a9e] border-[#d9d1ee] dark:bg-[#2c2738] dark:text-[#b8a8e0] dark:border-[#3f3852]',
    blue: 'bg-[#e7edf9] text-[#3f66a6] border-[#d3def2] dark:bg-[#232c3a] dark:text-[#9db8e6] dark:border-[#33415a]',
  };
  return (
    <span
      className={cn(
        'inline-flex h-[22px] items-center gap-1.5 rounded-full border px-2 text-[11px] font-medium leading-none',
        tones[tone],
        className,
      )}
    >
      {dot && (
        <span
          className={cn(
            'h-[5px] w-[5px] rounded-full bg-current opacity-90',
            pulse && 'pulse-dot',
          )}
        />
      )}
      {children}
    </span>
  );
}

/* ------------------------------ Platform ------------------------------ */

export function WindowsGlyph({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="currentColor" aria-hidden>
      <path d="M1.6 3.06 7.1 2.3v5.12H1.6V3.06Zm0 9.88 5.5.77V8.68H1.6v4.26Zm6.4.9 6.4.9V8.68H8v5.16Zm0-11.68v5.26h6.4V1.58L8 2.16Z" />
    </svg>
  );
}

export function MacGlyph({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.9} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3" />
    </svg>
  );
}

export function LinuxGlyph({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.4} aria-hidden>
      <rect x="2.2" y="3" width="11.6" height="10" rx="1.6" />
      <path d="m4.6 6 1.8 1.8-1.8 1.8M8.2 9.9h3" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

const platformGlyph: Record<Platform, React.FC<{ size?: number }>> = {
  windows: WindowsGlyph,
  macos: MacGlyph,
  linux: LinuxGlyph,
};

export function PlatformIcon({
  platform,
  size = 'md',
  tile = true,
  className,
}: {
  platform: Platform;
  size?: 'sm' | 'md' | 'lg';
  tile?: boolean;
  className?: string;
}) {
  const G = platformGlyph[platform];
  const tone = PLATFORM_TONE[platform];
  const dims = size === 'sm' ? 'h-7 w-7 rounded-[7px]' : size === 'lg' ? 'h-11 w-11 rounded-[11px]' : 'h-9 w-9 rounded-[9px]';
  const glyph = size === 'sm' ? 13 : size === 'lg' ? 19 : 15;
  if (!tile) {
    return (
      <span style={{ color: tone.fg }} className={className}>
        <G size={glyph} />
      </span>
    );
  }
  return (
    <span
      className={cn('inline-flex shrink-0 items-center justify-center border', dims, className)}
      style={{ background: tone.bg, color: tone.fg, borderColor: tone.border }}
    >
      <G size={glyph} />
    </span>
  );
}

/* ------------------------------ Route badge ------------------------------ */

export function RouteBadge({
  kind,
  rttMs,
  label,
  className,
}: {
  kind: RouteKind;
  rttMs?: number;
  label?: string;
  className?: string;
}) {
  const tone = routeTone(kind);
  const meta = ROUTE_META[kind] ?? ROUTE_META.direct;
  return (
    <span
      className={cn(
        'inline-flex h-[22px] items-center gap-1.5 rounded-full border px-2 text-[11px] font-medium leading-none',
        className,
      )}
      style={{ color: tone.text, background: tone.bg, borderColor: tone.border }}
    >
      <span className="h-[5px] w-[5px] rounded-full" style={{ background: tone.dot }} />
      <span>{label ?? meta.label}</span>
      {rttMs != null && (
        <span className="tabular opacity-70">{rttMs} ms</span>
      )}
    </span>
  );
}

/* ------------------------------ Switch ------------------------------ */

export function Switch({
  checked,
  onChange,
  disabled,
  size = 'md',
  ariaLabel,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  size?: 'sm' | 'md';
  ariaLabel?: string;
}) {
  const big = size === 'md';
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cn(
        'relative shrink-0 rounded-full border transition-colors duration-200 focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-accent/25 disabled:opacity-40',
        big ? 'h-[22px] w-[38px]' : 'h-[18px] w-[32px]',
        checked
          ? 'border-accent bg-accent'
          : 'border-line-2 bg-inset',
      )}
    >
      <span
        className={cn(
          'absolute top-1/2 -translate-y-1/2 rounded-full bg-white shadow-[0_1px_2px_rgba(0,0,0,0.25)] transition-transform duration-200',
          big ? 'left-[3px] h-4 w-4' : 'left-[2px] h-[12px] w-[12px]',
          checked ? (big ? 'translate-x-4' : 'translate-x-[14px]') : 'translate-x-0',
        )}
      />
    </button>
  );
}

/* ------------------------------ Kbd ------------------------------ */

export function Kbd({ children }: { children: React.ReactNode }) {
  return (
    <kbd className="inline-flex h-[19px] min-w-[19px] items-center justify-center rounded-[5px] border border-line-2/70 bg-surface px-1.5 font-mono text-[10px] text-ink-3 shadow-[0_1px_0_var(--line)]">
      {children}
    </kbd>
  );
}

/* ------------------------------ Spinner ------------------------------ */

export function Spinner({ size = 16, className }: { size?: number; className?: string }) {
  return <Loader2 size={size} className={cn('anim-spin text-accent', className)} />;
}

/* ------------------------------ Segmented ------------------------------ */

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  className,
}: {
  value: T;
  options: Array<{ value: T; label: React.ReactNode }>;
  onChange: (v: T) => void;
  className?: string;
}) {
  return (
    <div className={cn('inline-flex items-center gap-0.5 rounded-[9px] border border-line/80 bg-inset p-[3px]', className)}>
      {options.map((opt) => (
        <button
          key={opt.value}
          type="button"
          onClick={() => onChange(opt.value)}
          className={cn(
            'inline-flex h-[26px] items-center rounded-[6px] px-2.5 text-[12px] font-medium transition-all duration-150',
            value === opt.value
              ? 'bg-surface text-ink shadow-[0_1px_2px_rgba(31,30,29,0.08)]'
              : 'text-ink-3 hover:text-ink-2',
          )}
        >
          {opt.label}
        </button>
      ))}
    </div>
  );
}

/* ------------------------------ Status dot ------------------------------ */

export function StatusDot({
  tone = 'ok',
  pulse,
  size = 6,
}: {
  tone?: 'ok' | 'warn' | 'bad' | 'idle' | 'accent';
  pulse?: boolean;
  size?: number;
}) {
  const colors: Record<string, string> = {
    ok: 'var(--ok)',
    warn: 'var(--warn)',
    bad: 'var(--bad)',
    idle: 'var(--ink-4)',
    accent: 'var(--accent)',
  };
  return (
    <span
      className={cn('inline-block shrink-0 rounded-full', pulse && 'pulse-dot')}
      style={{
        width: size,
        height: size,
        background: colors[tone],
        boxShadow: tone === 'ok' ? `0 0 0 3px color-mix(in oklab, ${colors[tone]} 12%, transparent)` : undefined,
      }}
    />
  );
}

/* ------------------------------ Tooltip ------------------------------ */

export function Tooltip({ label, children }: { label: React.ReactNode; children: React.ReactNode }) {
  return (
    <span className="group relative inline-flex">
      {children}
      <span className="pointer-events-none absolute bottom-full left-1/2 z-50 mb-2 -translate-x-1/2 whitespace-nowrap rounded-[6px] border border-white/10 bg-ink px-2 py-1 text-[11px] font-medium text-bg opacity-0 shadow-lg transition-opacity delay-300 duration-150 group-hover:opacity-100">
        {label}
      </span>
    </span>
  );
}

/* ------------------------------ Empty state ------------------------------ */

export function EmptyState({
  icon,
  title,
  description,
  action,
  compact,
}: {
  icon?: React.ReactNode;
  title: string;
  description?: string;
  action?: React.ReactNode;
  compact?: boolean;
}) {
  return (
    <div className={cn('flex flex-col items-center justify-center text-center', compact ? 'py-8' : 'py-14')}>
      {icon && (
        <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-full border border-line bg-inset text-ink-3">
          {icon}
        </div>
      )}
      <div className="font-serif text-[17px] text-ink">{title}</div>
      {description && <div className="mt-1 max-w-[320px] text-[12.5px] leading-relaxed text-ink-3">{description}</div>}
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}
