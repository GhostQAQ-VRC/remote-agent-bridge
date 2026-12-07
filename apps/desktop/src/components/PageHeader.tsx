import React from 'react';
import { cn } from './ui/primitives';

export function PageHeader({
  eyebrow,
  title,
  description,
  actions,
  className,
}: {
  eyebrow?: React.ReactNode;
  title: React.ReactNode;
  description?: React.ReactNode;
  actions?: React.ReactNode;
  className?: string;
}) {
  return (
    <div className={cn('flex items-end justify-between gap-6', className)}>
      <div className="min-w-0">
        {eyebrow && <div className="eyebrow mb-2 flex items-center gap-2">{eyebrow}</div>}
        <h1 className="font-serif text-[30px] font-medium leading-[1.12] tracking-[-0.02em] text-ink">
          {title}
        </h1>
        {description && (
          <p className="mt-2 max-w-[560px] text-[12.5px] leading-relaxed text-ink-3">{description}</p>
        )}
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2 pb-1">{actions}</div>}
    </div>
  );
}

export function SectionHeader({
  title,
  count,
  action,
  className,
}: {
  title: string;
  count?: React.ReactNode;
  action?: React.ReactNode;
  className?: string;
}) {
  return (
    <div className={cn('mb-3 flex items-center justify-between', className)}>
      <div className="flex items-baseline gap-2">
        <h2 className="font-serif text-[17px] font-medium tracking-[-0.01em] text-ink">{title}</h2>
        {count !== undefined && (
          <span className="text-[11px] font-medium text-ink-4 tabular">{count}</span>
        )}
      </div>
      {action}
    </div>
  );
}
