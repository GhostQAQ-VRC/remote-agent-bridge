import { cn } from '../components/ui/primitives';

export function SafetyCode({
  code,
  size = 'md',
}: {
  code: string;
  size?: 'sm' | 'md';
}) {
  const digits = code.replace(/\D/g, '').slice(0, 6).split('');
  return (
    <div className="flex items-center justify-center gap-1.5">
      {digits.map((d, i) => (
        <span
          key={i}
          className={cn(
            'flex items-center justify-center rounded-[8px] border border-line/80 bg-inset/70 font-mono font-medium tabular text-ink shadow-[inset_0_1px_0_rgba(255,255,255,0.5)]',
            size === 'md' ? 'h-10 w-8 text-[17px]' : 'h-8 w-6 text-[14px]',
            i === 3 && 'ml-2',
          )}
        >
          {d}
        </span>
      ))}
    </div>
  );
}
