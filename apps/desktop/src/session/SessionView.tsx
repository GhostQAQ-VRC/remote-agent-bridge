import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  ChevronDown,
  Clipboard,
  ClipboardCheck,
  Clock,
  Eye,
  Gauge,
  Keyboard,
  Lock,
  Maximize2,
  Minimize2,
  Minus,
  Monitor,
  MousePointer2,
  PhoneOff,
  X,
} from 'lucide-react';
import { useApp } from '../store/app';
import { bridge, isDesktop } from '../lib/bridge';
import {
  formatBitrate,
  formatTimer,
  routeModeNote,
  routeShowsAddress,
  routeTone,
} from '../lib/format';
import type { SessionState } from '../lib/types';
import { ROUTE_META } from '../lib/types';
import { CODE_TO_SCANCODE } from '../lib/scancodes';
import { useVideoStream } from '../lib/video';
import { Button, Kbd, PlatformIcon, Spinner, cn } from '../components/ui/primitives';
import { Menu, MenuItem, MenuLabel, Modal, ModalFooter, ModalHeader } from '../components/ui/overlays';
import { MockDesktop } from './MockDesktop';

function ToolButton({
  label,
  icon,
  active,
  danger,
  onClick,
}: {
  label: string;
  icon: React.ReactNode;
  active?: boolean;
  danger?: boolean;
  onClick?: () => void;
}) {
  return (
    <button
      title={label}
      onClick={onClick}
      className={cn(
        'flex h-9 w-9 items-center justify-center rounded-[9px] transition-colors',
        danger
          ? 'text-[#f0a596] hover:bg-[#b03a2c]/25 hover:text-[#ffc4b8]'
          : active
            ? 'bg-white/[0.13] text-white'
            : 'text-white/60 hover:bg-white/[0.08] hover:text-white',
      )}
    >
      {icon}
    </button>
  );
}

function Sparkline({ values, color }: { values: number[]; color: string }) {
  const data = values.length > 1 ? values : [0, 0];
  const max = Math.max(...data, 1);
  const min = Math.min(...data, 0);
  const span = max - min || 1;
  const pts = data
    .map((v, i) => `${(i / (data.length - 1)) * 100},${38 - ((v - min) / span) * 32}`)
    .join(' ');
  return (
    <svg viewBox="0 0 100 40" preserveAspectRatio="none" className="h-10 w-full">
      <defs>
        <linearGradient id="spark-fill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity="0.22" />
          <stop offset="100%" stopColor={color} stopOpacity="0" />
        </linearGradient>
      </defs>
      <polygon points={`0,40 ${pts} 100,40`} fill="url(#spark-fill)" />
      <polyline
        points={pts}
        fill="none"
        stroke={color}
        strokeWidth="1.4"
        vectorEffect="non-scaling-stroke"
        strokeLinejoin="round"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function SessionView({ session }: { session: SessionState }) {
  const pushToast = useApp((s) => s.pushToast);
  const identity = useApp((s) => s.snapshot?.identity);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const [statsOpen, setStatsOpen] = useState(false);
  const [confirmEnd, setConfirmEnd] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const [quality, setQuality] = useState('auto');
  const [now, setNow] = useState(Date.now());
  const [fpsHistory, setFpsHistory] = useState<number[]>([]);
  const [mockPointer, setMockPointer] = useState<{ x: number; y: number }>();
  const [revealRoute, setRevealRoute] = useState(false);
  const loopback =
    /^(127\.0\.0\.1|localhost|\[::1\]|::1)/.test(session.route?.addr ?? '') ||
    (!!identity && session.peer.code === identity.code);
  const [mouseMode, setMouseMode] = useState<'absolute' | 'relative'>(
    loopback ? 'relative' : 'absolute',
  );
  const [mouseLocked, setMouseLocked] = useState(false);
  const virtualPointer = useRef({ x: 0, y: 0 });

  const connected = session.phase === 'connected';
  const controlAllowed = session.controlAllowed !== false;
  const viewHintShown = useRef(false);
  const video = useVideoStream(canvasRef, isDesktop && connected);
  const display = session.displays.find((d) => d.id === session.displayId) ?? session.displays[0];
  const timer = session.startedAt ? now - session.startedAt : 0;

  useEffect(() => {
    const t = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(t);
  }, []);

  useEffect(() => {
    setMouseMode(loopback ? 'relative' : 'absolute');
  }, [loopback]);

  useEffect(() => {
    const onChange = () => setMouseLocked(document.pointerLockElement === stageRef.current);
    const onError = () => {
      setMouseMode('absolute');
      pushToast('warn', '浏览器拒绝了鼠标锁定，已切回绝对模式');
    };
    document.addEventListener('pointerlockchange', onChange);
    document.addEventListener('pointerlockerror', onError);
    return () => {
      document.removeEventListener('pointerlockchange', onChange);
      document.removeEventListener('pointerlockerror', onError);
    };
  }, [pushToast]);

  useEffect(() => {
    if (session.stats?.fps != null) {
      setFpsHistory((h) => [...h.slice(-39), session.stats!.fps]);
    }
  }, [session.stats?.frames, session.stats?.fps]);

  useEffect(() => {
    return () => {
      void bridge.setFullscreen(false);
    };
  }, []);

  const toggleFullscreen = useCallback(async () => {
    const next = !fullscreen;
    setFullscreen(next);
    try {
      await bridge.setFullscreen(next);
    } catch {
      /* ignore */
    }
  }, [fullscreen]);

  const endSession = async () => {
    await bridge.setFullscreen(false);
    await bridge.disconnect();
    setConfirmEnd(false);
  };

  /* ---------------- pointer ---------------- */
  const pending = useRef<{ x: number; y: number; buttons: number; wheel: number } | null>(null);
  const rafId = useRef(0);

  const flush = useCallback(() => {
    rafId.current = 0;
    const p = pending.current;
    pending.current = null;
    if (!p) return;
    bridge.sendPointer({ ...p, displayId: session.displayId });
  }, [session.displayId]);

  const queue = (x: number, y: number, buttons: number, wheel = 0) => {
    const prev = pending.current;
    pending.current = { x, y, buttons, wheel: (prev?.wheel ?? 0) + wheel };
    if (!rafId.current) rafId.current = requestAnimationFrame(flush);
  };

  const rectToRemote = (e: React.PointerEvent | React.WheelEvent) => {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) return null;
    const w = isDesktop ? canvas.width : 1920;
    const h = isDesktop ? canvas.height : 1080;
    const x = ((e.clientX - rect.left) / rect.width) * w;
    const y = ((e.clientY - rect.top) / rect.height) * h;
    if (x < 0 || y < 0 || x > w || y > h) return null;
    return { x: Math.round(x), y: Math.round(y), w, h };
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!connected || session.viewOnly) return;
    if (mouseMode === 'relative') {
      if (!mouseLocked) {
        // Do not inject absolute motion before the pointer is locked. On a
        // loopback session that would move the same physical cursor and
        // immediately push it out of the window.
        return;
      }
      const canvas = canvasRef.current;
      if (!canvas) return;
      const rect = canvas.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      virtualPointer.current.x = Math.max(
        0,
        Math.min(canvas.width, virtualPointer.current.x + e.movementX * (canvas.width / rect.width)),
      );
      virtualPointer.current.y = Math.max(
        0,
        Math.min(canvas.height, virtualPointer.current.y + e.movementY * (canvas.height / rect.height)),
      );
      const x = Math.round(virtualPointer.current.x);
      const y = Math.round(virtualPointer.current.y);
      if (!isDesktop) setMockPointer({ x, y });
      queue(x, y, e.buttons);
      return;
    }
    const r = rectToRemote(e);
    if (!r) return;
    if (!isDesktop) setMockPointer({ x: r.x, y: r.y });
    queue(r.x, r.y, e.buttons);
  };

  const onPointerDown = (e: React.PointerEvent) => {
    if (!connected) return;
    if (session.viewOnly) {
      if (!viewHintShown.current) {
        viewHintShown.current = true;
        pushToast(
          'info',
          controlAllowed
            ? '当前已暂停远程输入，点击工具栏「控制中」即可恢复'
            : '主机仅允许查看，可在顶部「重新请求控制」',
        );
      }
      return;
    }
    const r = rectToRemote(e);
    if (!r) return;
    pending.current = null;
    if (rafId.current) cancelAnimationFrame(rafId.current);
    rafId.current = 0;
    if (mouseMode === 'relative') {
      virtualPointer.current = { x: r.x, y: r.y };
      if (!mouseLocked) {
        const stage = stageRef.current;
        if (stage && typeof stage.requestPointerLock === 'function') {
          try {
            void stage.requestPointerLock();
          } catch {
            pushToast('warn', '鼠标锁定失败，已切回绝对模式');
            setMouseMode('absolute');
          }
        }
      }
      if (!isDesktop) setMockPointer({ x: r.x, y: r.y });
      bridge.sendPointer({ x: r.x, y: r.y, buttons: e.buttons, wheel: 0, displayId: session.displayId });
      return;
    }
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      /* pointer capture is best-effort */
    }
    if (!isDesktop) setMockPointer({ x: r.x, y: r.y });
    bridge.sendPointer({ x: r.x, y: r.y, buttons: e.buttons, wheel: 0, displayId: session.displayId });
  };

  const onPointerUp = (e: React.PointerEvent) => {
    if (!connected || session.viewOnly) return;
    if (mouseMode === 'relative') {
      const x = Math.round(virtualPointer.current.x);
      const y = Math.round(virtualPointer.current.y);
      bridge.sendPointer({ x, y, buttons: 0, wheel: 0, displayId: session.displayId });
      return;
    }
    const r = rectToRemote(e);
    if (!r) return;
    if (!isDesktop) setMockPointer({ x: r.x, y: r.y });
    bridge.sendPointer({ x: r.x, y: r.y, buttons: e.buttons, wheel: 0, displayId: session.displayId });
  };

  const onWheel = (e: React.WheelEvent) => {
    if (!connected || session.viewOnly) return;
    const r = rectToRemote(e);
    if (!r) return;
    if (mouseMode === 'relative') {
      queue(
        Math.round(virtualPointer.current.x),
        Math.round(virtualPointer.current.y),
        e.buttons,
        e.deltaY > 0 ? -120 : 120,
      );
      return;
    }
    queue(r.x, r.y, e.buttons, e.deltaY > 0 ? -120 : 120);
  };

  /* ---------------- keyboard ---------------- */
  useEffect(() => {
    if (!connected || session.viewOnly || confirmEnd) return;
    const pressed = new Map<string, { code: number; extended?: boolean }>();

    const down = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
      if (e.code === 'F11') {
        e.preventDefault();
        void toggleFullscreen();
        return;
      }
      if (e.ctrlKey && e.shiftKey && e.code === 'KeyD') {
        e.preventDefault();
        setConfirmEnd(true);
        return;
      }
      const map = CODE_TO_SCANCODE[e.code];
      if (!map) return;
      e.preventDefault();
      e.stopPropagation();
      pressed.set(e.code, map);
      bridge.sendKey({ down: true, scancode: map.code, extended: map.extended });
    };

    const up = (e: KeyboardEvent) => {
      const map = CODE_TO_SCANCODE[e.code];
      if (!map) return;
      if (!pressed.has(e.code)) return;
      e.preventDefault();
      e.stopPropagation();
      pressed.delete(e.code);
      bridge.sendKey({ down: false, scancode: map.code, extended: map.extended });
    };

    const releaseAll = () => {
      for (const [, map] of pressed) {
        bridge.sendKey({ down: false, scancode: map.code, extended: map.extended });
      }
      pressed.clear();
    };

    window.addEventListener('keydown', down, true);
    window.addEventListener('keyup', up, true);
    window.addEventListener('blur', releaseAll);
    return () => {
      releaseAll();
      window.removeEventListener('keydown', down, true);
      window.removeEventListener('keyup', up, true);
      window.removeEventListener('blur', releaseAll);
    };
  }, [connected, session.viewOnly, confirmEnd, toggleFullscreen]);

  const routeToneVals = session.route ? routeTone(session.route.kind) : null;
  const qualityLabel =
    quality === 'high' ? '高清' : quality === 'balanced' ? '均衡' : quality === 'low' ? '流畅' : '自动';

  const stage = useMemo(() => {
    if (isDesktop) return null;
    return (
      <MockDesktop
        pointer={mockPointer}
        peerName={session.peer.name}
        platform={session.peer.platform}
        canvasRef={canvasRef}
      />
    );
  }, [session.peer.name, session.peer.platform, mockPointer]);

  return (
    <div className="fixed inset-0 z-[55] overflow-hidden bg-[#111110] text-white">
      {/* ambient background */}
      <div className="pointer-events-none absolute inset-0 [background:radial-gradient(1100px_600px_at_50%_-8%,rgba(217,119,87,0.10),transparent_62%),radial-gradient(900px_520px_at_88%_112%,rgba(88,108,168,0.12),transparent_60%)]" />

      {/* stage */}
      <div
        ref={stageRef}
        className="absolute inset-0 flex items-center justify-center px-10 pb-[92px] pt-[86px]"
        onPointerMove={onPointerMove}
        onPointerDown={onPointerDown}
        onPointerUp={onPointerUp}
        onWheel={onWheel}
        onContextMenu={(e) => e.preventDefault()}
      >
        {stage ?? (
          <div className="relative flex h-full w-full items-center justify-center">
            <canvas
              ref={canvasRef}
              className="max-h-full max-w-full rounded-[4px] bg-black shadow-[0_40px_120px_-30px_rgba(0,0,0,0.9)] ring-1 ring-white/10"
            />
            {video.status !== 'live' && video.status !== 'error' && (
              <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-3">
                <Spinner size={18} className="text-accent" />
                <div className="text-[11.5px] text-white/50">
                  {video.status === 'connecting' ? '正在接收远程画面…' : '等待首帧…'}
                </div>
              </div>
            )}
            {video.status === 'error' && (
              <div className="absolute inset-0 flex items-center justify-center">
                <div className="max-w-[360px] rounded-[14px] border border-white/10 bg-[#23211e]/95 p-5 text-center shadow-2xl">
                  <AlertTriangle size={20} className="mx-auto mb-2 text-[#e0a35c]" />
                  <div className="text-[13px] font-medium text-white">无法解码远程画面</div>
                  <div className="mt-1.5 text-[11px] leading-relaxed text-white/55">
                    {video.error ?? '媒体通道未就绪'}
                  </div>
                  <div className="mt-3 text-[10px] text-white/35">
                    控制通道仍保持连接，可结束会话后重新连接
                  </div>
                </div>
              </div>
            )}
          </div>
        )}
      </div>

      {/* top bar */}
      <div className="pointer-events-none absolute inset-x-0 top-0 z-30 flex items-start justify-between gap-3 p-4">
        <div
          data-tauri-drag-region
          className="dark-chrome pointer-events-auto flex h-[54px] items-center gap-3 rounded-[14px] pl-3 pr-4"
        >
          <PlatformIcon platform={session.peer.platform} size="md" />
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <span className="max-w-[190px] truncate text-[13px] font-medium text-white/92">
                {session.peer.name}
              </span>
              {session.viewOnly && (
                <span className="rounded-full bg-white/10 px-1.5 py-px text-[9px] font-medium text-white/60">
                  仅查看
                </span>
              )}
            </div>
            <div className="mt-0.5 flex items-center gap-1.5 text-[10px] text-white/45">
              {session.route && routeToneVals && (
                <>
                  <span
                    className="h-[5px] w-[5px] rounded-full"
                    style={{ background: routeToneVals.dot }}
                  />
                  <span style={{ color: routeToneVals.dot }}>
                    {ROUTE_META[session.route.kind]?.label ?? session.route.label}
                  </span>
                  {routeShowsAddress(session.route.kind) && (
                    <>
                      <span className="text-white/25">·</span>
                      <span className="max-w-[160px] truncate font-mono text-[9.5px]">
                        {session.route.addr}
                      </span>
                    </>
                  )}
                </>
              )}
              {!session.route && <span>正在建立路径…</span>}
            </div>
          </div>
          <div className="mx-1 h-6 w-px bg-white/10" />
          <div className="flex items-center gap-1.5 text-[11px] tabular text-white/70">
            <Clock size={12} className="text-white/40" />
            {formatTimer(timer)}
          </div>
          <div className="ml-1 flex items-center gap-1 rounded-full bg-white/[0.07] px-2 py-1 text-[10px] tabular text-white/65">
            <span
              className={cn(
                'h-[5px] w-[5px] rounded-full',
                (session.stats?.rttMs ?? 999) < 40
                  ? 'bg-[#6fbb95]'
                  : (session.stats?.rttMs ?? 999) < 120
                    ? 'bg-[#d6a84f]'
                    : 'bg-[#e08274]',
              )}
            />
            {session.stats?.rttMs ?? Math.round(session.route?.rttMs ?? 0)} ms
          </div>
        </div>

        <div className="dark-chrome pointer-events-auto flex h-[54px] items-center gap-1 rounded-[14px] px-2">
          <span className="mr-1 hidden items-center gap-1.5 px-1.5 text-[10px] text-white/50 lg:flex">
            <Lock size={11} className="text-[#8fce9f]" />
            端到端加密
          </span>
          <button
            onClick={() => bridge.windowControl('minimize')}
            className="chrome-btn flex h-8 w-8 items-center justify-center rounded-[8px]"
            title="最小化"
          >
            <Minus size={14} />
          </button>
          <button
            onClick={() => setConfirmEnd(true)}
            className="chrome-btn flex h-8 w-8 items-center justify-center rounded-[8px] hover:!bg-[#b03a2c]/70 hover:!text-white"
            title="结束会话"
          >
            <X size={15} />
          </button>
        </div>
      </div>

      {/* view-only banner */}
      {session.viewOnly && (
        <div className="pointer-events-none absolute inset-x-0 top-[78px] z-20 flex justify-center px-4">
          <div className="dark-chrome pointer-events-auto flex items-center gap-2.5 rounded-full py-1.5 pl-3.5 pr-1.5 text-[11px]">
            <Eye size={12} className="text-white/50" />
            <span className="text-white/70">
              {controlAllowed ? '你已暂停远程输入' : '主机仅允许查看'}
            </span>
            <button
              onClick={() => {
                if (controlAllowed) {
                  void bridge.setViewOnly(false);
                  pushToast('info', '已恢复远程控制');
                } else {
                  pushToast('info', '正在重新连接并请求控制…');
                  void bridge.requestControl().catch((err) => {
                    pushToast('error', String(err));
                  });
                }
              }}
              className="rounded-full bg-white/10 px-2.5 py-1 font-medium text-white/90 transition-colors hover:bg-white/15"
            >
              {controlAllowed ? '恢复控制' : '重新请求控制'}
            </button>
          </div>
        </div>
      )}

      {!session.viewOnly && mouseMode === 'relative' && (
        <div className="pointer-events-none absolute inset-x-0 top-[78px] z-20 flex justify-center px-4">
          <div className="dark-chrome flex items-center gap-2 rounded-full px-3 py-1.5 text-[10.5px] text-white/65">
            <MousePointer2 size={11} className="text-white/45" />
            {mouseLocked ? '鼠标已锁定 · 按 Esc 释放' : '本机/相对鼠标：点击画面锁定指针'}
          </div>
        </div>
      )}

      {/* bottom toolbar */}
      <div className="pointer-events-none absolute inset-x-0 bottom-0 z-30 flex justify-center p-5">
        <div className="dark-chrome pointer-events-auto flex items-center gap-0.5 rounded-[16px] p-1.5">
          <button
            title={
              session.viewOnly
                ? controlAllowed
                  ? '恢复远程控制'
                  : '主机仅允许查看 · 重新请求控制'
                : '正在控制 · 点击暂停远程输入'
            }
            onClick={() => {
              if (session.viewOnly) {
                if (controlAllowed) {
                  void bridge.setViewOnly(false);
                  pushToast('info', '已恢复远程控制');
                } else {
                  pushToast('info', '正在重新连接并请求控制…');
                  void bridge.requestControl().catch((err) => {
                    pushToast('error', String(err));
                  });
                }
              } else {
                void bridge.setViewOnly(true);
                pushToast('info', '已暂停远程输入，画面保持可见');
              }
            }}
            className={cn(
              'flex h-9 items-center gap-1.5 rounded-[9px] px-2.5 text-[11px] font-medium transition-colors',
              session.viewOnly
                ? 'bg-white/[0.06] text-white/60 hover:bg-white/[0.1] hover:text-white'
                : 'bg-[#6fbb95]/15 text-[#a5dcc0] hover:bg-[#6fbb95]/20',
            )}
          >
            {session.viewOnly ? <Eye size={15} /> : <MousePointer2 size={15} />}
            <span>{session.viewOnly ? '仅查看' : '控制中'}</span>
          </button>
          <ToolButton
            label={
              mouseMode === 'relative'
                ? mouseLocked ? '鼠标模式：相对（已锁定）' : '鼠标模式：相对（点击锁定）'
                : '鼠标模式：绝对（点击切换相对）'
            }
            icon={<MousePointer2 size={16} />}
            active={mouseMode === 'relative'}
            onClick={() => {
              if (mouseLocked) document.exitPointerLock();
              const next = mouseMode === 'relative' ? 'absolute' : 'relative';
              setMouseMode(next);
              pushToast(
                'info',
                next === 'relative' ? '已切换相对鼠标，点击画面锁定指针' : '已切换绝对鼠标',
              );
            }}
          />
          <Menu
            align="start"
            width={230}
            trigger={({ toggle }) => (
              <button
                title="快捷键"
                onClick={toggle}
                className="flex h-9 w-9 items-center justify-center rounded-[9px] text-white/60 transition-colors hover:bg-white/[0.08] hover:text-white"
              >
                <Keyboard size={16} />
              </button>
            )}
          >
            {() => (
              <>
                <MenuLabel>快捷键</MenuLabel>
                <MenuItem label="切换全屏" hint={<Kbd>F11</Kbd>} disabled />
                <MenuItem label="结束会话" hint={<span className="font-mono text-[10px]">Ctrl ⇧ D</span>} disabled />
                <MenuItem label="关闭面板" hint={<Kbd>Esc</Kbd>} disabled />
                <div className="mx-2 my-1 h-px bg-line/70" />
                <div className="px-2.5 pb-2 text-[10px] leading-relaxed text-ink-4">
                  Ctrl+Alt+Del 由系统保留，无法通过远程注入发送。
                </div>
              </>
            )}
          </Menu>
          <ToolButton
            label={session.clipboard ? '剪贴板同步已开启' : '开启剪贴板同步'}
            icon={session.clipboard ? <ClipboardCheck size={16} /> : <Clipboard size={16} />}
            active={session.clipboard}
            onClick={() => {
              const next = !session.clipboard;
              void bridge.setClipboardSync(next);
              pushToast('info', next ? '剪贴板同步已开启' : '剪贴板同步已关闭');
            }}
          />
          <Menu
            align="start"
            width={220}
            trigger={({ toggle }) => (
              <button
                title="显示器"
                onClick={toggle}
                className="flex h-9 items-center justify-center gap-1 rounded-[9px] px-2.5 text-white/60 transition-colors hover:bg-white/[0.08] hover:text-white"
              >
                <Monitor size={16} />
                {session.displays.length > 1 && <ChevronDown size={11} className="opacity-60" />}
              </button>
            )}
          >
            {(close) => (
              <>
                <MenuLabel>显示器</MenuLabel>
                {session.displays.map((d) => (
                  <MenuItem
                    key={d.id}
                    icon={<Monitor size={13} />}
                    label={d.name || `显示器 ${d.id + 1}`}
                    hint={`${d.w}×${d.h}`}
                    active={d.id === session.displayId}
                    onClick={() => {
                      void bridge.selectDisplay(d.id);
                      close();
                    }}
                  />
                ))}
                {session.displays.length === 0 && (
                  <div className="px-2.5 py-2 text-[11px] text-ink-4">未获取到显示器列表</div>
                )}
              </>
            )}
          </Menu>
          <Menu
            align="start"
            width={210}
            trigger={({ toggle }) => (
              <button
                title="画质"
                onClick={toggle}
                className="flex h-9 items-center justify-center gap-1.5 rounded-[9px] px-2.5 text-[11px] font-medium text-white/60 transition-colors hover:bg-white/[0.08] hover:text-white"
              >
                <Gauge size={16} />
                {qualityLabel}
              </button>
            )}
          >
            {(close) => (
              <>
                <MenuLabel>画质</MenuLabel>
                {[
                  ['auto', '自动', '根据延迟与丢包调整'],
                  ['high', '高清', '最高 8 Mbps'],
                  ['balanced', '均衡', '最高 4 Mbps'],
                  ['low', '流畅', '最高 1.5 Mbps'],
                ].map(([k, label, hint]) => (
                  <MenuItem
                    key={k}
                    label={label}
                    hint={hint}
                    active={quality === k}
                    onClick={() => {
                      setQuality(k);
                      void bridge.setQuality(k);
                      close();
                    }}
                  />
                ))}
              </>
            )}
          </Menu>
          <ToolButton
            label="连接详情"
            icon={<Activity size={16} />}
            active={statsOpen}
            onClick={() => setStatsOpen((v) => !v)}
          />
          <ToolButton
            label={fullscreen ? '退出全屏' : '全屏'}
            icon={fullscreen ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
            active={fullscreen}
            onClick={() => void toggleFullscreen()}
          />
          <div className="mx-1 h-5 w-px bg-white/10" />
          <ToolButton
            label="结束会话"
            danger
            icon={<PhoneOff size={16} />}
            onClick={() => setConfirmEnd(true)}
          />
        </div>
      </div>

      {/* stats panel */}
      {statsOpen && (
        <aside className="dark-chrome anim-slide-left absolute right-4 top-[78px] z-30 w-[310px] rounded-[14px] p-4">
          <div className="flex items-center justify-between">
            <div>
              <div className="text-[9px] font-semibold uppercase tracking-[0.14em] text-white/35">
                连接详情
              </div>
              <div className="mt-0.5 text-[13px] font-medium text-white/90">{session.peer.name}</div>
            </div>
            <button
              onClick={() => setStatsOpen(false)}
              className="flex h-7 w-7 items-center justify-center rounded-[7px] text-white/40 hover:bg-white/[0.08] hover:text-white"
            >
              <X size={14} />
            </button>
          </div>

          {session.route && (
            <div className="mt-3 rounded-[10px] border border-white/10 bg-white/[0.04] px-3 py-2.5">
              <div className="flex items-center gap-1.5 text-[11px] font-medium text-white/80">
                <span className="h-[6px] w-[6px] rounded-full" style={{ background: routeToneVals?.dot }} />
                {ROUTE_META[session.route.kind]?.label ?? session.route.label}
                <span className="text-white/25">·</span>
                <span className="truncate">
                  {routeShowsAddress(session.route.kind)
                    ? session.route.addr
                    : routeModeNote(session.route.kind)}
                </span>
                {!routeShowsAddress(session.route.kind) && (
                  <button
                    onClick={() => setRevealRoute((v) => !v)}
                    className="ml-auto shrink-0 text-[9px] font-normal text-white/30 transition-colors hover:text-white/70"
                  >
                    {revealRoute ? '隐藏地址' : '显示地址'}
                  </button>
                )}
              </div>
              {revealRoute && !routeShowsAddress(session.route.kind) && (
                <div className="mt-1 truncate font-mono text-[9px] text-white/35">
                  {session.route.addr}
                </div>
              )}
              <div className="mt-1 text-[9.5px] text-white/40">
                {display ? `${display.name} · ${display.w}×${display.h}${display.scale !== 1 ? ` · ${display.scale}x` : ''}` : '显示器信息同步中'}
              </div>
            </div>
          )}

          <div className="mt-3 rounded-[10px] border border-white/10 bg-white/[0.03] px-3 pt-2">
            <div className="flex items-center justify-between text-[9.5px] text-white/40">
              <span>帧率 · 最近 40 秒</span>
              <span className="tabular text-white/70">{session.stats?.fps ?? 0} fps</span>
            </div>
            <Sparkline values={fpsHistory} color="#d97757" />
          </div>

          <div className="mt-3 grid grid-cols-2 gap-2">
            {[
              [
                '编码',
                session.stats
                  ? `${session.stats.codec}${session.stats.encoder === 'gpu' ? ' · GPU' : session.stats.encoder === 'cpu' ? ' · CPU' : ''}`
                  : 'H.264',
              ],
              ['分辨率', session.stats ? `${session.stats.width}×${session.stats.height}` : '—'],
              ['码率', session.stats ? formatBitrate(session.stats.kbps) : '—'],
              ['延迟', `${session.stats?.rttMs ?? session.route?.rttMs ?? 0} ms`],
              ['已接收帧', `${session.stats?.frames ?? 0}`],
              ['会话时长', formatTimer(timer)],
            ].map(([k, v]) => (
              <div key={k} className="rounded-[8px] bg-white/[0.035] px-2.5 py-2">
                <div className="text-[9px] text-white/35">{k}</div>
                <div className="mt-0.5 truncate font-mono text-[10.5px] tabular text-white/75">{v}</div>
              </div>
            ))}
          </div>

          <div className="mt-3 flex items-center gap-2 border-t border-white/10 pt-3 text-[9.5px] leading-relaxed text-white/40">
            <Lock size={11} className="shrink-0 text-[#8fce9f]" />
            X25519 握手 · XSalsa20-Poly1305 帧加密 · 密钥仅存于两端
          </div>
        </aside>
      )}

      <Modal open={confirmEnd} onClose={() => setConfirmEnd(false)} width={400}>
        <ModalHeader
          eyebrow="结束会话"
          title="断开远程连接？"
          description={`与 ${session.peer.name} 的会话将结束，远程屏幕会立即停止。`}
          icon={<PhoneOff size={18} />}
          tone="bad"
          onClose={() => setConfirmEnd(false)}
        />
        <div className="mt-4 grid grid-cols-3 gap-2 rounded-[10px] border border-line bg-inset/50 px-3 py-2.5 text-center">
          <div>
            <div className="text-[9px] text-ink-4">时长</div>
            <div className="mt-0.5 font-mono text-[11px] text-ink-2">{formatTimer(timer)}</div>
          </div>
          <div>
            <div className="text-[9px] text-ink-4">路径</div>
            <div className="mt-0.5 text-[11px] text-ink-2">
              {session.route ? (ROUTE_META[session.route.kind]?.label ?? session.route.label) : '—'}
            </div>
          </div>
          <div>
            <div className="text-[9px] text-ink-4">已收帧</div>
            <div className="mt-0.5 font-mono text-[11px] text-ink-2">{session.stats?.frames ?? 0}</div>
          </div>
        </div>
        <ModalFooter>
          <Button variant="ghost" onClick={() => setConfirmEnd(false)}>
            继续会话
          </Button>
          <Button variant="danger" icon={<PhoneOff size={13} />} onClick={() => void endSession()}>
            结束会话
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  );
}
