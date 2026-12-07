import React, { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { AlertCircle, Check, CheckCircle2, Info, X } from 'lucide-react';
import { cn } from './primitives';
import { MeshGlyph } from '../Logo';

/* ------------------------------ Modal ------------------------------ */

export function Modal({
  open,
  onClose,
  children,
  width = 460,
  dismissable = true,
  className,
}: {
  open: boolean;
  onClose: () => void;
  children: React.ReactNode;
  width?: number;
  dismissable?: boolean;
  className?: string;
}) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && dismissable) onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose, dismissable]);

  if (!open) return null;
  return createPortal(
    <div className="fixed inset-0 z-[70] flex items-center justify-center p-6">
      <div
        className="anim-fade-in absolute inset-0 bg-[#171614]/45 backdrop-blur-[3px]"
        onClick={() => dismissable && onClose()}
      />
      <div
        role="dialog"
        aria-modal="true"
        className={cn('card anim-pop relative max-h-[88vh] w-full overflow-y-auto rounded-[20px] p-6 shadow-pop', className)}
        style={{ maxWidth: width }}
      >
        {children}
      </div>
    </div>,
    document.body,
  );
}

export function ModalHeader({
  eyebrow,
  title,
  description,
  icon,
  onClose,
  tone = 'accent',
}: {
  eyebrow?: string;
  title: string;
  description?: string;
  icon?: React.ReactNode;
  onClose?: () => void;
  tone?: 'accent' | 'ok' | 'warn' | 'bad';
}) {
  const tones: Record<string, string> = {
    accent: 'bg-accent-soft text-accent-ink border-accent/15',
    ok: 'bg-ok-soft text-ok border-ok/15',
    warn: 'bg-warn-soft text-warn border-warn/15',
    bad: 'bg-bad-soft text-bad border-bad/15',
  };
  return (
    <div className="flex items-start gap-3.5">
      {icon && (
        <div className={cn('mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-[12px] border', tones[tone])}>
          {icon}
        </div>
      )}
      <div className="min-w-0 flex-1">
        {eyebrow && <div className="eyebrow mb-1">{eyebrow}</div>}
        <h2 className="font-serif text-[22px] font-medium leading-[1.25] tracking-[-0.01em] text-ink">{title}</h2>
        {description && <p className="mt-1.5 text-[12.5px] leading-relaxed text-ink-3">{description}</p>}
      </div>
      {onClose && (
        <button
          type="button"
          onClick={onClose}
          className="-mr-1 -mt-1 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-ink-3 transition-colors hover:bg-inset hover:text-ink"
          aria-label="关闭"
        >
          <X size={16} />
        </button>
      )}
    </div>
  );
}

export function ModalFooter({ children, className }: { children: React.ReactNode; className?: string }) {
  return <div className={cn('mt-6 flex items-center justify-end gap-2', className)}>{children}</div>;
}

/* ------------------------------ Menu ------------------------------ */

export function Menu({
  trigger,
  children,
  align = 'end',
  width = 240,
}: {
  trigger: (props: { open: boolean; toggle: () => void }) => React.ReactNode;
  children: (close: () => void) => React.ReactNode;
  align?: 'start' | 'end';
  width?: number;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    window.addEventListener('pointerdown', onDown);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('pointerdown', onDown);
      window.removeEventListener('keydown', onKey);
    };
  }, [open]);

  return (
    <div className="relative inline-flex" ref={ref}>
      {trigger({ open, toggle: () => setOpen((v) => !v) })}
      {open && (
        <div
          className={cn(
            'card anim-pop absolute top-[calc(100%+6px)] z-50 rounded-[12px] p-1.5 shadow-pop',
            align === 'end' ? 'right-0 origin-top-right' : 'left-0 origin-top-left',
          )}
          style={{ width }}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}

export function MenuItem({
  icon,
  label,
  hint,
  active,
  danger,
  onClick,
  disabled,
}: {
  icon?: React.ReactNode;
  label: React.ReactNode;
  hint?: React.ReactNode;
  active?: boolean;
  danger?: boolean;
  onClick?: () => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className={cn(
        'flex w-full items-center gap-2.5 rounded-[8px] px-2.5 py-2 text-left text-[12.5px] transition-colors',
        disabled
          ? 'cursor-not-allowed text-ink-4'
          : danger
            ? 'text-bad hover:bg-bad-soft'
            : 'text-ink-2 hover:bg-inset hover:text-ink',
      )}
    >
      {icon && <span className={cn('shrink-0', danger ? 'text-bad' : 'text-ink-3')}>{icon}</span>}
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {hint && <span className="shrink-0 text-[11px] text-ink-4">{hint}</span>}
      {active && <Check size={14} className="shrink-0 text-accent" />}
    </button>
  );
}

export function MenuLabel({ children }: { children: React.ReactNode }) {
  return <div className="eyebrow px-2.5 pb-1 pt-2">{children}</div>;
}

/* ------------------------------ Toasts ------------------------------ */

export type ToastTone = 'info' | 'ok' | 'warn' | 'error';

const toastIcon: Record<ToastTone, React.ReactNode> = {
  info: <Info size={14} className="text-ink-3" />,
  ok: <CheckCircle2 size={14} className="text-ok" />,
  warn: <AlertCircle size={14} className="text-warn" />,
  error: <AlertCircle size={14} className="text-bad" />,
};

export function Toaster({
  toasts,
  onDismiss,
  lifted,
}: {
  toasts: Array<{ id: number; tone: ToastTone; message: string }>;
  onDismiss: (id: number) => void;
  lifted?: boolean;
}) {
  if (!toasts.length) return null;
  return createPortal(
    <div
      className={
        lifted
          ? 'pointer-events-none fixed bottom-24 left-1/2 z-[90] flex -translate-x-1/2 flex-col items-center gap-2'
          : 'pointer-events-none fixed bottom-6 left-1/2 z-[90] flex -translate-x-1/2 flex-col items-center gap-2'
      }
    >
      {toasts.map((t) => (
        <div
          key={t.id}
          className="anim-fade-up pointer-events-auto flex items-center gap-2.5 rounded-full border border-line bg-surface/95 py-2 pl-3 pr-2 text-[12.5px] text-ink shadow-pop backdrop-blur"
        >
          {toastIcon[t.tone]}
          <span>{t.message}</span>
          <button
            onClick={() => onDismiss(t.id)}
            className="flex h-5 w-5 items-center justify-center rounded-full text-ink-4 hover:bg-inset hover:text-ink-2"
          >
            <X size={12} />
          </button>
        </div>
      ))}
    </div>,
    document.body,
  );
}

/* ------------------------------ Full-page loading ------------------------------ */

export function BootScreen() {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-5 bg-bg">
      <div className="relative flex h-14 w-14 items-center justify-center">
        <div className="absolute inset-0 rounded-full border border-line/80" />
        <div className="absolute inset-0 rounded-full border border-transparent border-t-accent anim-spin" />
        <MeshGlyph size={26} className="text-accent" />
      </div>
      <div className="flex flex-col items-center gap-1">
        <div className="font-serif text-[17px] font-medium text-ink-2">MeshDesk</div>
        <div className="text-[10px] tracking-wide text-ink-4">正在唤醒界面…</div>
      </div>
      <div className="h-[2px] w-28 overflow-hidden rounded-full bg-line">
        <div
          className="h-full w-10 rounded-full bg-accent/70"
          style={{ animation: 'boot-slide 1.3s ease-in-out infinite' }}
        />
      </div>
    </div>
  );
}
