import { Minus, Square, X } from 'lucide-react';
import { useApp } from '../store/app';
import { bridge, isDesktop } from '../lib/bridge';
import { Badge } from './ui/primitives';
import { MeshGlyph } from './Logo';

function WindowControls() {
  return (
    <div className="ml-1 flex items-center">
      <button
        onClick={() => bridge.windowControl('minimize')}
        className="flex h-[30px] w-[42px] items-center justify-center rounded-[6px] text-ink-3 transition-colors hover:bg-inset hover:text-ink"
        aria-label="最小化"
      >
        <Minus size={14} strokeWidth={1.9} />
      </button>
      <button
        onClick={() => bridge.windowControl('maximize')}
        className="flex h-[30px] w-[42px] items-center justify-center rounded-[6px] text-ink-3 transition-colors hover:bg-inset hover:text-ink"
        aria-label="最大化"
      >
        <Square size={10.5} strokeWidth={1.9} />
      </button>
      <button
        onClick={() => bridge.windowControl('close')}
        className="flex h-[30px] w-[42px] items-center justify-center rounded-[6px] text-ink-3 transition-colors hover:bg-[#c0392b] hover:text-white"
        aria-label="关闭"
      >
        <X size={15} strokeWidth={1.9} />
      </button>
    </div>
  );
}

export function TitleBar() {
  const snapshot = useApp((s) => s.snapshot);
  const setPage = useApp((s) => s.setPage);
  const listening = snapshot?.host.listening;

  return (
    <div
      data-tauri-drag-region
      className="flex h-[42px] shrink-0 select-none items-center"
    >
      <div data-tauri-drag-region className="flex h-full w-[236px] shrink-0 items-center px-5">
        <button
          onClick={() => setPage('home')}
          className="no-drag flex items-center gap-2 rounded-lg outline-none"
          aria-label="返回概览"
        >
          <MeshGlyph size={20} className="text-accent" />
          <span className="font-serif text-[16px] font-semibold tracking-[-0.015em] text-ink">
            MeshDesk
          </span>
        </button>
      </div>
      <div
        data-tauri-drag-region
        onDoubleClick={() => bridge.windowControl('maximize')}
        className="flex h-full flex-1 items-center justify-between pl-7 pr-3"
      >
        <div data-tauri-drag-region className="flex items-center gap-1.5 text-[10.5px] tracking-wide text-ink-4">
          <span className="inline-block h-[5px] w-[5px] rounded-full bg-ok/70" />
          端到端加密 · P2P 优先
        </div>
        <div className="no-drag flex items-center gap-2">
          {!isDesktop && (
            <span className="rounded-full border border-line bg-surface px-2 py-[3px] text-[10px] font-medium text-ink-3">
              浏览器预览
            </span>
          )}
          {listening !== undefined && (
            <Badge tone={listening ? 'ok' : 'neutral'} dot pulse={listening}>
              {listening ? '本机可连接' : '未开启监听'}
            </Badge>
          )}
          {isDesktop && <WindowControls />}
        </div>
      </div>
    </div>
  );
}
