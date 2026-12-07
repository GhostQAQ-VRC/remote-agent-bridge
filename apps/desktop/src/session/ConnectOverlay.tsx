import { Check, Circle, Minus, X } from 'lucide-react';
import type { CandidateState, SessionState } from '../lib/types';
import { ROUTE_META } from '../lib/types';
import { routeModeNote, routeShowsAddress, routeTone } from '../lib/format';
import { bridge } from '../lib/bridge';
import { Button, PlatformIcon, Spinner, cn } from '../components/ui/primitives';

const stageText: Record<SessionState['phase'], string> = {
  resolving: '解析候选地址…',
  connecting: '正在尝试最快路径…',
  authenticating: '正在验证身份…',
  'awaiting-host': '等待主机确认…',
  connected: '已连接',
  reconnecting: '正在重新连接…',
  ended: '会话已结束',
};

function CandidateIcon({ state }: { state: CandidateState['state'] }) {
  if (state === 'ok')
    return (
      <span className="flex h-4 w-4 items-center justify-center rounded-full bg-ok-soft text-ok">
        <Check size={10} strokeWidth={3} />
      </span>
    );
  if (state === 'probing') return <Spinner size={13} />;
  if (state === 'failed')
    return (
      <span className="flex h-4 w-4 items-center justify-center rounded-full bg-inset text-ink-4">
        <X size={10} />
      </span>
    );
  if (state === 'skipped')
    return (
      <span className="flex h-4 w-4 items-center justify-center rounded-full bg-inset text-ink-4">
        <Minus size={10} />
      </span>
    );
  return (
    <span className="flex h-4 w-4 items-center justify-center text-line-2">
      <Circle size={7} />
    </span>
  );
}

const stateColor: Record<CandidateState['state'], string> = {
  ok: 'var(--ok)',
  probing: 'var(--accent)',
  failed: 'var(--bad)',
  skipped: 'var(--ink-4)',
  pending: 'var(--ink-4)',
};

export function ConnectOverlay({ session }: { session: SessionState }) {
  const candidates = session.candidates ?? [];
  const dots = candidates.slice(0, 6);

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center bg-[#171614]/50 p-6 backdrop-blur-[6px]">
      <div className="card anim-pop relative w-full max-w-[430px] overflow-hidden rounded-[20px] p-6 shadow-pop">
        <div className="flex items-start gap-3">
          <PlatformIcon platform={session.peer.platform} size="lg" />
          <div className="min-w-0 flex-1">
            <div className="eyebrow mb-1">建立加密会话</div>
            <h2 className="truncate font-serif text-[22px] font-medium leading-tight tracking-[-0.01em] text-ink">
              {session.peer.name}
            </h2>
            <div className="mt-0.5 truncate font-mono text-[10px] text-ink-4">{session.peer.code}</div>
          </div>
          <button
            onClick={() => void bridge.cancelConnect()}
            className="-mr-1 -mt-1 flex h-8 w-8 items-center justify-center rounded-lg text-ink-3 transition-colors hover:bg-inset hover:text-ink"
            aria-label="取消连接"
          >
            <X size={16} />
          </button>
        </div>

        <div className="relative mx-auto my-6 h-[132px] w-[132px]">
          <div className="absolute inset-0 rounded-full border border-line/80" />
          <div className="absolute inset-[17px] rounded-full border border-line/55" />
          <div className="absolute inset-[34px] rounded-full border border-line/35" />
          <div className="absolute inset-0 rounded-full opacity-70 [background:conic-gradient(from_0deg,transparent_0deg,color-mix(in_oklab,var(--accent)_26%,transparent)_54deg,transparent_96deg)] animate-[spin_2.8s_linear_infinite]" />
          <div className="absolute inset-[46px] rounded-full border border-accent/25" />
          <div
            className="absolute inset-[46px] rounded-full border border-accent/30"
            style={{ animation: 'radar-ring 2.4s ease-out infinite' }}
          />
          <div
            className="absolute inset-[46px] rounded-full border border-accent/20"
            style={{ animation: 'radar-ring 2.4s ease-out infinite', animationDelay: '1.2s' }}
          />
          <div className="absolute inset-0 flex items-center justify-center">
            <div className="flex h-11 w-11 items-center justify-center rounded-full border border-line bg-surface shadow-[0_4px_14px_rgba(31,30,29,0.1)]">
              <PlatformIcon platform={session.peer.platform} size="lg" tile={false} />
            </div>
          </div>
          {dots.map((c, i) => {
            const angle = -90 + i * (360 / Math.max(dots.length, 1));
            const rad = (angle * Math.PI) / 180;
            return (
              <span
                key={`${c.kind}-${i}`}
                className="absolute h-[7px] w-[7px] rounded-full"
                style={{
                  background: stateColor[c.state],
                  left: `calc(50% + ${Math.cos(rad) * 62}px)`,
                  top: `calc(50% + ${Math.sin(rad) * 62}px)`,
                  transform: 'translate(-50%, -50%)',
                  boxShadow:
                    c.state === 'probing'
                      ? `0 0 0 4px color-mix(in oklab, ${stateColor[c.state]} 16%, transparent)`
                      : undefined,
                  opacity: c.state === 'skipped' ? 0.35 : 1,
                }}
              />
            );
          })}
        </div>

        <div className="overflow-hidden rounded-[12px] border border-line/80 bg-surface-2/35">
          {(candidates.length ? candidates.slice(0, 5) : Array.from({ length: 3 })).map((c, i) => {
            const cand = c as CandidateState | undefined;
            const tone = cand ? routeTone(cand.kind) : null;
            return (
              <div
                key={cand ? `${cand.kind}-${i}` : i}
                className={cn(
                  'flex items-center gap-2.5 px-3 py-2.5',
                  i > 0 && 'border-t border-line/60',
                )}
              >
                {cand ? <CandidateIcon state={cand.state} /> : <Spinner size={12} />}
                <span className="w-[62px] shrink-0 text-[11px] font-medium text-ink-2">
                  {cand ? (ROUTE_META[cand.kind]?.label ?? cand.label) : '扫描'}
                </span>
                <span
                  className={cn(
                    'min-w-0 flex-1 truncate text-[9.5px] text-ink-4',
                    cand && routeShowsAddress(cand.kind) && 'font-mono',
                  )}
                >
                  {cand
                    ? routeShowsAddress(cand.kind)
                      ? cand.addr ?? '正在解析'
                      : routeModeNote(cand.kind)
                    : '等待候选地址'}
                </span>
                {cand?.rttMs != null && (
                  <span
                    className="tabular text-[10px] font-medium"
                    style={{ color: tone?.text ?? 'var(--ink-3)' }}
                  >
                    {cand.rttMs} ms
                  </span>
                )}
                {cand?.state === 'failed' && (
                  <span className="text-[9.5px] text-ink-4">不可达</span>
                )}
              </div>
            );
          })}
        </div>

        <div className="mt-4 flex items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-2 text-[10.5px] text-ink-3">
            <span className="relative flex h-1.5 w-1.5 shrink-0">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-accent opacity-60" />
              <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-accent" />
            </span>
            <span className="truncate">{stageText[session.phase]}</span>
          </div>
          <Button variant="ghost" size="sm" onClick={() => void bridge.cancelConnect()}>
            取消
          </Button>
        </div>

        <div className="mt-3 border-t border-line/60 pt-3 text-center text-[9.5px] text-ink-4">
          X25519 密钥协商 · 10 秒握手超时 · 失败自动换路
        </div>
      </div>
    </div>
  );
}
