import { useMemo, useRef, useState } from 'react';
import {
  ArrowRight,
  ChevronRight,
  ClipboardPaste,
  Copy,
  Lock,
  QrCode,
  Radar,
  ShieldCheck,
  Sparkles,
  Wifi,
  Zap,
} from 'lucide-react';
import { useApp } from '../store/app';
import { bridge } from '../lib/bridge';
import { formatDateLabel, formatDeviceCode, formatDuration, greeting, relativeTime } from '../lib/format';
import type { MethodChoice, RecentEntry } from '../lib/types';
import { Badge, Button, PlatformIcon, RouteBadge, StatusDot, cn } from '../components/ui/primitives';
import { Menu, MenuItem, Modal, ModalFooter, ModalHeader } from '../components/ui/overlays';
import { PageHeader, SectionHeader } from '../components/PageHeader';
import { DecorativeMesh } from '../components/Logo';
import { QR } from '../components/QR';

function MethodChip({
  active,
  label,
  onClick,
  icon,
}: {
  active: boolean;
  label: string;
  onClick: () => void;
  icon?: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        'inline-flex h-[26px] items-center gap-1.5 rounded-full border px-2.5 text-[11px] font-medium transition-all duration-150',
        active
          ? 'border-accent/30 bg-accent-soft text-accent-ink'
          : 'border-line/80 bg-transparent text-ink-3 hover:border-line-2 hover:text-ink-2',
      )}
    >
      {icon}
      {label}
    </button>
  );
}

function DeviceCard({ code }: { code: string }) {
  const snapshot = useApp((s) => s.snapshot)!;
  const device = snapshot.devices.find((d) => d.code === code);
  const setPage = useApp((s) => s.setPage);
  if (!device) return null;
  const online = device.online;
  return (
    <div
      role="button"
      tabIndex={0}
      onClick={() => void bridge.connect(device.code, { method: 'auto' })}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          void bridge.connect(device.code, { method: 'auto' });
        }
      }}
      className="card group relative flex cursor-pointer flex-col p-4 text-left outline-none transition-all duration-200 hover:-translate-y-[2px] hover:border-line-2 hover:shadow-[0_2px_4px_rgba(31,30,29,0.04),0_18px_40px_-24px_rgba(31,30,29,0.3)] focus-visible:ring-[3px] focus-visible:ring-accent/20"
    >
      <div className="flex items-start justify-between">
        <PlatformIcon platform={device.platform} size="lg" />
        <div className="flex items-center gap-1.5 rounded-full border border-line/70 bg-inset/60 px-2 py-[3px] text-[10px] font-medium text-ink-3">
          <StatusDot tone={online ? 'ok' : 'idle'} pulse={online} size={5} />
          {online ? '在线' : '离线'}
        </div>
      </div>
      <div className="mt-3.5 flex items-center gap-1.5">
        <span className="truncate text-[13.5px] font-medium text-ink">{device.name}</span>
        {device.trusted && <ShieldCheck size={12.5} className="shrink-0 text-ok/70" />}
      </div>
      <div className="mt-0.5 font-mono text-[9.5px] tracking-tight text-ink-4">{device.code}</div>
      <div className="mt-3.5 flex items-center justify-between">
        {device.lastRoute ? (
          <RouteBadge kind={device.lastRoute} rttMs={device.rttMs} />
        ) : (
          <span className="text-[10.5px] text-ink-4">尚未连接</span>
        )}
        <span className="flex items-center gap-1 text-[10.5px] text-ink-4">
          {online ? (
            <>
              <span className="opacity-0 transition-opacity duration-150 group-hover:opacity-100">
                连接
              </span>
              <ArrowRight
                size={12}
                className="-translate-x-1 text-accent opacity-0 transition-all duration-150 group-hover:translate-x-0 group-hover:opacity-100"
              />
            </>
          ) : (
            relativeTime(device.lastSeenAt)
          )}
        </span>
      </div>
    </div>
  );
}

function RecentRow({ entry }: { entry: RecentEntry }) {
  const pushToast = useApp((s) => s.pushToast);
  const reconnect = () => {
    if (entry.code) void bridge.connect(entry.code, { method: 'auto' });
    else if (entry.addr) {
      pushToast('info', '正在尝试最近地址');
      void bridge.connect(entry.addr, { method: 'direct' });
    }
  };
  return (
    <div className="group flex items-center gap-3 px-4 py-[11px] transition-colors hover:bg-inset/45">
      <PlatformIcon platform={entry.platform} size="sm" />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate text-[12.5px] font-medium text-ink">{entry.name}</span>
          {entry.status === 'failed' && (
            <span className="rounded-full bg-bad-soft px-1.5 py-px text-[9.5px] font-medium text-bad">
              失败
            </span>
          )}
          {entry.status === 'canceled' && (
            <span className="rounded-full bg-inset px-1.5 py-px text-[9.5px] font-medium text-ink-3">
              已取消
            </span>
          )}
        </div>
        <div className="mt-0.5 text-[10.5px] text-ink-4">
          {formatDateLabel(entry.at)} · {formatDuration(entry.durationMs)}
          {entry.width ? ` · ${entry.width}×${entry.height}` : ''}
        </div>
      </div>
      <RouteBadge kind={entry.route} />
      <Button
        size="sm"
        variant="ghost"
        className="opacity-0 transition-opacity group-hover:opacity-100"
        onClick={reconnect}
      >
        再次连接
      </Button>
    </div>
  );
}

export function Home() {
  const snapshot = useApp((s) => s.snapshot)!;
  const setPage = useApp((s) => s.setPage);
  const pushToast = useApp((s) => s.pushToast);
  const [target, setTarget] = useState('');
  const [method, setMethod] = useState<MethodChoice>('auto');
  const [shareOpen, setShareOpen] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  const { identity, settings, host, devices, history, lanPeers } = snapshot;
  const now = useMemo(() => new Date(), []);
  const dateLine = now.toLocaleDateString('zh-CN', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    weekday: 'long',
  });

  const startConnect = async (value = target, m: MethodChoice = method) => {
    const raw = value.trim();
    if (!raw) {
      inputRef.current?.focus();
      pushToast('warn', '请输入设备码或地址');
      return;
    }
    const t = raw.includes(':') || raw.includes('.') || raw.startsWith('[') ? raw : formatDeviceCode(raw);
    try {
      await bridge.connect(t, { method: m });
    } catch (err) {
      pushToast('error', `连接失败：${String(err)}`);
    }
  };

  const paste = async () => {
    try {
      const text = await bridge.readClipboard();
      if (text) {
        setTarget(text.trim());
        inputRef.current?.focus();
      }
    } catch {
      pushToast('warn', '无法读取剪贴板');
    }
  };

  const copyCode = async () => {
    await navigator.clipboard.writeText(identity.code);
    pushToast('ok', '设备码已复制');
  };

  const quickDevices = devices.filter((d) => d.trusted).slice(0, 3);
  const inviteValue = `meshdesk://device/${identity.code}?port=${host.port}`;
  const methodLabel =
    method === 'auto'
      ? '自动选路'
      : method === 'lan'
        ? '局域网'
        : method === 'direct'
          ? '直连'
          : method === 'ipv6'
            ? 'IPv6'
            : method === 'easytier'
              ? 'EasyTier'
              : method === 'n2n'
                ? 'N2N'
                : method === 'frp'
                  ? 'FRP'
                  : method === 'relay'
                    ? '中继'
                    : '自动选路';

  return (
    <div className="mx-auto w-full max-w-[1040px] px-9 pb-16 pt-7">
      <PageHeader
        eyebrow={
          <>
            <span>{dateLine}</span>
            <span className="h-[3px] w-[3px] rounded-full bg-ink-4" />
            <span className={host.listening ? 'text-ok' : 'text-ink-3'}>
              {host.listening ? '局域网就绪' : '监听未开启'}
            </span>
          </>
        }
        title={
          <>
            {greeting(now)}，<span className="text-accent">{identity.name}</span>。
          </>
        }
        description="你的电脑，随时在手边。直连优先，不需要云端账号。"
        actions={
          <div className="flex items-center gap-2 rounded-full border border-line bg-surface px-3 py-1.5 text-[11px] text-ink-3">
            <Lock size={11.5} className="text-ok" />
            <span>端到端加密</span>
            <span className="h-3 w-px bg-line" />
            <span>无云端存储</span>
          </div>
        }
      />

      <div className="mt-7 grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1.55fr)_minmax(0,1fr)]">
        {/* ---------------- connect ---------------- */}
        <div className="card relative flex flex-col overflow-hidden p-5">
          <DecorativeMesh className="pointer-events-none absolute -right-6 -top-3 h-[150px] w-[260px] text-accent opacity-[0.06]" />
          <div className="relative flex items-start justify-between">
            <div>
              <div className="eyebrow mb-1">快速连接</div>
              <h2 className="font-serif text-[19px] font-medium tracking-[-0.01em] text-ink">
                连接另一台设备
              </h2>
            </div>
            <Badge tone="ok" dot>
              P2P 优先
            </Badge>
          </div>

          <div className="relative mt-4 flex items-center gap-2">
            <div className="group relative flex-1">
              <div className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-ink-4 transition-colors group-focus-within:text-accent">
                <Wifi size={15} strokeWidth={1.8} />
              </div>
              <input
                ref={inputRef}
                value={target}
                onChange={(e) => setTarget(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') void startConnect();
                }}
                spellCheck={false}
                autoComplete="off"
                placeholder="设备码，或 192.168.1.8:21118"
                className="h-[50px] w-full rounded-[12px] border border-line bg-surface-2/40 pl-10 pr-[86px] font-mono text-[12.5px] tracking-[0.01em] text-ink outline-none transition-all duration-150 placeholder:font-sans placeholder:text-[12.5px] placeholder:tracking-normal placeholder:text-ink-4 hover:border-line-2 focus:border-accent/60 focus:bg-surface focus:shadow-[0_0_0_4px_color-mix(in_oklab,var(--accent)_10%,transparent)]"
              />
              <button
                onClick={paste}
                className="absolute right-2 top-1/2 flex h-8 -translate-y-1/2 items-center gap-1.5 rounded-[7px] px-2 text-[11px] font-medium text-ink-3 transition-colors hover:bg-inset hover:text-ink"
              >
                <ClipboardPaste size={12.5} />
                粘贴
              </button>
            </div>
            <Button
              variant="primary"
              size="lg"
              className="h-[50px] shrink-0 rounded-[12px] px-5"
              onClick={() => void startConnect()}
              trailing={<ArrowRight size={15} />}
            >
              连接
            </Button>
          </div>

          <div className="mt-3 flex flex-wrap items-center gap-1.5">
            <span className="mr-1 text-[10.5px] font-medium text-ink-4">方式</span>
            <MethodChip
              active={method === 'auto'}
              label="自动"
              icon={<Sparkles size={11} />}
              onClick={() => setMethod('auto')}
            />
            <MethodChip active={method === 'lan'} label="局域网" onClick={() => setMethod('lan')} />
            <MethodChip active={method === 'direct'} label="直连" onClick={() => setMethod('direct')} />
            <MethodChip active={method === 'ipv6'} label="IPv6" onClick={() => setMethod('ipv6')} />
            <Menu
              align="start"
              width={220}
              trigger={({ toggle }) => (
                <button
                  onClick={toggle}
                  className="inline-flex h-[26px] items-center gap-1 rounded-full border border-line/80 px-2.5 text-[11px] font-medium text-ink-3 transition-colors hover:border-line-2 hover:text-ink-2"
                >
                  {method === 'auto' || ['lan', 'direct', 'ipv6'].includes(method) ? '更多' : methodLabel}
                  <ChevronRight size={11} className="rotate-90 opacity-60" />
                </button>
              )}
            >
              {(close) => (
                <>
                  <MenuItem
                    icon={<Zap size={13} />}
                    label="EasyTier"
                    hint="虚拟局域网"
                    active={method === 'easytier'}
                    onClick={() => {
                      setMethod('easytier');
                      close();
                    }}
                  />
                  <MenuItem
                    icon={<Zap size={13} />}
                    label="N2N"
                    hint="虚拟局域网"
                    active={method === 'n2n'}
                    onClick={() => {
                      setMethod('n2n');
                      close();
                    }}
                  />
                  <MenuItem
                    icon={<ArrowRight size={13} />}
                    label="FRP 映射"
                    hint="穿透 NAT"
                    active={method === 'frp'}
                    onClick={() => {
                      setMethod('frp');
                      close();
                    }}
                  />
                  <MenuItem
                    icon={<Radar size={13} />}
                    label="中继"
                    hint="最后手段"
                    active={method === 'relay'}
                    onClick={() => {
                      setMethod('relay');
                      close();
                    }}
                  />
                </>
              )}
            </Menu>
          </div>

          <div className="mt-4 border-t border-line/70 pt-3">
            <div className="flex items-center gap-2 text-[10.5px] text-ink-4">
              <Radar size={12} className="text-accent/80" />
              <span>
                局域网发现 <span className="font-medium text-ink-2">{lanPeers.length}</span> 台
              </span>
              <span className="text-line-2">·</span>
              <span>输入设备码即可自动选路</span>
            </div>
            <div className="mt-2 flex flex-wrap gap-1.5">
              {lanPeers.map((peer) => (
                <button
                  key={peer.code}
                  onClick={() => void startConnect(peer.code)}
                  className="group flex items-center gap-2 rounded-full border border-line bg-surface/70 py-1 pl-1 pr-2.5 transition-all hover:border-accent/30 hover:bg-accent-soft/40"
                >
                  <PlatformIcon platform={peer.platform} size="sm" className="!h-[20px] !w-[20px] !rounded-[6px]" />
                  <span className="text-[11px] font-medium text-ink-2 group-hover:text-ink">
                    {peer.name}
                  </span>
                  <span className="tabular text-[9.5px] text-ink-4">{peer.rttMs}ms</span>
                </button>
              ))}
              {lanPeers.length === 0 && (
                <span className="text-[10.5px] text-ink-4">未发现设备，仍可通过设备码或地址连接</span>
              )}
            </div>
          </div>

          {history[0] && (
            <div className="mt-3.5 flex items-center gap-2.5 rounded-[10px] border border-line/70 bg-surface-2/40 px-3 py-2">
              <PlatformIcon platform={history[0].platform} size="sm" />
              <div className="min-w-0 flex-1">
                <div className="truncate text-[10.5px] text-ink-3">
                  上次连接 · <span className="font-medium text-ink-2">{history[0].name}</span>
                </div>
                <div className="mt-0.5 text-[9.5px] text-ink-4">
                  {formatDateLabel(history[0].at)} · {formatDuration(history[0].durationMs)}
                </div>
              </div>
              <RouteBadge kind={history[0].route} className="hidden sm:inline-flex" />
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  if (history[0].code) void bridge.connect(history[0].code, { method: 'auto' });
                  else if (history[0].addr) void bridge.connect(history[0].addr, { method: 'direct' });
                }}
              >
                再次连接
              </Button>
            </div>
          )}
        </div>

        {/* ---------------- identity ---------------- */}
        <div className="card relative flex flex-col overflow-hidden p-5">
          <div className="pointer-events-none absolute inset-x-0 top-0 h-[92px] bg-gradient-to-b from-accent-soft/70 to-transparent" />
          <div className="relative flex items-start justify-between gap-3">
            <div>
              <div className="eyebrow mb-1">本机身份</div>
              <div className="flex items-center gap-2">
                <h2 className="font-serif text-[19px] font-medium tracking-[-0.01em] text-ink">
                  {identity.name}
                </h2>
              </div>
              <div className="mt-1 flex items-center gap-1.5 text-[10.5px] text-ink-3">
                <PlatformIcon platform={identity.platform} size="sm" tile={false} />
                Windows · 已加密
              </div>
            </div>
            <button
              onClick={() => setShareOpen(true)}
              className="relative shrink-0 overflow-hidden rounded-[10px] border border-line bg-white shadow-sm transition-transform hover:scale-[1.03]"
              title="分享本机"
            >
              <QR value={inviteValue} size={64} className="!rounded-none !border-0" />
            </button>
          </div>

          <div className="relative mt-4 rounded-[12px] border border-line/80 bg-inset/60 px-3.5 py-2.5">
            <div className="flex items-center justify-between">
              <span className="eyebrow">设备码</span>
              <button
                onClick={copyCode}
                className="flex items-center gap-1 text-[10.5px] font-medium text-ink-3 transition-colors hover:text-accent"
              >
                <Copy size={11} />
                复制
              </button>
            </div>
            <div className="mt-1 font-mono text-[14.5px] font-medium tracking-[0.03em] text-ink">
              {identity.code}
            </div>
          </div>

          <div className="relative mt-4 grid grid-cols-3 gap-2">
            <div className="rounded-[10px] border border-line/60 bg-surface/60 px-2.5 py-2">
              <div className="flex items-center gap-1.5 text-[9.5px] text-ink-4">
                <StatusDot tone={host.listening ? 'ok' : 'idle'} size={5} pulse={host.listening} />
                监听
              </div>
              <div className="mt-1 font-mono text-[11px] text-ink-2">{host.port}</div>
            </div>
            <div className="rounded-[10px] border border-line/60 bg-surface/60 px-2.5 py-2">
              <div className="flex items-center gap-1.5 text-[9.5px] text-ink-4">
                <Lock size={9.5} />
                密码
              </div>
              <div className={cn('mt-1 text-[11px] font-medium', host.passwordSet ? 'text-ink-2' : 'text-warn')}>
                {host.passwordSet ? '已设置' : '未设置'}
              </div>
            </div>
            <div className="rounded-[10px] border border-line/60 bg-surface/60 px-2.5 py-2">
              <div className="flex items-center gap-1.5 text-[9.5px] text-ink-4">
                <Radar size={9.5} />
                发现
              </div>
              <div className="mt-1 text-[11px] font-medium text-ink-2">{lanPeers.length} 台</div>
            </div>
          </div>

          <div className="relative mt-4 flex gap-2">
            <Button
              variant="secondary"
              size="sm"
              className="flex-1"
              icon={<QrCode size={13} />}
              onClick={() => setShareOpen(true)}
            >
              分享本机
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="flex-1"
              icon={<ShieldCheck size={13} />}
              onClick={() => setPage('settings')}
            >
              安全设置
            </Button>
          </div>
        </div>
      </div>

      {/* ---------------- devices ---------------- */}
      <div className="mt-8">
        <SectionHeader
          title="我的设备"
          count={devices.length}
          action={
            <button
              onClick={() => setPage('devices')}
              className="flex items-center gap-1 text-[11.5px] font-medium text-ink-3 transition-colors hover:text-accent"
            >
              管理设备
              <ChevronRight size={13} />
            </button>
          }
        />
        <div className="stagger grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {quickDevices.map((d) => (
            <DeviceCard key={d.code} code={d.code} />
          ))}
        </div>
      </div>

      {/* ---------------- recent ---------------- */}
      <div className="mt-8">
        <SectionHeader
          title="最近连接"
          action={
            <button
              onClick={() => setPage('history')}
              className="flex items-center gap-1 text-[11.5px] font-medium text-ink-3 transition-colors hover:text-accent"
            >
              全部记录
              <ChevronRight size={13} />
            </button>
          }
        />
        <div className="card overflow-hidden">
          {history.slice(0, 4).map((entry, i) => (
            <div key={entry.id} className={cn(i > 0 && 'border-t border-line/70')}>
              <RecentRow entry={entry} />
            </div>
          ))}
          {history.length === 0 && (
            <div className="px-4 py-8 text-center text-[12px] text-ink-3">还没有连接记录</div>
          )}
        </div>
      </div>

      <div className="mt-8 flex items-center justify-center gap-2 text-[10.5px] text-ink-4">
        <Lock size={10} />
        所有会话均使用 X25519 + XSalsa20-Poly1305 加密，密钥只存在于两端
      </div>

      <Modal open={shareOpen} onClose={() => setShareOpen(false)} width={420}>
        <ModalHeader
          eyebrow="邀请设备"
          title="让另一台电脑连上这里"
          description="对方扫码或输入设备码即可。首次连接会显示 6 位安全码，两端一致才建议信任。"
          icon={<QrCode size={18} />}
          onClose={() => setShareOpen(false)}
        />
        <div className="mt-5 flex flex-col items-center rounded-[14px] border border-line bg-surface-2/50 px-4 py-5">
          <QR value={inviteValue} size={156} />
          <div className="mt-3 font-mono text-[15px] font-medium tracking-[0.04em] text-ink">
            {identity.code}
          </div>
          <div className="mt-1 text-[10.5px] text-ink-3">
            端口 {host.port} · 端到端加密
          </div>
        </div>
        <div className="mt-3 flex items-start gap-2 rounded-[10px] bg-inset/60 px-3 py-2.5 text-[11px] leading-relaxed text-ink-3">
          <Lock size={12} className="mt-0.5 shrink-0 text-ok" />
          邀请信息只包含设备码与端口，不包含 IP、密码或私钥。对方仍需通过密码与指纹验证。
        </div>
        <ModalFooter>
          <Button variant="ghost" onClick={() => setShareOpen(false)}>
            关闭
          </Button>
          <Button
            variant="primary"
            icon={<Copy size={13} />}
            onClick={async () => {
              await navigator.clipboard.writeText(
                `MeshDesk 邀请\n设备码：${identity.code}\n端口：${host.port}`,
              );
              pushToast('ok', '邀请信息已复制');
              setShareOpen(false);
            }}
          >
            复制邀请
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  );
}
