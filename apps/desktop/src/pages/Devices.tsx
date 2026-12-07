import { useMemo, useState } from 'react';
import {
  Check,
  Copy,
  Link2,
  MonitorSmartphone,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  ShieldOff,
  Trash2,
  X,
  Zap,
} from 'lucide-react';
import { useApp } from '../store/app';
import { bridge } from '../lib/bridge';
import { formatDeviceCode, relativeTime, routeModeNote } from '../lib/format';
import { PLATFORM_LABEL, type DeviceRecord, type LanPeer } from '../lib/types';
import {
  Badge,
  Button,
  EmptyState,
  PlatformIcon,
  RouteBadge,
  Segmented,
  StatusDot,
  cn,
} from '../components/ui/primitives';
import { Menu, MenuItem, Modal, ModalFooter, ModalHeader } from '../components/ui/overlays';
import { PageHeader, SectionHeader } from '../components/PageHeader';

type Filter = 'all' | 'online' | 'offline';

function copyText(text: string) {
  void navigator.clipboard.writeText(text);
}

function DeviceListCard({
  device,
  onDetails,
}: {
  device: DeviceRecord;
  onDetails: () => void;
}) {
  const pushToast = useApp((s) => s.pushToast);
  return (
    <div className="card group relative p-4 transition-all duration-200 hover:border-line-2 hover:shadow-[0_2px_4px_rgba(31,30,29,0.04),0_18px_40px_-24px_rgba(31,30,29,0.28)]">
      <div className="flex items-start gap-3">
        <PlatformIcon platform={device.platform} size="lg" />
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            <button
              onClick={onDetails}
              className="truncate text-left text-[14px] font-medium text-ink hover:underline hover:underline-offset-2"
            >
              {device.name}
            </button>
            {device.trusted && (
              <span title="已信任">
                <ShieldCheck size={13} className="shrink-0 text-ok/80" />
              </span>
            )}
          </div>
          <div className="mt-0.5 flex items-center gap-1.5">
            <span className="font-mono text-[9.5px] tracking-tight text-ink-4">{device.code}</span>
            <button
              onClick={() => {
                copyText(device.code);
                pushToast('ok', '设备码已复制');
              }}
              className="text-ink-4 opacity-0 transition-opacity hover:text-accent group-hover:opacity-100"
              aria-label="复制设备码"
            >
              <Copy size={10} />
            </button>
          </div>
        </div>
        <div className="flex items-center gap-1.5 rounded-full border border-line/70 bg-inset/50 px-2 py-[3px] text-[10px] font-medium text-ink-3">
          <StatusDot tone={device.online ? 'ok' : 'idle'} pulse={device.online} size={5} />
          {device.online ? '在线' : '离线'}
        </div>
      </div>

      <div className="mt-4 grid grid-cols-2 gap-2">
        <div className="rounded-[9px] border border-line/60 bg-surface-2/45 px-2.5 py-2">
          <div className="text-[9.5px] text-ink-4">最近路径</div>
          <div className="mt-0.5 truncate text-[10.5px] text-ink-2">
            {device.lastRoute ? routeModeNote(device.lastRoute) : '—'}
          </div>
        </div>
        <div className="rounded-[9px] border border-line/60 bg-surface-2/45 px-2.5 py-2">
          <div className="text-[9.5px] text-ink-4">最近连接</div>
          <div className="mt-0.5 text-[10.5px] text-ink-2">{relativeTime(device.lastSeenAt)}</div>
        </div>
      </div>

      <div className="mt-3 flex items-center justify-between">
        <div className="flex items-center gap-1.5">
          {device.lastRoute ? (
            <RouteBadge kind={device.lastRoute} rttMs={device.rttMs} />
          ) : (
            <span className="text-[10.5px] text-ink-4">尚无路径记录</span>
          )}
        </div>
        <div className="flex items-center gap-1">
          <Menu
            width={190}
            trigger={({ toggle }) => (
              <Button size="icon-sm" variant="ghost" onClick={toggle} aria-label="更多操作">
                <span className="text-[16px] leading-none tracking-[0.1em]">···</span>
              </Button>
            )}
          >
            {(close) => (
              <>
                <MenuItem
                  icon={<ShieldCheck size={13} />}
                  label="查看详情"
                  onClick={() => {
                    onDetails();
                    close();
                  }}
                />
                <MenuItem
                  icon={<Copy size={13} />}
                  label="复制设备码"
                  onClick={() => {
                    copyText(device.code);
                    pushToast('ok', '设备码已复制');
                    close();
                  }}
                />
                <MenuItem
                  icon={<ShieldOff size={13} />}
                  label="移除信任"
                  danger
                  onClick={() => {
                    void bridge.removeTrusted(device.code);
                    pushToast('info', `已移除对 ${device.name} 的信任`);
                    close();
                  }}
                />
              </>
            )}
          </Menu>
          <Button
            size="sm"
            variant={device.online ? 'primary' : 'secondary'}
            onClick={() => void bridge.connect(device.code, { method: 'auto' })}
          >
            {device.online ? '连接' : '尝试连接'}
          </Button>
        </div>
      </div>
    </div>
  );
}

function DiscoveredCard({ peer }: { peer: LanPeer }) {
  const pushToast = useApp((s) => s.pushToast);
  return (
    <div className="flex items-center gap-3 rounded-[12px] border border-dashed border-line-2 bg-surface/40 p-3">
      <PlatformIcon platform={peer.platform} size="md" />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5 text-[12.5px] font-medium text-ink">
          {peer.name}
          <span className="rounded-full bg-ok-soft px-1.5 py-px text-[9px] font-medium text-ok">
            局域网
          </span>
        </div>
        <div className="mt-0.5 font-mono text-[9.5px] text-ink-4">
          同一局域网 · {peer.rttMs ? `${peer.rttMs}ms` : '已发现'}
        </div>
      </div>
      <Button
        size="sm"
        variant="secondary"
        icon={<Zap size={12} />}
        onClick={() => {
          pushToast('info', `正在连接 ${peer.name}`);
          void bridge.connect(peer.code, { method: 'lan' });
        }}
      >
        连接
      </Button>
    </div>
  );
}

function DeviceDetail({
  device,
  onClose,
}: {
  device: DeviceRecord | null;
  onClose: () => void;
}) {
  const pushToast = useApp((s) => s.pushToast);
  if (!device) return null;
  return (
    <Modal open={!!device} onClose={onClose} width={440}>
      <ModalHeader
        eyebrow="设备详情"
        title={device.name}
        icon={<PlatformIcon platform={device.platform} size="md" tile={false} />}
        onClose={onClose}
      />
      <div className="mt-5 divide-y divide-line/70 overflow-hidden rounded-[12px] border border-line">
        {[
          ['设备码', <span className="font-mono text-[11.5px]">{device.code}</span>],
          ['平台', PLATFORM_LABEL[device.platform]],
          ['状态', device.online ? '在线' : '离线'],
          ['信任', device.trusted ? '指纹已确认' : '未信任'],
          ['最近路径', device.lastRoute ? routeModeNote(device.lastRoute) : '—'],
          ['最近连接', relativeTime(device.lastSeenAt)],
        ].map(([k, v]) => (
          <div key={String(k)} className="flex items-center justify-between gap-4 px-3.5 py-2.5">
            <span className="shrink-0 text-[11.5px] text-ink-3">{k}</span>
            <span className="min-w-0 truncate text-right text-[12px] text-ink">{v}</span>
          </div>
        ))}
      </div>
      <div className="mt-3 flex items-start gap-2 rounded-[10px] bg-inset/60 px-3 py-2.5 text-[11px] leading-relaxed text-ink-3">
        <ShieldCheck size={12} className="mt-0.5 shrink-0 text-ok" />
        首次连接时，两端会显示相同的 6 位安全码。确认一致后才会记录设备指纹。
      </div>
      <ModalFooter>
        <Button
          variant="danger"
          size="sm"
          icon={<Trash2 size={13} />}
          onClick={() => {
            void bridge.removeTrusted(device.code);
            pushToast('info', '已移除信任');
            onClose();
          }}
        >
          移除信任
        </Button>
        <div className="flex-1" />
        <Button variant="ghost" onClick={onClose}>
          关闭
        </Button>
        <Button
          variant="primary"
          icon={<Link2 size={13} />}
          onClick={() => {
            void bridge.connect(device.code, { method: 'auto' });
            onClose();
          }}
        >
          连接
        </Button>
      </ModalFooter>
    </Modal>
  );
}

export function Devices() {
  const snapshot = useApp((s) => s.snapshot)!;
  const pushToast = useApp((s) => s.pushToast);
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  const [detail, setDetail] = useState<DeviceRecord | null>(null);
  const [addOpen, setAddOpen] = useState(false);
  const [addTarget, setAddTarget] = useState('');

  const { devices, lanPeers, identity, host } = snapshot;

  const filtered = useMemo(() => {
    return devices.filter((d) => {
      if (filter === 'online' && !d.online) return false;
      if (filter === 'offline' && d.online) return false;
      if (query.trim()) {
        const q = query.toLowerCase();
        return d.name.toLowerCase().includes(q) || d.code.toLowerCase().includes(q);
      }
      return true;
    });
  }, [devices, filter, query]);

  const unknownPeers = lanPeers.filter((p) => !devices.some((d) => d.code === p.code));

  return (
    <div className="mx-auto w-full max-w-[1040px] px-9 pb-16 pt-7">
      <PageHeader
        eyebrow={
          <>
            <span>设备</span>
            <span className="h-[3px] w-[3px] rounded-full bg-ink-4" />
            <span>{devices.filter((d) => d.online).length} 台在线</span>
          </>
        }
        title="你的设备"
        description="设备码由公钥指纹派生，无需账号即可识别。信任记录只保存在本机。"
        actions={
          <>
            <Button
              variant="secondary"
              icon={<RefreshCw size={14} />}
              onClick={() => pushToast('info', '正在重新探测局域网…')}
            >
              刷新
            </Button>
            <Button variant="primary" icon={<Plus size={14} />} onClick={() => setAddOpen(true)}>
              添加设备
            </Button>
          </>
        }
      />

      <div className="mt-6 flex flex-wrap items-center justify-between gap-3">
        <div className="relative w-[280px]">
          <Search size={14} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-4" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索名称或设备码"
            className="h-9 w-full rounded-[9px] border border-line bg-surface pl-9 pr-8 text-[12px] text-ink outline-none transition-all placeholder:text-ink-4 focus:border-accent/50 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--accent)_10%,transparent)]"
          />
          {query && (
            <button
              onClick={() => setQuery('')}
              className="absolute right-2 top-1/2 -translate-y-1/2 text-ink-4 hover:text-ink"
            >
              <X size={12} />
            </button>
          )}
        </div>
        <Segmented
          value={filter}
          onChange={setFilter}
          options={[
            { value: 'all', label: `全部 ${devices.length}` },
            { value: 'online', label: '在线' },
            { value: 'offline', label: '离线' },
          ]}
        />
      </div>

      <div className="stagger mt-4 grid grid-cols-1 gap-3 lg:grid-cols-2">
        {filtered.map((d) => (
          <DeviceListCard key={d.code} device={d} onDetails={() => setDetail(d)} />
        ))}
        {filter === 'all' && !query.trim() && (
          <button
            onClick={() => setAddOpen(true)}
            className="group flex min-h-[176px] flex-col items-center justify-center gap-2 rounded-[16px] border border-dashed border-line-2 bg-surface/30 transition-all hover:border-accent/40 hover:bg-accent-soft/20"
          >
            <span className="flex h-9 w-9 items-center justify-center rounded-full border border-line bg-surface text-ink-3 transition-colors group-hover:border-accent/30 group-hover:text-accent">
              <Plus size={16} />
            </span>
            <span className="text-[11.5px] font-medium text-ink-3 group-hover:text-ink-2">
              连接一台新设备
            </span>
          </button>
        )}
      </div>
      {filtered.length === 0 && (
        <div className="card mt-4">
          <EmptyState
            icon={<MonitorSmartphone size={18} />}
            title={query ? '没有匹配的设备' : '还没有设备'}
            description={query ? '换个关键词试试，或清空搜索。' : '当另一台设备连接本机并确认指纹后，会自动出现在这里。'}
            action={
              query ? (
                <Button size="sm" variant="secondary" onClick={() => setQuery('')}>
                  清空搜索
                </Button>
              ) : undefined
            }
          />
        </div>
      )}

      <div className="mt-9">
        <SectionHeader
          title="局域网发现"
          count={`${lanPeers.length} 台`}
          action={
            <span className="flex items-center gap-1.5 text-[10.5px] text-ink-4">
              <StatusDot tone={lanPeers.length ? 'ok' : 'idle'} pulse={!!lanPeers.length} size={5} />
              UDP 21118 · 每 3 秒广播
            </span>
          }
        />
        <div className="grid grid-cols-1 gap-2 lg:grid-cols-2">
          {lanPeers.map((p) => (
            <DiscoveredCard key={p.code} peer={p} />
          ))}
          {lanPeers.length === 0 && (
            <div className="rounded-[12px] border border-dashed border-line-2 px-4 py-6 text-center text-[11.5px] text-ink-4 lg:col-span-2">
              同网段的设备会自动出现在这里，无需配置
            </div>
          )}
        </div>
        {unknownPeers.length > 0 && (
          <p className="mt-3 text-[10.5px] leading-relaxed text-ink-4">
            其中 {unknownPeers.length} 台尚未信任。连接并通过安全码确认后，会加入设备列表。
          </p>
        )}
      </div>

      <DeviceDetail device={detail} onClose={() => setDetail(null)} />

      <Modal open={addOpen} onClose={() => setAddOpen(false)} width={460}>
        <ModalHeader
          eyebrow="添加设备"
          title="连接一台新设备"
          description="输入对方的设备码或地址。若在同一局域网，也可以直接扫描对方的邀请二维码。"
          icon={<Plus size={18} />}
          onClose={() => setAddOpen(false)}
        />
        <div className="mt-5">
          <label className="eyebrow mb-1.5 block">设备码或地址</label>
          <div className="flex gap-2">
            <input
              value={addTarget}
              onChange={(e) => setAddTarget(e.target.value)}
              placeholder="K7QM4X-2W9TAN-B4H6JR 或 192.168.1.8:21118"
              className="h-10 flex-1 rounded-[9px] border border-line bg-surface px-3 font-mono text-[12px] outline-none transition-all placeholder:font-sans placeholder:text-ink-4 focus:border-accent/50 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--accent)_10%,transparent)]"
              onKeyDown={(e) => {
                if (e.key === 'Enter' && addTarget.trim()) {
                  void bridge.connect(
                    addTarget.includes(':') || addTarget.includes('.')
                      ? addTarget
                      : formatDeviceCode(addTarget),
                    { method: 'auto' },
                  );
                  setAddOpen(false);
                }
              }}
            />
            <Button
              variant="primary"
              disabled={!addTarget.trim()}
              onClick={() => {
                const t = addTarget.trim();
                if (!t) return;
                void bridge.connect(
                  t.includes(':') || t.includes('.') || t.startsWith('[') ? t : formatDeviceCode(t),
                  { method: 'auto' },
                );
                setAddOpen(false);
              }}
            >
              连接
            </Button>
          </div>
          <div className="mt-2 flex items-center gap-1.5 text-[10.5px] text-ink-4">
            <Check size={11} className="text-ok" />
            支持设备码、IPv4、IPv6、EasyTier / N2N 虚拟 IP
          </div>
        </div>
        <div className="my-5 h-px bg-line" />
        <div className="flex items-center gap-3 rounded-[12px] border border-line bg-surface-2/45 p-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-[10px] bg-accent-soft text-accent-ink">
            <MonitorSmartphone size={17} />
          </div>
          <div className="min-w-0 flex-1">
            <div className="text-[11.5px] font-medium text-ink">让这台电脑被连接</div>
            <div className="mt-0.5 font-mono text-[10px] text-ink-3">{identity.code}</div>
          </div>
          <Button
            size="sm"
            variant="secondary"
            onClick={() => {
              copyText(identity.code);
              pushToast('ok', '本机设备码已复制');
            }}
          >
            复制
          </Button>
        </div>
        <div className="mt-2 text-[10.5px] text-ink-4">
          监听端口 {host.port} · {host.passwordSet ? '密码已设置' : '尚未设置密码，无法被连接'}
        </div>
        <ModalFooter>
          <Button variant="ghost" onClick={() => setAddOpen(false)}>
            完成
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  );
}
