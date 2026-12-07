import { useEffect, useMemo, useState } from 'react';
import {
  Check,
  Eye,
  EyeOff,
  KeyRound,
  MonitorPlay,
  MousePointer2,
  ShieldCheck,
  ShieldX,
  X,
} from 'lucide-react';
import { useApp } from '../store/app';
import { bridge } from '../lib/bridge';
import { PLATFORM_LABEL } from '../lib/types';
import {
  Button,
  PlatformIcon,
  StatusDot,
  cn,
} from '../components/ui/primitives';
import { Modal, ModalFooter, ModalHeader } from '../components/ui/overlays';
import { SafetyCode } from './SafetyCode';
import { formatTimer, routeModeNote } from '../lib/format';

export function PasswordDialog() {
  const prompt = useApp((s) => s.passwordPrompt);
  const pushToast = useApp((s) => s.pushToast);
  const [pw, setPw] = useState('');
  const [show, setShow] = useState(false);
  const [remember, setRemember] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | undefined>();

  useEffect(() => {
    setError(prompt?.error);
    if (prompt?.error) setSubmitting(false);
  }, [prompt?.error, prompt?.attemptsLeft]);

  // The dialog component stays mounted between sessions; reset local state when a
  // new handshake (new SAS) asks for a password, otherwise a stale "submitting"
  // flag leaves the Connect button disabled.
  useEffect(() => {
    setPw('');
    setShow(false);
    setRemember(true);
    setSubmitting(false);
    setError(prompt?.error);
  }, [prompt?.peer.code, prompt?.sas]);

  if (!prompt) return null;

  const cancel = () => {
    void bridge.cancelConnect();
    setPw('');
    setError(undefined);
    setSubmitting(false);
  };

  const submit = async () => {
    if (!pw.trim()) {
      setError('请输入密码');
      return;
    }
    setSubmitting(true);
    setError(undefined);
    try {
      await bridge.submitPassword(pw, remember);
      setPw('');
    } catch (e) {
      setError(String(e));
      setSubmitting(false);
    }
  };

  return (
    <Modal open onClose={cancel} width={450}>
      <ModalHeader
        eyebrow="需要验证"
        title={`连接到 ${prompt.peer.name}`}
        description="输入对方设置的连接密码。密码在加密通道内传输。"
        icon={<KeyRound size={18} />}
        onClose={cancel}
      />

      <div className="mt-5 flex items-center gap-3 rounded-[12px] border border-line/80 bg-surface-2/45 px-3 py-2.5">
        <PlatformIcon platform={prompt.peer.platform} size="sm" />
        <div className="min-w-0 flex-1">
          <div className="text-[12px] font-medium text-ink">{prompt.peer.name}</div>
          <div className="font-mono text-[9.5px] text-ink-4">{prompt.peer.code}</div>
        </div>
        <span className="text-[10px] text-ink-4">{PLATFORM_LABEL[prompt.peer.platform]}</span>
      </div>

      {prompt.sas && (
        <div className="mt-3 rounded-[12px] border border-line/80 bg-inset/40 px-3 py-3">
          <div className="mb-2 text-center text-[10px] font-medium tracking-wide text-ink-3">
            首次连接 · 请与对方屏幕核对安全码
          </div>
          <SafetyCode code={prompt.sas} size="sm" />
        </div>
      )}

      <div className="mt-4">
        <label className="eyebrow mb-1.5 block">连接密码</label>
        <div className="relative">
          <input
            autoFocus
            type={show ? 'text' : 'password'}
            value={pw}
            onChange={(e) => {
              setPw(e.target.value);
              setError(undefined);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') void submit();
            }}
            placeholder="输入密码"
            className="h-10 w-full rounded-[9px] border border-line bg-surface px-3 pr-9 text-[13px] outline-none transition-all placeholder:text-ink-4 focus:border-accent/50 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--accent)_10%,transparent)]"
          />
          <button
            onClick={() => setShow((v) => !v)}
            className="absolute right-2.5 top-1/2 -translate-y-1/2 text-ink-4 hover:text-ink-2"
            aria-label="显示密码"
          >
            {show ? <EyeOff size={13} /> : <Eye size={13} />}
          </button>
        </div>
        <button
          onClick={() => setRemember((v) => !v)}
          className="mt-2.5 flex items-center gap-2 text-[11px] text-ink-3 transition-colors hover:text-ink-2"
        >
          <span
            className={cn(
              'flex h-[15px] w-[15px] items-center justify-center rounded-[4px] border transition-colors',
              remember ? 'border-accent bg-accent text-white' : 'border-line-2 bg-surface',
            )}
          >
            {remember && <Check size={10} strokeWidth={3} />}
          </span>
          安全码一致时，信任此设备
        </button>
        {error && <div className="mt-2 text-[11px] text-bad">{error}</div>}
        {(prompt.attemptsLeft ?? 5) < 5 && (
          <div className="mt-2 text-[10.5px] text-warn">
            还可尝试 {prompt.attemptsLeft ?? 0} 次，连续失败会锁定该来源 10 分钟
          </div>
        )}
      </div>

      <ModalFooter>
        <Button variant="ghost" onClick={cancel}>
          取消
        </Button>
        <Button variant="primary" loading={submitting} onClick={() => void submit()}>
          连接
        </Button>
      </ModalFooter>
    </Modal>
  );
}

export function HostAuthDialog() {
  const request = useApp((s) => s.hostAuth);
  const clear = useApp((s) => s.clearHostAuth);
  const pushToast = useApp((s) => s.pushToast);
  const [permission, setPermission] = useState<'control' | 'view'>('control');
  const [seconds, setSeconds] = useState(60);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!request) return;
    setPermission(request.permission);
    setSeconds(60);
    setBusy(false);
    const t = window.setInterval(() => {
      setSeconds((v) => {
        if (v <= 1) {
          window.clearInterval(t);
          void bridge.respondHostAuth(request.id, false, 'view');
          clear();
          pushToast('info', '请求已超时，已自动拒绝');
          return 0;
        }
        return v - 1;
      });
    }, 1000);
    return () => window.clearInterval(t);
  }, [request?.id]);

  if (!request) return null;

  const respond = async (approve: boolean) => {
    setBusy(true);
    try {
      await bridge.respondHostAuth(request.id, approve, permission);
      if (approve) {
        pushToast('ok', `已允许 ${request.peer.name} ${permission === 'control' ? '控制' : '查看'}`);
      } else {
        pushToast('info', '已拒绝连接请求');
      }
      clear();
    } catch (e) {
      pushToast('error', String(e));
      setBusy(false);
    }
  };

  return (
    <Modal open onClose={() => void respond(false)} width={450} dismissable={false}>
      <ModalHeader
        eyebrow="远程请求"
        title="允许远程连接？"
        description={`${request.peer.name} · ${PLATFORM_LABEL[request.peer.platform]} · 端到端加密`}
        icon={<MonitorPlay size={18} />}
        onClose={() => void respond(false)}
      />

      <div className="mt-4 flex items-center gap-3 rounded-[12px] border border-line/80 bg-surface-2/45 px-3 py-2.5">
        <PlatformIcon platform={request.peer.platform} size="md" />
        <div className="min-w-0 flex-1">
          <div className="text-[12px] font-medium text-ink">{request.peer.name}</div>
          <div className="font-mono text-[9.5px] text-ink-4">{request.peer.code}</div>
        </div>
        <div className="flex items-center gap-1.5 rounded-full border border-warn/20 bg-warn-soft px-2 py-0.5 text-[9.5px] font-medium text-warn">
          <StatusDot tone="warn" size={4} />
          {seconds} 秒后自动拒绝
        </div>
      </div>

      <div className="mt-3 rounded-[12px] border border-line/80 bg-inset/40 px-3 py-3">
        <div className="mb-2 text-center text-[10px] font-medium tracking-wide text-ink-3">
          安全码 · 请与对方屏幕核对一致
        </div>
        <SafetyCode code={request.sas} size="sm" />
      </div>

      <div className="mt-3 grid grid-cols-2 gap-2">
        <button
          onClick={() => setPermission('view')}
          className={cn(
            'rounded-[11px] border p-3 text-left transition-all',
            permission === 'view'
              ? 'border-accent/60 bg-accent-soft/30 shadow-[0_0_0_1px_color-mix(in_oklab,var(--accent)_50%,transparent)]'
              : 'border-line hover:border-line-2',
          )}
        >
          <div className="flex items-center gap-1.5 text-[12px] font-medium text-ink">
            <Eye size={14} className={permission === 'view' ? 'text-accent' : 'text-ink-3'} />
            仅查看
          </div>
          <p className="mt-1 text-[10px] leading-relaxed text-ink-3">共享屏幕，不接收键盘与鼠标</p>
        </button>
        <button
          onClick={() => setPermission('control')}
          className={cn(
            'rounded-[11px] border p-3 text-left transition-all',
            permission === 'control'
              ? 'border-accent/60 bg-accent-soft/30 shadow-[0_0_0_1px_color-mix(in_oklab,var(--accent)_50%,transparent)]'
              : 'border-line hover:border-line-2',
          )}
        >
          <div className="flex items-center gap-1.5 text-[12px] font-medium text-ink">
            <MousePointer2 size={14} className={permission === 'control' ? 'text-accent' : 'text-ink-3'} />
            允许控制
          </div>
          <p className="mt-1 text-[10px] leading-relaxed text-ink-3">可以移动鼠标、输入键盘</p>
        </button>
      </div>

      <div className="mt-3 flex items-start gap-2 rounded-[9px] bg-inset/60 px-3 py-2.5 text-[10px] leading-relaxed text-ink-3">
        <ShieldCheck size={11} className="mt-0.5 shrink-0 text-ok" />
        会话全程端到端加密。你可以在任何时候断开或阻止远程输入。
      </div>

      <ModalFooter>
        <Button variant="danger" icon={<ShieldX size={13} />} loading={busy} onClick={() => void respond(false)}>
          拒绝
        </Button>
        <Button variant="primary" loading={busy} onClick={() => void respond(true)}>
          允许{permission === 'control' ? '控制' : '查看'}
        </Button>
      </ModalFooter>
    </Modal>
  );
}

export function IncomingBanner() {
  const session = useApp((s) => s.snapshot?.session);
  const pushToast = useApp((s) => s.pushToast);
  const [now, setNow] = useState(Date.now());
  const [confirm, setConfirm] = useState(false);

  useEffect(() => {
    const t = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(t);
  }, []);

  const active = useMemo(
    () => session && session.direction === 'incoming' && session.phase === 'connected',
    [session],
  );

  if (!active || !session) return null;

  return (
    <>
      <div className="fixed bottom-6 right-6 z-[58] w-[340px]">
        <div className="card anim-fade-up overflow-hidden rounded-[14px] border-warn/30 shadow-pop">
          <div className="flex items-center gap-2 border-b border-line/70 bg-warn-soft/60 px-3.5 py-2">
            <StatusDot tone="warn" pulse size={6} />
            <span className="text-[10px] font-semibold uppercase tracking-[0.1em] text-warn">
              远程控制中
            </span>
            <span className="ml-auto font-mono text-[10px] text-ink-3">
              {session.startedAt ? formatTimer(now - session.startedAt) : '00:00'}
            </span>
          </div>
          <div className="flex items-center gap-3 p-3.5">
            <PlatformIcon platform={session.peer.platform} size="md" />
            <div className="min-w-0 flex-1">
              <div className="truncate text-[12.5px] font-medium text-ink">{session.peer.name}</div>
              <div className="mt-0.5 truncate text-[10px] text-ink-3">
                {session.viewOnly ? '仅查看' : '可控制鼠标与键盘'}
                {session.route ? ` · ${routeModeNote(session.route.kind)}` : ''}
              </div>
            </div>
            <Button variant="danger" size="sm" onClick={() => setConfirm(true)}>
              结束
            </Button>
          </div>
        </div>
      </div>

      <Modal open={confirm} onClose={() => setConfirm(false)} width={390}>
        <ModalHeader
          eyebrow="结束会话"
          title="断开这次远程控制？"
          description={`${session.peer.name} 将立即失去对这台电脑的访问。`}
          icon={<ShieldX size={18} />}
          tone="bad"
          onClose={() => setConfirm(false)}
        />
        <ModalFooter>
          <Button variant="ghost" onClick={() => setConfirm(false)}>
            取消
          </Button>
          <Button
            variant="danger"
            onClick={async () => {
              await bridge.disconnect();
              pushToast('info', '远程会话已结束');
              setConfirm(false);
            }}
          >
            结束会话
          </Button>
        </ModalFooter>
      </Modal>
    </>
  );
}
