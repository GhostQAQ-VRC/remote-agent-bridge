import { useState } from 'react';
import {
  ArrowLeftRight,
  Cable,
  ChevronDown,
  Copy,
  Globe2,
  Plus,
  Trash2,
  Info,
  Network,
  Radar,
  Server,
  Waypoints,
  Zap,
} from 'lucide-react';
import { useApp } from '../../store/app';
import { bridge } from '../../lib/bridge';
import type { Settings, UnderlayDiag } from '../../lib/types';
import {
  Badge,
  Button,
  Switch,
  cn,
} from '../../components/ui/primitives';
import {
  SettingRow,
  SettingsCard,
  SettingsNote,
  SelectField,
  TextField,
  ToggleField,
} from './controls';

type StatusTone = 'ok' | 'warn' | 'neutral';

function UnderlayRow({
  priority,
  icon,
  title,
  description,
  enabled,
  onToggle,
  status,
  tone = 'neutral',
  expandable,
  expanded,
  onExpand,
  alwaysOn,
  children,
  last,
}: {
  priority: number;
  icon: React.ReactNode;
  title: string;
  description: string;
  enabled?: boolean;
  onToggle?: (v: boolean) => void;
  status?: string;
  tone?: StatusTone;
  expandable?: boolean;
  expanded?: boolean;
  onExpand?: () => void;
  alwaysOn?: boolean;
  children?: React.ReactNode;
  last?: boolean;
}) {
  return (
    <div className={cn(!last && 'border-b border-line/60')}>
      <div className="flex items-center gap-3 py-3">
        <span className="w-[20px] shrink-0 text-center font-mono text-[9.5px] text-ink-4">
          P{priority}
        </span>
        <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-[8px] border border-line/80 bg-surface-2/55 text-ink-3">
          {icon}
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <span className="text-[12.5px] font-medium text-ink">{title}</span>
            {status && (
              <span
                className={cn(
                  'inline-flex items-center gap-1 rounded-full px-1.5 py-px text-[9px] font-medium',
                  tone === 'ok'
                    ? 'bg-ok-soft text-ok'
                    : tone === 'warn'
                      ? 'bg-warn-soft text-warn'
                      : 'bg-inset text-ink-4',
                )}
              >
                {status}
              </span>
            )}
          </div>
          <div className="mt-0.5 truncate text-[10.5px] text-ink-3">{description}</div>
        </div>
        {alwaysOn ? (
          <span className="shrink-0 text-[10px] text-ink-4">始终启用</span>
        ) : (
          enabled !== undefined &&
          onToggle && (
            <Switch
              size="sm"
              checked={enabled}
              onChange={onToggle}
              ariaLabel={`${title} 开关`}
            />
          )
        )}
        {expandable && (
          <button
            onClick={onExpand}
            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[7px] text-ink-4 transition-colors hover:bg-inset hover:text-ink-2"
            aria-label="展开配置"
          >
            <ChevronDown
              size={14}
              className={cn('transition-transform duration-200', expanded && 'rotate-180')}
            />
          </button>
        )}
      </div>
      {expanded && (
        <div className="anim-fade-in pb-4 pl-[56px] pr-1">
          <div className="rounded-[10px] border border-line/70 bg-inset/35 p-3">
            {children}
          </div>
        </div>
      )}
    </div>
  );
}

function Field({
  label,
  hint,
  children,
  className,
}: {
  label: string;
  hint?: string;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <label className={cn('block', className)}>
      <span className="mb-1 block text-[10px] font-medium text-ink-3">{label}</span>
      {children}
      {hint && <span className="mt-1 block text-[9.5px] text-ink-4">{hint}</span>}
    </label>
  );
}

function UnderlayDiagnostics({
  kind,
  state,
  onRun,
}: {
  kind: string;
  state?: { loading: boolean; result?: UnderlayDiag; error?: string };
  onRun: () => void;
}) {
  return (
    <div className="mt-3 rounded-[9px] border border-line/70 bg-surface/50 p-3">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5 text-[10.5px] font-medium text-ink-2">
            <Radar size={11} className="text-accent" /> 连接诊断
          </div>
          <div className="mt-0.5 text-[9.5px] leading-relaxed text-ink-4">
            检查中继 TCP、sidecar 进程、虚拟网卡与本地监听；不会修改配置。
          </div>
        </div>
        <Button
          size="sm"
          variant="secondary"
          loading={state?.loading}
          icon={<Radar size={12} />}
          onClick={onRun}
          className="shrink-0"
        >
          诊断连接
        </Button>
      </div>
      {state?.error && (
        <div className="mt-2 rounded-[7px] bg-bad-soft/50 px-2.5 py-1.5 text-[10px] text-bad">
          诊断失败：{state.error}
        </div>
      )}
      {state?.result && (
        <div className="mt-3 border-t border-line/60 pt-2.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[10px] font-medium text-ink-2">{state.result.summary}</span>
            <Badge tone={state.result.ok ? 'ok' : 'bad'}>{state.result.ok ? '通过' : '需处理'}</Badge>
          </div>
          <div className="mt-1.5 space-y-1">
            {state.result.steps.map((step, index) => (
              <div key={`${step.label}-${index}`} className="flex items-start gap-2 text-[9.5px] leading-relaxed">
                <span
                  className={cn(
                    'mt-[4px] h-[5px] w-[5px] shrink-0 rounded-full',
                    step.status === 'ok'
                      ? 'bg-ok'
                      : step.status === 'fail'
                        ? 'bg-bad'
                        : step.status === 'warn'
                          ? 'bg-warn'
                          : 'bg-ink-4',
                  )}
                />
                <span className="w-[78px] shrink-0 text-ink-3">{step.label}</span>
                <span className="min-w-0 flex-1 text-ink-2">{step.detail}</span>
                {step.ms != null && <span className="font-mono text-ink-4">{step.ms}ms</span>}
              </div>
            ))}
          </div>
          <div className="mt-1.5 text-[8.5px] text-ink-4">
            {new Date(state.result.checkedAt).toLocaleTimeString('zh-CN', { hour12: false })}
          </div>
        </div>
      )}
    </div>
  );
}

export function NetworkSettings() {
  const snapshot = useApp((s) => s.snapshot)!;
  const updateSettings = useApp((s) => s.updateSettings);
  const pushToast = useApp((s) => s.pushToast);
  const [open, setOpen] = useState<Record<string, boolean>>({});

  const [diag, setDiag] = useState<
    Record<string, { loading: boolean; result?: UnderlayDiag; error?: string }>
  >({});
  const [elevating, setElevating] = useState(false);

  const { settings, host, lanPeers, underlayRuntime } = snapshot;
  const u = settings.underlays;

  const setUnderlay = <K extends keyof Settings['underlays']>(
    key: K,
    value: Partial<Settings['underlays'][K]>,
  ) => {
    void updateSettings({
      underlays: {
        ...u,
        [key]: { ...u[key], ...value },
      } as Settings['underlays'],
    });
  };

  const toggleExpand = (key: string) =>
    setOpen((prev) => ({ ...prev, [key]: !prev[key] }));

  const runDiag = async (kind: string) => {
    setDiag((prev) => ({ ...prev, [kind]: { loading: true } }));
    try {
      const result = await bridge.diagnoseUnderlay(kind);
      setDiag((prev) => ({ ...prev, [kind]: { loading: false, result } }));
    } catch (err) {
      setDiag((prev) => ({ ...prev, [kind]: { loading: false, error: String(err) } }));
    }
  };

  const startElevated = async () => {
    setElevating(true);
    try {
      await bridge.startEasyTierElevated();
      pushToast('info', '已请求管理员启动 EasyTier，请在 UAC 提示中允许');
      window.setTimeout(() => void runDiag('easytier'), 5000);
    } catch (err) {
      pushToast('error', String(err));
    } finally {
      setElevating(false);
    }
  };

  const diagStatus = (kind: string, enabled: boolean | undefined) => {
    if (!enabled) return '已停用';
    if (kind === 'easytier' && underlayRuntime?.easytier.running) return u.easytier.noTun ? '运行中 · 转发' : '运行中 · TUN';
    if (kind === 'easytier' && underlayRuntime?.easytier.error) return '启动失败';
    const state = diag[kind];
    if (!state) return '待诊断';
    if (state.loading) return '诊断中';
    if (state.error) return '诊断失败';
    return state.result?.ok ? '检查通过' : '有失败项';
  };

  const diagTone = (kind: string, enabled: boolean | undefined): StatusTone => {
    if (!enabled) return 'neutral';
    if (kind === 'easytier' && underlayRuntime?.easytier.running) return 'ok';
    if (kind === 'easytier' && underlayRuntime?.easytier.error) return 'warn';
    const state = diag[kind];
    if (!state) return 'warn';
    if (state.loading) return 'warn';
    return state.result?.ok ? 'ok' : 'warn';
  };

  const copyFrpConfig = () => {
    const f = u.frp;
    const lines = [
      `serverAddr = "${f.server}"`,
      `serverPort = ${f.serverPort}`,
      ...(f.user ? [`user = "${f.user}"`] : []),
      'auth.method = "token"',
      `auth.token = "${f.token}"`,
      `transport.protocol = "${f.protocol}"`,
      `transport.tls.enable = ${f.tlsEnabled}`,
      ...(f.tlsServerName ? [`transport.tls.serverName = "${f.tlsServerName}"`] : []),
      ...(f.tlsCaFile ? [`transport.tls.trustedCaFile = "${f.tlsCaFile}"`] : []),
      ...(f.tlsCertFile ? [`transport.tls.certFile = "${f.tlsCertFile}"`] : []),
      ...(f.tlsKeyFile ? [`transport.tls.keyFile = "${f.tlsKeyFile}"`] : []),
      `log.level = "${f.logLevel}"`,
      `log.maxDays = ${f.logMaxDays}`,
      `log.to = "${f.logTo}"`,
      '',
      '[[proxies]]',
      `name = "${f.proxyName}"`,
      'type = "tcp"',
      `localIP = "${f.localIp}"`,
      `localPort = ${f.localPort}`,
      `remotePort = ${f.remotePort}`,
      `transport.useEncryption = ${f.useEncryption}`,
      `transport.useCompression = ${f.useCompression}`,
      ...(f.bandwidthLimit ? [`transport.bandwidthLimit = "${f.bandwidthLimit}"`] : []),
      ...(f.healthCheckType !== 'none'
        ? [
            `healthCheck.type = "${f.healthCheckType}"`,
            `healthCheck.timeoutSeconds = ${f.healthCheckTimeoutSeconds}`,
            `healthCheck.maxFailed = ${f.healthCheckMaxFailed}`,
            `healthCheck.intervalSeconds = ${f.healthCheckIntervalSeconds}`,
          ]
        : []),
    ];
    void navigator.clipboard.writeText(lines.join('\n'));
    pushToast('ok', 'frpc.toml 配置已复制');
  };

  const easy = u.easytier;

  const updateListener = (
    index: number,
    patch: Partial<{ protocol: string; addr: string; port: number }>,
  ) => {
    const listeners = easy.listeners.map((listener, i) =>
      i === index ? { ...listener, ...patch } : listener,
    );
    setUnderlay('easytier', { listeners });
  };

  const addListener = () => {
    setUnderlay('easytier', {
      listeners: [...easy.listeners, { protocol: 'tcp', addr: '0.0.0.0', port: 11010 }],
    });
  };

  const removeListener = (index: number) => {
    setUnderlay('easytier', {
      listeners: easy.listeners.filter((_, i) => i !== index),
    });
  };

  const toggleEasy = (key: string, value: boolean) => {
    setUnderlay('easytier', { [key]: value } as Partial<Settings['underlays']['easytier']>);
  };

  const chooseEasyMode = (mode: 'forward' | 'tun') => {
    setUnderlay('easytier', {
      noTun: mode === 'forward',
      tunChoiceMade: true,
    });
    if (mode === 'tun') {
      pushToast('info', '已选择 TUN 模式；首次创建虚拟网卡需要管理员权限');
    }
  };

  const copyEasyTierConfig = () => {
    const peers = easy.peers.split(/[,\s]+/).filter(Boolean);
    const listeners = easy.listeners.map(
      (listener) => `${listener.protocol}://${listener.addr}:${listener.port}`,
    );
    const exitNodes = easy.exitNodes.split(/[,\s]+/).filter(Boolean);
    const whitelist = easy.networkWhitelist.split(/[,\s]+/).filter(Boolean);
    const mapped = easy.listenMapping.split(/[,\s]+/).filter(Boolean);
    const forwards = easy.portForward
      .split(/\r?\n|;/)
      .map((line) => line.trim())
      .filter(Boolean)
      .flatMap((line) => {
        const [proto, rest] = line.split('://');
        if (!rest || !['tcp', 'udp'].includes(proto)) return [];
        const [bind, dst] = rest.split('/');
        if (!bind || !dst) return [];
        return [
          '',
          '[[port_forward]]',
          `proto = "${proto}"`,
          `bind_addr = "${bind}"`,
          `dst_addr = "${dst}"`,
        ];
      });
    const lines = [
      'instance_name = "meshdesk"',
      `hostname = "${easy.hostname}"`,
      `network_name = "${easy.networkName}"`,
      `network_secret = "${easy.networkSecret}"`,
      `ipv4 = "${easy.virtualIp}"`,
      `peers = [${peers.map((peer) => `"${peer}"`).join(', ')}]`,
      `listeners = [${listeners.map((listener) => `"${listener}"`).join(', ')}]`,
      `mtu = ${easy.mtu}`,
      ...(easy.tunName ? [`tun_name = "${easy.tunName}"`] : []),
      ...(easy.subnetProxyCidr ? [`proxy_network = ["${easy.subnetProxyCidr}"]`] : []),
      ...(mapped.length
        ? [`mapped_listeners = [${mapped.map((listener) => `"${listener}"`).join(', ')}]`]
        : []),
      ...(exitNodes.length
        ? [`exit_nodes = [${exitNodes.map((node) => `"${node}"`).join(', ')}]`]
        : []),
      ...(easy.socks5Enabled
        ? [
            `socks5_proxy = "socks5://${
              easy.socks5Username ? `${easy.socks5Username}:${easy.socks5Password}@` : ''
            }0.0.0.0:${easy.socks5Port}"`,
          ]
        : []),
      ...(easy.networkWhitelistEnabled && whitelist.length
        ? [
            `relay_network_whitelist = [${whitelist
              .map((network) => `"${network}"`)
              .join(', ')}]`,
          ]
        : []),
      ...(easy.customRoutesEnabled && easy.customRoutes
        ? [`# manual_routes = ${JSON.stringify(easy.customRoutes)}`]
        : []),
      '',
      `latency_first = ${easy.latencyFirst}`,
      `use_smoltcp = ${easy.useSmoltcp}`,
      `disable_ipv6 = ${easy.disableIpv6}`,
      `auto_ipv6 = ${easy.autoIpv6}`,
      `enable_kcp_proxy = ${easy.enableKcpProxy}`,
      `disable_kcp_input = ${easy.disableKcpInput}`,
      `enable_quic_proxy = ${easy.enableQuicProxy}`,
      `disable_quic_input = ${easy.disableQuicInput}`,
      `disable_p2p = ${easy.disableP2p}`,
      `only_p2p = ${easy.onlyP2p}`,
      `latency_p2p = ${easy.latencyP2p}`,
      `use_physical_interface = ${easy.usePhysicalInterface}`,
      `enable_exit_node = ${easy.enableExitNode}`,
      `relay_all_peer_rpc = ${easy.relayAllPeerRpc}`,
      `need_p2p = ${easy.needP2p}`,
      `multi_thread = ${easy.multiThread}`,
      `proxy_forward_by_system = ${easy.proxyForwardBySystem}`,
      `disable_encryption = ${easy.disableEncryption}`,
      `disable_tcp_hole_punching = ${easy.disableTcpHolePunching}`,
      `udp_broadcast_relay = ${easy.udpBroadcastRelay}`,
      `disable_upnp = ${easy.disableUpnp}`,
      `disable_sym_hole_punching = ${easy.disableSymHolePunching}`,
      `enable_magic_dns = ${easy.enableMagicDns}`,
      `enable_private_mode = ${easy.enablePrivateMode}`,
      `disable_udp_hole_punching = ${easy.disableUdpHolePunching}`,
      ...(easy.accessControl ? [`# acl = ${JSON.stringify(easy.accessControl)}`] : []),
      ...(easy.vpnPortalEnabled
        ? [
            '',
            '[vpn_portal_config]',
            `client_cidr = "${easy.vpnPortal || '10.14.14.0/24'}"`,
            'wireguard_listen = "0.0.0.0:11013"',
          ]
        : []),
      ...forwards,
    ];
    void navigator.clipboard.writeText(lines.join('\n'));
    pushToast('ok', 'easytier 配置已复制');
  };

  const toggleHost = async (next: boolean) => {
    if (next && !host.passwordSet) {
      pushToast('warn', '请先在安全设置中设置连接密码');
      return;
    }
    try {
      if (next) await bridge.startHost();
      else await bridge.stopHost();
    } catch (err) {
      pushToast('error', String(err));
    }
  };

  return (
    <div className="space-y-4">
      <SettingsCard title="本机监听" description="被其他设备连接的入口。">
        <SettingRow
          title="允许被连接"
          description={host.listening ? `正在监听 0.0.0.0:${host.port}` : '关闭后所有入站连接会被拒绝'}
          control={<Switch checked={host.listening} onChange={toggleHost} ariaLabel="允许被连接" />}
        />
        <SettingRow
          title="监听端口"
          description="更改端口会重启监听。路由器端口转发也需同步修改。"
          control={
            <TextField
              value={settings.port}
              type="number"
              onCommit={(v) => {
                const port = Number(v);
                if (Number.isInteger(port) && port > 1024 && port < 65536 && port !== settings.port) {
                  void updateSettings({ port });
                  pushToast('info', '端口已更新，监听将使用新端口');
                }
              }}
              className="w-[110px]"
              mono
              ariaLabel="监听端口"
            />
          }
        />
        <SettingRow
          title="局域网发现"
          description="通过 UDP 21118 广播，让同网段设备无需配置即可找到这台电脑。"
          control={
            <Switch
              checked={settings.lanDiscovery}
              onChange={(v) => void updateSettings({ lanDiscovery: v })}
              ariaLabel="局域网发现"
            />
          }
          last
        />
      </SettingsCard>

      <SettingsCard
        title="连接方式"
        description="自动选路会并行探测所有已启用的路径，按优先级与延迟选择最快的一条；失败时自动切换。"
      >
        <div className="-mx-1">
          <UnderlayRow
            priority={1}
            icon={<Cable size={14} />}
            title="直连"
            description="手动输入 IP:端口 或 [IPv6]:端口，不依赖任何服务"
            alwaysOn
            status="可用"
            tone="ok"
          />
          <UnderlayRow
            priority={2}
            icon={<Radar size={14} />}
            title="局域网发现"
            description="同网段 UDP 广播，零配置"
            enabled={u.lan.enabled}
            onToggle={(v) => setUnderlay('lan', { enabled: v })}
            status={
              u.lan.enabled
                ? lanPeers.length > 0
                  ? `发现 ${lanPeers.length} 台`
                  : '就绪'
                : '已停用'
            }
            tone={u.lan.enabled ? 'ok' : 'neutral'}
          />
          <UnderlayRow
            priority={3}
            icon={<Globe2 size={14} />}
            title="IPv6 直连"
            description="双方都有公网 IPv6 时优先使用，延迟最低"
            enabled={u.ipv6.enabled}
            onToggle={(v) => setUnderlay('ipv6', { enabled: v })}
            status={u.ipv6.enabled ? '就绪' : '已停用'}
            tone={u.ipv6.enabled ? 'ok' : 'neutral'}
          />
          <UnderlayRow
            priority={4}
            icon={<Network size={14} />}
            title="EasyTier"
            description={`sidecar 虚拟局域网 · ${easy.noTun ? '转发模式 · 免管理员' : 'TUN 模式 · 需管理员'} · 完整高级设置`}
            enabled={u.easytier.enabled}
            onToggle={(v) => {
              setUnderlay('easytier', { enabled: v });
              if (v) window.setTimeout(() => void runDiag('easytier'), 700);
            }}
            status={diagStatus('easytier', u.easytier.enabled)}
            tone={diagTone('easytier', u.easytier.enabled)}
            expandable
            expanded={!!open.easytier}
            onExpand={() => toggleExpand('easytier')}
          >
            <div className="space-y-4">
              <div className="rounded-[10px] border border-line/70 bg-surface/55 p-3">
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-[11px] font-medium text-ink-2">连接模式</div>
                    <div className="mt-0.5 text-[9.5px] leading-relaxed text-ink-4">
                      默认使用转发模式，不创建虚拟网卡、不需要管理员权限。TUN 是可选增强。
                    </div>
                  </div>
                  <Badge tone={easy.noTun ? 'ok' : 'warn'}>
                    {easy.noTun ? '默认' : '可选'}
                  </Badge>
                </div>
                <div className="mt-3 grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    onClick={() => chooseEasyMode('forward')}
                    className={cn(
                      'rounded-[9px] border px-3 py-2.5 text-left transition-all',
                      easy.noTun
                        ? 'border-accent/60 bg-accent-soft/25 shadow-[0_0_0_1px_color-mix(in_oklab,var(--accent)_45%,transparent)]'
                        : 'border-line hover:border-line-2 hover:bg-surface-2/40',
                    )}
                  >
                    <div className="flex items-center gap-2">
                      <ArrowLeftRight size={13} className="text-accent" />
                      <span className="text-[11.5px] font-medium text-ink">转发模式</span>
                      <span className="ml-auto text-[9px] text-ok">推荐</span>
                    </div>
                    <div className="mt-1 text-[9.5px] leading-relaxed text-ink-4">
                      --no-tun · 免管理员 · 默认可被访问
                    </div>
                  </button>
                  <button
                    type="button"
                    onClick={() => chooseEasyMode('tun')}
                    className={cn(
                      'rounded-[9px] border px-3 py-2.5 text-left transition-all',
                      !easy.noTun
                        ? 'border-accent/60 bg-accent-soft/25 shadow-[0_0_0_1px_color-mix(in_oklab,var(--accent)_45%,transparent)]'
                        : 'border-line hover:border-line-2 hover:bg-surface-2/40',
                    )}
                  >
                    <div className="flex items-center gap-2">
                      <Network size={13} className="text-ink-3" />
                      <span className="text-[11.5px] font-medium text-ink">TUN 虚拟网卡</span>
                      <span className="ml-auto text-[9px] text-warn">需管理员</span>
                    </div>
                    <div className="mt-1 text-[9.5px] leading-relaxed text-ink-4">
                      双向虚拟 IP · 首次需 UAC 创建 WinTun
                    </div>
                  </button>
                </div>
                <div className="mt-2 truncate rounded-[6px] bg-inset/60 px-2 py-1 font-mono text-[8.5px] text-ink-4">
                  easytier-core -c easytier.toml{easy.noTun ? ' --no-tun' : ''}{easy.useSmoltcp ? ' --use-smoltcp' : ''}
                </div>
                <div className="mt-2 text-[9.5px] leading-relaxed text-ink-4">
                  {easy.noTun
                    ? '转发模式不会弹出 UAC；其他节点仍可通过虚拟 IP 访问本机。需要本机主动访问其他节点时，再切换 TUN 或配置端口转发/SOCKS5。'
                    : 'TUN 模式首次需要管理员权限创建 WinTun；不需要时可随时切回转发模式。'}
                </div>
              </div>
              <div>
                <div className="eyebrow mb-2">网络</div>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="网络名称">
                    <TextField
                      value={easy.networkName}
                      onCommit={(v) => setUnderlay('easytier', { networkName: v })}
                      className="w-full"
                      placeholder="meshdesk-home"
                    />
                  </Field>
                  <Field label="网络密钥">
                    <TextField
                      value={easy.networkSecret}
                      onCommit={(v) => setUnderlay('easytier', { networkSecret: v })}
                      className="w-full"
                      type="password"
                      placeholder="与对端一致"
                    />
                  </Field>
                  <Field label="公网节点" className="col-span-2" hint="多个节点用逗号分隔">
                    <TextField
                      value={easy.peers}
                      onCommit={(v) => setUnderlay('easytier', { peers: v })}
                      className="w-full"
                      placeholder="tcp://relay.example.com:11010"
                    />
                  </Field>
                  <Field label="本机虚拟 IP" hint="由设备码确定性生成，无需目录服务器">
                    <div className="flex h-8 items-center justify-between rounded-[8px] border border-line bg-surface px-2.5">
                      <span className="font-mono text-[10.5px] text-ink-2">
                        {easy.virtualIp || '未生成'}
                      </span>
                      <Badge tone="violet">派生</Badge>
                    </div>
                  </Field>
                  <Field label="主机名" hint="留空使用默认主机名">
                    <TextField
                      value={easy.hostname}
                      onCommit={(v) => setUnderlay('easytier', { hostname: v })}
                      className="w-full"
                      placeholder="meshdesk-host"
                    />
                  </Field>
                  <Field label="子网代理 CIDR" hint="例如 10.0.0.0/24">
                    <TextField
                      value={easy.subnetProxyCidr}
                      onCommit={(v) => setUnderlay('easytier', { subnetProxyCidr: v })}
                      className="w-full"
                      placeholder="10.0.0.0/24"
                    />
                  </Field>
                </div>
              </div>

              <div>
                <div className="flex items-center justify-between">
                  <div className="eyebrow mb-2">监听地址</div>
                  <button
                    onClick={addListener}
                    className="mb-2 flex items-center gap-1 text-[10px] font-medium text-ink-3 hover:text-accent"
                  >
                    <Plus size={11} />
                    添加
                  </button>
                </div>
                <div className="space-y-2">
                  {easy.listeners.map((listener, index) => (
                    <div key={`${index}-${listener.protocol}`} className="flex items-center gap-1.5">
                      <SelectField
                        value={listener.protocol}
                        onChange={(value) => updateListener(index, { protocol: value })}
                        className="w-[86px]"
                        options={[
                          { value: 'tcp', label: 'tcp' },
                          { value: 'udp', label: 'udp' },
                          { value: 'wg', label: 'wg' },
                        ]}
                      />
                      <TextField
                        value={listener.addr}
                        onCommit={(value) => updateListener(index, { addr: value })}
                        className="w-full flex-1"
                        mono
                      />
                      <TextField
                        value={listener.port}
                        type="number"
                        onCommit={(value) => {
                          const port = Number(value);
                          if (port > 0) updateListener(index, { port });
                        }}
                        className="w-[86px]"
                        mono
                      />
                      <button
                        onClick={() => removeListener(index)}
                        className="flex h-8 w-8 shrink-0 items-center justify-center rounded-[7px] text-ink-4 hover:bg-bad-soft hover:text-bad"
                        aria-label="删除监听地址"
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                  ))}
                </div>
              </div>

              <div>
                <div className="eyebrow mb-2">TUN 与限速</div>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="TUN 接口名称">
                    <TextField
                      value={easy.tunName}
                      onCommit={(v) => setUnderlay('easytier', { tunName: v })}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="MTU">
                    <TextField
                      value={easy.mtu}
                      type="number"
                      onCommit={(v) => {
                        const mtu = Number(v);
                        if (mtu >= 576 && mtu <= 9000) setUnderlay('easytier', { mtu });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="实例接收限速" hint="留空表示不限速">
                    <TextField
                      value={easy.instanceRecvLimit}
                      onCommit={(v) => setUnderlay('easytier', { instanceRecvLimit: v })}
                      className="w-full"
                      placeholder="例如 10MB"
                    />
                  </Field>
                </div>
              </div>

              <div>
                <div className="eyebrow mb-2">功能开关</div>
                <div className="grid grid-cols-2 gap-x-2 gap-y-1.5 sm:grid-cols-3">
                  <label
                    key="latencyFirst"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">开启延迟优先模式</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.latencyFirst)}
                      onChange={(value) => toggleEasy('latencyFirst', value)}
                    />
                  </label>
                  <label
                    key="useSmoltcp"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">使用用户态协议栈</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.useSmoltcp)}
                      onChange={(value) => toggleEasy('useSmoltcp', value)}
                    />
                  </label>
                  <label
                    key="disableIpv6"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用 IPv6</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableIpv6)}
                      onChange={(value) => toggleEasy('disableIpv6', value)}
                    />
                  </label>
                  <label
                    key="autoIpv6"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">自动获取公网 IPv6</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.autoIpv6)}
                      onChange={(value) => toggleEasy('autoIpv6', value)}
                    />
                  </label>
                  <label
                    key="enableKcpProxy"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">启用 KCP 代理</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.enableKcpProxy)}
                      onChange={(value) => toggleEasy('enableKcpProxy', value)}
                    />
                  </label>
                  <label
                    key="disableKcpInput"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用 KCP 输入</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableKcpInput)}
                      onChange={(value) => toggleEasy('disableKcpInput', value)}
                    />
                  </label>
                  <label
                    key="enableQuicProxy"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">启用 QUIC 代理</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.enableQuicProxy)}
                      onChange={(value) => toggleEasy('enableQuicProxy', value)}
                    />
                  </label>
                  <label
                    key="disableQuicInput"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用 QUIC 输入</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableQuicInput)}
                      onChange={(value) => toggleEasy('disableQuicInput', value)}
                    />
                  </label>
                  <label
                    key="disableP2p"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用 P2P</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableP2p)}
                      onChange={(value) => toggleEasy('disableP2p', value)}
                    />
                  </label>
                  <label
                    key="onlyP2p"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">仅 P2P</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.onlyP2p)}
                      onChange={(value) => toggleEasy('onlyP2p', value)}
                    />
                  </label>
                  <label
                    key="latencyP2p"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">延迟 P2P</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.latencyP2p)}
                      onChange={(value) => toggleEasy('latencyP2p', value)}
                    />
                  </label>
                  <label
                    key="usePhysicalInterface"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">仅使用物理网卡</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.usePhysicalInterface)}
                      onChange={(value) => toggleEasy('usePhysicalInterface', value)}
                    />
                  </label>
                  <label
                    key="enableExitNode"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">启用出口节点</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.enableExitNode)}
                      onChange={(value) => toggleEasy('enableExitNode', value)}
                    />
                  </label>
                  <label
                    key="relayAllPeerRpc"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">转发 RPC 包</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.relayAllPeerRpc)}
                      onChange={(value) => toggleEasy('relayAllPeerRpc', value)}
                    />
                  </label>
                  <label
                    key="needP2p"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">需要 P2P</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.needP2p)}
                      onChange={(value) => toggleEasy('needP2p', value)}
                    />
                  </label>
                  <label
                    key="multiThread"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">启用多线程</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.multiThread)}
                      onChange={(value) => toggleEasy('multiThread', value)}
                    />
                  </label>
                  <label
                    key="proxyForwardBySystem"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">系统转发</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.proxyForwardBySystem)}
                      onChange={(value) => toggleEasy('proxyForwardBySystem', value)}
                    />
                  </label>
                  <label
                    key="disableEncryption"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用加密</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableEncryption)}
                      onChange={(value) => toggleEasy('disableEncryption', value)}
                    />
                  </label>
                  <label
                    key="disableTcpHolePunching"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用 TCP 打洞</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableTcpHolePunching)}
                      onChange={(value) => toggleEasy('disableTcpHolePunching', value)}
                    />
                  </label>
                  <label
                    key="udpBroadcastRelay"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">UDP 广播中继</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.udpBroadcastRelay)}
                      onChange={(value) => toggleEasy('udpBroadcastRelay', value)}
                    />
                  </label>
                  <label
                    key="disableUpnp"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用 UPnP</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableUpnp)}
                      onChange={(value) => toggleEasy('disableUpnp', value)}
                    />
                  </label>
                  <label
                    key="disableSymHolePunching"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用对称 NAT 打洞</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableSymHolePunching)}
                      onChange={(value) => toggleEasy('disableSymHolePunching', value)}
                    />
                  </label>
                  <label
                    key="enableMagicDns"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">启用魔法 DNS</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.enableMagicDns)}
                      onChange={(value) => toggleEasy('enableMagicDns', value)}
                    />
                  </label>
                  <label
                    key="enablePrivateMode"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">启用私有模式</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.enablePrivateMode)}
                      onChange={(value) => toggleEasy('enablePrivateMode', value)}
                    />
                  </label>
                  <label
                    key="disableUdpHolePunching"
                    className="flex items-center justify-between gap-2 rounded-[7px] border border-line/50 bg-surface/50 px-2 py-[5px]"
                  >
                    <span className="text-[10px] leading-tight text-ink-3">禁用 UDP 打洞</span>
                    <Switch
                      size="sm"
                      checked={Boolean(easy.disableUdpHolePunching)}
                      onChange={(value) => toggleEasy('disableUdpHolePunching', value)}
                    />
                  </label>
                </div>
              </div>

              <div>
                <div className="eyebrow mb-2">门户与代理</div>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="VPN Portal">
                    <ToggleField
                      label="启用 VPN Portal"
                      checked={easy.vpnPortalEnabled}
                      onChange={(value) => setUnderlay('easytier', { vpnPortalEnabled: value })}
                    />
                  </Field>
                  <Field label="VPN Portal 配置" hint="WireGuard 客户端网段 / 监听地址">
                    <TextField
                      value={easy.vpnPortal}
                      onCommit={(v) => setUnderlay('easytier', { vpnPortal: v })}
                      className="w-full"
                      placeholder="10.14.14.0/24"
                    />
                  </Field>
                  <Field label="网络白名单">
                    <ToggleField
                      label="启用白名单"
                      checked={easy.networkWhitelistEnabled}
                      onChange={(value) =>
                        setUnderlay('easytier', { networkWhitelistEnabled: value })
                      }
                    />
                  </Field>
                  <Field label="白名单网络" hint="逗号分隔的 CIDR">
                    <TextField
                      value={easy.networkWhitelist}
                      onCommit={(v) => setUnderlay('easytier', { networkWhitelist: v })}
                      className="w-full"
                      placeholder="10.0.0.0/8, 192.168.0.0/16"
                    />
                  </Field>
                  <Field label="自定义路由">
                    <ToggleField
                      label="启用自定义路由"
                      checked={easy.customRoutesEnabled}
                      onChange={(value) =>
                        setUnderlay('easytier', { customRoutesEnabled: value })
                      }
                    />
                  </Field>
                  <Field label="路由规则" hint="CIDR -> 网关，逗号分隔">
                    <TextField
                      value={easy.customRoutes}
                      onCommit={(v) => setUnderlay('easytier', { customRoutes: v })}
                      className="w-full"
                      placeholder="10.0.0.0/24 -> 10.126.3.1"
                    />
                  </Field>
                  <Field label="SOCKS5 服务器">
                    <ToggleField
                      label="启用 SOCKS5"
                      checked={easy.socks5Enabled}
                      onChange={(value) => setUnderlay('easytier', { socks5Enabled: value })}
                    />
                  </Field>
                  <Field label="SOCKS5 端口">
                    <TextField
                      value={easy.socks5Port}
                      type="number"
                      onCommit={(v) => {
                        const port = Number(v);
                        if (port > 0) setUnderlay('easytier', { socks5Port: port });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="SOCKS5 用户名">
                    <TextField
                      value={easy.socks5Username}
                      onCommit={(v) => setUnderlay('easytier', { socks5Username: v })}
                      className="w-full"
                      placeholder="可选"
                    />
                  </Field>
                  <Field label="SOCKS5 密码">
                    <TextField
                      value={easy.socks5Password}
                      onCommit={(v) => setUnderlay('easytier', { socks5Password: v })}
                      className="w-full"
                      type="password"
                      placeholder="可选"
                    />
                  </Field>
                  <Field label="出口节点列表" hint="逗号分隔的 IP">
                    <TextField
                      value={easy.exitNodes}
                      onCommit={(v) => setUnderlay('easytier', { exitNodes: v })}
                      className="w-full"
                      placeholder="192.168.8.8"
                    />
                  </Field>
                  <Field label="监听映射" hint="端口映射规则">
                    <TextField
                      value={easy.listenMapping}
                      onCommit={(v) => setUnderlay('easytier', { listenMapping: v })}
                      className="w-full"
                      placeholder="tcp://127.0.0.1:21118/10.126.3.7:21118"
                    />
                  </Field>
                  <Field label="端口转发" className="col-span-2" hint="proto://本机绑定地址/虚拟网目标地址；无 TUN 时可用它主动访问">
                    <TextField
                      value={easy.portForward}
                      onCommit={(v) => setUnderlay('easytier', { portForward: v })}
                      className="w-full"
                      placeholder="tcp://127.0.0.1:21118/10.126.3.7:21118"
                    />
                  </Field>
                  <Field label="访问控制" className="col-span-2" hint="允许/拒绝的 CIDR 或对端">
                    <TextField
                      value={easy.accessControl}
                      onCommit={(v) => setUnderlay('easytier', { accessControl: v })}
                      className="w-full"
                      placeholder="allow 10.126.0.0/16"
                    />
                  </Field>
                </div>
              </div>

              <div className="flex items-start gap-2">
                <div className="min-w-0 flex-1">
                  <SettingsNote icon={<Info size={10.5} />}>
                    以上字段与 EasyTier 高级设置对齐。MeshDesk 内置 easytier-core，启用后自动写入 TOML 并启动；
                    修改配置会自动重启。首次创建 WinTun 适配器需要管理员权限。
                  </SettingsNote>
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<Copy size={12} />}
                  className="shrink-0"
                  onClick={copyEasyTierConfig}
                >
                  复制 easytier.toml
                </Button>
              </div>
              {u.easytier.noTun && (
                <SettingsNote icon={<Info size={10.5} />} tone="neutral">
                  转发模式：本机不创建虚拟网卡，也不会请求管理员权限；其他节点仍可通过虚拟 IP
                  访问本机。本机不能主动访问其他节点，需要反向连接时请切换 TUN、端口转发或 SOCKS5。
                </SettingsNote>
              )}
              {underlayRuntime?.easytier.error && (
                <div className="mt-2 flex items-start gap-2">
                  <div className="min-w-0 flex-1">
                    <SettingsNote icon={<Zap size={10.5} />} tone="warn">
                      {underlayRuntime.easytier.error}
                      <br />
                      {easy.noTun
                        ? '当前是转发模式，不会请求管理员权限；请检查 EasyTier 日志或中继节点。'
                        : 'TUN 模式需要管理员权限；也可以切回转发模式，以 --no-tun 免管理员运行。'}
                    </SettingsNote>
                  </div>
                  {!easy.noTun && (
                    <Button
                      size="sm"
                      variant="secondary"
                      loading={elevating}
                      onClick={() => void startElevated()}
                      className="shrink-0"
                    >
                      管理员启动
                    </Button>
                  )}

                </div>
              )}
              <UnderlayDiagnostics
                kind="easytier"
                state={diag.easytier}
                onRun={() => void runDiag('easytier')}
              />
            </div>
          </UnderlayRow>
          <UnderlayRow
            priority={5}
            icon={<Waypoints size={14} />}
            title="N2N"
            description="sidecar 虚拟局域网 · 10.127.0.0/16"
            enabled={u.n2n.enabled}
            onToggle={(v) => {
              setUnderlay('n2n', { enabled: v });
              if (v) window.setTimeout(() => void runDiag('n2n'), 700);
            }}
            status={diagStatus('n2n', u.n2n.enabled)}
            tone={diagTone('n2n', u.n2n.enabled)}
            expandable
            expanded={!!open.n2n}
            onExpand={() => toggleExpand('n2n')}
          >
            <div className="grid grid-cols-2 gap-3">
              <Field label="Community">
                <TextField
                  value={u.n2n.community}
                  onCommit={(v) => setUnderlay('n2n', { community: v })}
                  className="w-full"
                />
              </Field>
              <Field label="密钥">
                <TextField
                  value={u.n2n.key}
                  onCommit={(v) => setUnderlay('n2n', { key: v })}
                  className="w-full"
                  type="password"
                />
              </Field>
              <Field label="Supernode" className="col-span-2">
                <TextField
                  value={u.n2n.supernode}
                  onCommit={(v) => setUnderlay('n2n', { supernode: v })}
                  className="w-full"
                  placeholder="supernode.example.com:7777"
                />
              </Field>
              <Field label="本机虚拟 IP" className="col-span-2">
                <div className="flex h-8 items-center justify-between rounded-[8px] border border-line bg-surface px-2.5">
                  <span className="font-mono text-[10.5px] text-ink-2">{u.n2n.virtualIp || '未生成'}</span>
                  <Badge tone="warn">派生</Badge>
                </div>
              </Field>
            </div>
            <UnderlayDiagnostics
              kind="n2n"
              state={diag.n2n}
              onRun={() => void runDiag('n2n')}
            />
          </UnderlayRow>
          <UnderlayRow
            priority={6}
            icon={<ArrowLeftRight size={14} />}
            title="FRP 映射"
            description="通过 frps 映射端口；支持 Token、TLS、KCP/QUIC 与健康检查"
            enabled={u.frp.enabled}
            onToggle={(v) => {
              setUnderlay('frp', { enabled: v });
              if (v) window.setTimeout(() => void runDiag('frp'), 700);
            }}
            status={u.frp.enabled && !u.frp.server ? '未配置' : diagStatus('frp', u.frp.enabled)}
            tone={diagTone('frp', u.frp.enabled)}
            expandable
            expanded={!!open.frp}
            onExpand={() => toggleExpand('frp')}
          >
            <div className="space-y-4">
              <div>
                <div className="eyebrow mb-2">服务器</div>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="frps 地址">
                    <TextField
                      value={u.frp.server}
                      onCommit={(v) => setUnderlay('frp', { server: v })}
                      className="w-full"
                      placeholder="frps.example.com"
                    />
                  </Field>
                  <Field label="frps 端口">
                    <TextField
                      value={u.frp.serverPort}
                      type="number"
                      onCommit={(v) => {
                        const n = Number(v);
                        if (n > 0) setUnderlay('frp', { serverPort: n });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="认证 Token">
                    <TextField
                      value={u.frp.token}
                      onCommit={(v) => setUnderlay('frp', { token: v })}
                      className="w-full"
                      type="password"
                      placeholder="与 frps 一致"
                    />
                  </Field>
                  <Field label="用户">
                    <TextField
                      value={u.frp.user}
                      onCommit={(v) => setUnderlay('frp', { user: v })}
                      className="w-full"
                      placeholder="可选"
                    />
                  </Field>
                </div>
              </div>

              <div>
                <div className="eyebrow mb-2">传输</div>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="传输协议">
                    <SelectField
                      value={u.frp.protocol}
                      onChange={(v) => setUnderlay('frp', { protocol: v })}
                      className="w-full"
                      options={[
                        { value: 'tcp', label: 'TCP' },
                        { value: 'kcp', label: 'KCP（弱网）' },
                        { value: 'quic', label: 'QUIC' },
                        { value: 'websocket', label: 'WebSocket' },
                        { value: 'wss', label: 'WSS（TLS）' },
                      ]}
                    />
                  </Field>
                  <Field label="TLS">
                    <ToggleField
                      label="启用 TLS"
                      checked={u.frp.tlsEnabled}
                      onChange={(v) => setUnderlay('frp', { tlsEnabled: v })}
                    />
                  </Field>
                  {u.frp.tlsEnabled && (
                    <>
                      <Field label="TLS 服务器名" hint="SNI，留空使用 frps 地址">
                        <TextField
                          value={u.frp.tlsServerName}
                          onCommit={(v) => setUnderlay('frp', { tlsServerName: v })}
                          className="w-full"
                          placeholder="frps.example.com"
                        />
                      </Field>
                      <Field label="CA 文件">
                        <TextField
                          value={u.frp.tlsCaFile}
                          onCommit={(v) => setUnderlay('frp', { tlsCaFile: v })}
                          className="w-full"
                          placeholder="C:\\certs\\ca.pem"
                        />
                      </Field>
                      <Field label="客户端证书">
                        <TextField
                          value={u.frp.tlsCertFile}
                          onCommit={(v) => setUnderlay('frp', { tlsCertFile: v })}
                          className="w-full"
                          placeholder="C:\\certs\\client.pem"
                        />
                      </Field>
                      <Field label="客户端私钥">
                        <TextField
                          value={u.frp.tlsKeyFile}
                          onCommit={(v) => setUnderlay('frp', { tlsKeyFile: v })}
                          className="w-full"
                          type="password"
                          placeholder="C:\\certs\\client.key"
                        />
                      </Field>
                    </>
                  )}
                </div>
              </div>

              <div>
                <div className="eyebrow mb-2">代理</div>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="代理名称">
                    <TextField
                      value={u.frp.proxyName}
                      onCommit={(v) => setUnderlay('frp', { proxyName: v })}
                      className="w-full"
                    />
                  </Field>
                  <Field label="本地 IP">
                    <TextField
                      value={u.frp.localIp}
                      onCommit={(v) => setUnderlay('frp', { localIp: v })}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="本地端口" hint="本机 MeshDesk 监听端口">
                    <TextField
                      value={u.frp.localPort}
                      type="number"
                      onCommit={(v) => {
                        const n = Number(v);
                        if (n > 0) setUnderlay('frp', { localPort: n });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="远端映射端口" hint="冲突时自动 +1 重试">
                    <TextField
                      value={u.frp.remotePort}
                      type="number"
                      onCommit={(v) => {
                        const n = Number(v);
                        if (n > 0) setUnderlay('frp', { remotePort: n });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="传输加密">
                    <ToggleField
                      label="启用"
                      checked={u.frp.useEncryption}
                      onChange={(v) => setUnderlay('frp', { useEncryption: v })}
                    />
                  </Field>
                  <Field label="传输压缩">
                    <ToggleField
                      label="启用"
                      checked={u.frp.useCompression}
                      onChange={(v) => setUnderlay('frp', { useCompression: v })}
                    />
                  </Field>
                  <Field label="带宽限制" hint="如 1MB / 800KB，留空不限制">
                    <TextField
                      value={u.frp.bandwidthLimit}
                      onCommit={(v) => setUnderlay('frp', { bandwidthLimit: v })}
                      className="w-full"
                      placeholder="1MB"
                    />
                  </Field>
                  <Field label="健康检查">
                    <SelectField
                      value={u.frp.healthCheckType}
                      onChange={(v) => setUnderlay('frp', { healthCheckType: v })}
                      className="w-full"
                      options={[
                        { value: 'tcp', label: 'TCP' },
                        { value: 'http', label: 'HTTP' },
                        { value: 'none', label: '不检查' },
                      ]}
                    />
                  </Field>
                  <Field label="健康检查超时（秒）">
                    <TextField
                      value={u.frp.healthCheckTimeoutSeconds}
                      type="number"
                      onCommit={(v) => {
                        const n = Number(v);
                        if (n > 0) setUnderlay('frp', { healthCheckTimeoutSeconds: n });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="最大失败次数">
                    <TextField
                      value={u.frp.healthCheckMaxFailed}
                      type="number"
                      onCommit={(v) => {
                        const n = Number(v);
                        if (n > 0) setUnderlay('frp', { healthCheckMaxFailed: n });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="检查间隔（秒）">
                    <TextField
                      value={u.frp.healthCheckIntervalSeconds}
                      type="number"
                      onCommit={(v) => {
                        const n = Number(v);
                        if (n > 0) setUnderlay('frp', { healthCheckIntervalSeconds: n });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                </div>
              </div>

              <div>
                <div className="eyebrow mb-2">日志</div>
                <div className="grid grid-cols-3 gap-3">
                  <Field label="级别">
                    <SelectField
                      value={u.frp.logLevel}
                      onChange={(v) => setUnderlay('frp', { logLevel: v })}
                      className="w-full"
                      options={[
                        { value: 'trace', label: 'trace' },
                        { value: 'debug', label: 'debug' },
                        { value: 'info', label: 'info' },
                        { value: 'warn', label: 'warn' },
                        { value: 'error', label: 'error' },
                      ]}
                    />
                  </Field>
                  <Field label="保留天数">
                    <TextField
                      value={u.frp.logMaxDays}
                      type="number"
                      onCommit={(v) => {
                        const n = Number(v);
                        if (n >= 0) setUnderlay('frp', { logMaxDays: n });
                      }}
                      className="w-full"
                      mono
                    />
                  </Field>
                  <Field label="输出">
                    <SelectField
                      value={u.frp.logTo}
                      onChange={(v) => setUnderlay('frp', { logTo: v })}
                      className="w-full"
                      options={[
                        { value: 'console', label: '控制台' },
                        { value: 'file', label: '文件' },
                        { value: 'console,file', label: '控制台 + 文件' },
                      ]}
                    />
                  </Field>
                </div>
              </div>

              <div className="flex items-start gap-2">
                <div className="min-w-0 flex-1">
                  <SettingsNote icon={<Info size={10.5} />}>
                    以上参数会写入 frpc.toml。MeshDesk 不会自动启动 frpc；请用“诊断连接”检查 frps 可达性、
                    frpc 进程与本机监听端口。
                  </SettingsNote>
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<Copy size={12} />}
                  className="shrink-0"
                  onClick={copyFrpConfig}
                >
                  复制 frpc.toml
                </Button>
              </div>
              <UnderlayDiagnostics
                kind="frp"
                state={diag.frp}
                onRun={() => void runDiag('frp')}
              />
            </div>
          </UnderlayRow>
          <UnderlayRow
            priority={7}
            icon={<Server size={14} />}
            title="信令与中继"
            description="打洞协调；失败时走中继（限速 20 Mbps）"
            enabled={u.server.enabled}
            onToggle={(v) => {
              setUnderlay('server', { enabled: v });
              if (v) window.setTimeout(() => void runDiag('server'), 700);
            }}
            status={u.server.enabled && !u.server.url ? '未配置' : diagStatus('server', u.server.enabled)}
            tone={diagTone('server', u.server.enabled)}
            expandable
            expanded={!!open.server}
            onExpand={() => toggleExpand('server')}
            last
          >
            <div className="grid grid-cols-2 gap-3">
              <Field label="服务器地址" className="col-span-2">
                <TextField
                  value={u.server.url}
                  onCommit={(v) => setUnderlay('server', { url: v })}
                  className="w-full"
                  placeholder="wss://signal.example.com/v1/signal"
                />
              </Field>
              <Field label="访问令牌" hint="可选，Bearer 认证">
                <TextField
                  value={u.server.token}
                  onCommit={(v) => setUnderlay('server', { token: v })}
                  className="w-full"
                  type="password"
                />
              </Field>
              <div className="flex items-end">
                <UnderlayDiagnostics
                  kind="server"
                  state={diag.server}
                  onRun={() => void runDiag('server')}
                />
              </div>
            </div>
            <SettingsNote icon={<Zap size={10.5} />}>
              服务端是独立程序（server/md-server），不随客户端启动；只负责“找不到对方”时的协调，
              客户端在服务器不可达时会静默降级到直连、局域网与虚拟局域网。
            </SettingsNote>
          </UnderlayRow>
        </div>
      </SettingsCard>

      <SettingsCard title="选路策略" description="这些行为固定生效，以保证弱网下可用。">
        <SettingRow
          title="并发探测"
          description="所有已启用路径同时解析，300ms 内收集候选，Happy Eyeballs 错开 250ms。"
          control={<Badge tone="neutral">300 ms</Badge>}
        />
        <SettingRow
          title="会话中探测"
          description="每 5 秒测量 RTT 与丢包，连续 3 次劣化自动切换备用路径。"
          control={<Badge tone="neutral">5 s</Badge>}
        />
        <SettingRow
          title="最近地址缓存"
          description="成功路径保留 7 天，下次连接优先复用。"
          control={<Badge tone="neutral">7 天</Badge>}
          last
        />
      </SettingsCard>
    </div>
  );
}
