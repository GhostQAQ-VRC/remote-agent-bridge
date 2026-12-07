import React, { useEffect, useState } from 'react';
import { Switch, cn } from '../../components/ui/primitives';

export function SettingsCard({
  title,
  description,
  children,
  action,
  className,
}: {
  title: string;
  description?: string;
  children: React.ReactNode;
  action?: React.ReactNode;
  className?: string;
}) {
  return (
    <section className={cn('card overflow-hidden', className)}>
      <div className="flex items-start justify-between gap-4 border-b border-line/70 px-5 py-4">
        <div>
          <h2 className="font-serif text-[16.5px] font-medium tracking-[-0.01em] text-ink">{title}</h2>
          {description && <p className="mt-0.5 text-[11.5px] leading-relaxed text-ink-3">{description}</p>}
        </div>
        {action}
      </div>
      <div className="px-5">{children}</div>
    </section>
  );
}

export function SettingRow({
  title,
  description,
  control,
  last,
  className,
}: {
  title: React.ReactNode;
  description?: React.ReactNode;
  control?: React.ReactNode;
  last?: boolean;
  className?: string;
}) {
  return (
    <div
      className={cn(
        'flex items-center justify-between gap-6 py-3.5',
        !last && 'border-b border-line/60',
        className,
      )}
    >
      <div className="min-w-0">
        <div className="text-[12.5px] font-medium text-ink">{title}</div>
        {description && (
          <div className="mt-0.5 text-[11px] leading-relaxed text-ink-3">{description}</div>
        )}
      </div>
      {control && <div className="shrink-0">{control}</div>}
    </div>
  );
}

export function TextField({
  value,
  onCommit,
  placeholder,
  mono,
  type = 'text',
  className,
  ariaLabel,
  disabled,
}: {
  value: string | number;
  onCommit: (v: string) => void;
  placeholder?: string;
  mono?: boolean;
  type?: string;
  className?: string;
  ariaLabel?: string;
  disabled?: boolean;
}) {
  const [v, setV] = useState(String(value));
  useEffect(() => setV(String(value)), [value]);
  return (
    <input
      value={v}
      disabled={disabled}
      type={type}
      aria-label={ariaLabel}
      spellCheck={false}
      onChange={(e) => setV(e.target.value)}
      onBlur={() => {
        if (v !== String(value)) onCommit(v);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') (e.target as HTMLInputElement).blur();
        if (e.key === 'Escape') {
          setV(String(value));
          (e.target as HTMLInputElement).blur();
        }
      }}
      placeholder={placeholder}
      className={cn(
        'h-8 rounded-[8px] border border-line bg-surface px-2.5 text-[11.5px] text-ink outline-none transition-all placeholder:text-ink-4 hover:border-line-2 focus:border-accent/50 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--accent)_9%,transparent)] disabled:opacity-50',
        mono && 'font-mono text-[10.5px]',
        className ?? 'w-[210px]',
      )}
    />
  );
}

export function SettingsNote({
  icon,
  children,
  tone = 'neutral',
}: {
  icon?: React.ReactNode;
  children: React.ReactNode;
  tone?: 'neutral' | 'ok' | 'warn';
}) {
  const tones = {
    neutral: 'bg-inset/60 text-ink-3',
    ok: 'bg-ok-soft/60 text-ink-2',
    warn: 'bg-warn-soft/60 text-ink-2',
  };
  return (
    <div className={cn('flex items-start gap-2 rounded-[9px] px-3 py-2.5 text-[10.5px] leading-relaxed', tones[tone])}>
      {icon && <span className={cn('mt-px shrink-0', tone === 'ok' ? 'text-ok' : tone === 'warn' ? 'text-warn' : 'text-ink-4')}>{icon}</span>}
      <span>{children}</span>
    </div>
  );
}

export function SelectField({
  value,
  onChange,
  options,
  className,
  ariaLabel,
}: {
  value: string;
  onChange: (value: string) => void;
  options: Array<{ value: string; label: string }>;
  className?: string;
  ariaLabel?: string;
}) {
  return (
    <select
      value={value}
      aria-label={ariaLabel}
      onChange={(e) => onChange(e.target.value)}
      className={cn(
        'h-8 rounded-[8px] border border-line bg-surface px-2 text-[11.5px] text-ink outline-none transition-all hover:border-line-2 focus:border-accent/50 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--accent)_9%,transparent)]',
        className ?? 'w-[210px]',
      )}
    >
      {options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

export function ToggleField({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex h-8 items-center justify-between gap-2 rounded-[8px] border border-line bg-surface px-2.5">
      <span className="text-[10px] text-ink-3">{label}</span>
      <Switch size="sm" checked={checked} onChange={onChange} ariaLabel={label} />
    </div>
  );
}
