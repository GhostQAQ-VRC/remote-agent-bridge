import React from 'react';
import { cn } from './ui/primitives';

export function MeshGlyph({ className, size = 24 }: { className?: string; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      className={className}
      aria-hidden
    >
      <circle
        cx="16"
        cy="16"
        r="10.3"
        stroke="currentColor"
        strokeOpacity="0.3"
        strokeWidth="1.1"
        strokeDasharray="1.2 3.4"
      />
      <g stroke="currentColor" strokeWidth="1.55" strokeLinecap="round" opacity="0.9">
        <path d="M16 16 26.3 16" />
        <path d="M16 16 21.15 24.9" />
        <path d="M16 16 10.85 24.9" />
        <path d="M16 16 5.7 16" />
        <path d="M16 16 10.85 7.1" />
        <path d="M16 16 21.15 7.1" />
      </g>
      <circle cx="16" cy="16" r="2.35" fill="currentColor" />
      <g fill="currentColor">
        <circle cx="26.3" cy="16" r="1.85" />
        <circle cx="21.15" cy="24.9" r="1.85" />
        <circle cx="10.85" cy="24.9" r="1.85" />
        <circle cx="5.7" cy="16" r="1.85" />
        <circle cx="10.85" cy="7.1" r="1.85" />
        <circle cx="21.15" cy="7.1" r="1.85" />
      </g>
    </svg>
  );
}

export function Logo({ collapsed = false, className }: { collapsed?: boolean; className?: string }) {
  return (
    <div className={cn('flex items-center gap-2.5', className)}>
      <span className="flex h-7 w-7 items-center justify-center text-accent">
        <MeshGlyph size={25} />
      </span>
      {!collapsed && (
        <span className="flex items-baseline gap-2">
          <span className="font-serif text-[19px] font-semibold leading-none tracking-[-0.015em] text-ink">
            MeshDesk
          </span>
          <span className="text-[9px] font-medium uppercase tracking-[0.14em] text-ink-4">v0.1</span>
        </span>
      )}
    </div>
  );
}

export function Avatar({
  name,
  platform,
  size = 34,
  className,
}: {
  name: string;
  platform?: string;
  size?: number;
  className?: string;
}) {
  const initial = name.trim().slice(0, 1).toUpperCase() || 'M';
  return (
    <div
      className={cn(
        'flex shrink-0 items-center justify-center rounded-[10px] border border-accent/15 bg-accent-soft font-serif font-medium text-accent-ink',
        className,
      )}
      style={{ width: size, height: size, fontSize: size * 0.44 }}
    >
      {initial}
    </div>
  );
}

export function DecorativeMesh({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 240 140" fill="none" className={className} aria-hidden>
      <g stroke="currentColor" strokeWidth="0.7" opacity="0.5">
        <path d="M20 100 60 76 100 96 140 64 180 84 220 52" />
        <path d="M40 40 80 58 120 30 160 54 200 32" />
        <path d="M60 76 80 58M100 96 120 30M140 64 160 54M100 96 140 64M60 76 100 96M80 58 100 96M120 30 140 64" />
      </g>
      <g fill="currentColor">
        <circle cx="20" cy="100" r="2.4" />
        <circle cx="60" cy="76" r="2.8" />
        <circle cx="100" cy="96" r="2.4" />
        <circle cx="140" cy="64" r="3" />
        <circle cx="180" cy="84" r="2.2" />
        <circle cx="220" cy="52" r="2.6" />
        <circle cx="40" cy="40" r="2.2" />
        <circle cx="80" cy="58" r="2.4" />
        <circle cx="120" cy="30" r="2.2" />
        <circle cx="160" cy="54" r="2.4" />
        <circle cx="200" cy="32" r="2.2" />
      </g>
    </svg>
  );
}
