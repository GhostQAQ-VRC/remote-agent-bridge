import type {
  AppEvent,
  AppSnapshot,
  ConnectOptions,
  DeviceRecord,
  KeyInput,
  LanPeer,
  PointerBatch,
  RecentEntry,
  SessionState,
  Settings,
  SshEvent,
  TrustedDevice,
  UnderlayDiag,
  UpdateInfo,
} from './types';

const now = Date.now();
const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

const defaultSettings: Settings = {
  deviceName: '林间工作站',
  theme: 'light',
  accent: 'clay',
  uiStyle: 'claude',
  language: 'zh',
  port: 21118,
  lanDiscovery: true,
  hostEnabled: true,
  clipboardDefault: true,
  autoRejectOnLock: true,
  quality: 'balanced',
  codec: 'auto',
  fpsMode: 'fixed',
  maxFps: 60,
  sshQuickCommands: ['ls -la', 'pwd', 'df -h', 'uname -a', 'top'],
  sshProfiles: [],
  reduceMotion: false,
  startWithWindows: false,
  minimizeToTray: true,
  mcpEnabled: false,
  mcpPort: 21119,
  mcpToken: 'mcp_dev_7f3a9c2e5b8d41a6',
  mcpAllowRemote: false,
  mcpAllowRead: true,
  mcpAllowWrite: false,
  mcpAllowShell: false,
  mcpAllowInput: false,
  mcpAllowScreen: true,
  mcpAllowClipboardWrite: false,
  mcpWorkspace: 'C:\Users\DMSSD',
  underlays: {
    lan: { enabled: true },
    ipv6: { enabled: true },
    easytier: {
      enabled: false,
      networkName: 'meshdesk-home',
      networkSecret: '',
      peers: 'tcp://relay.example.com:11010',
      virtualIp: '10.126.77.14',
      hostname: '',
      subnetProxyCidr: '',
      vpnPortalEnabled: false,
      vpnPortal: '',
      listeners: [
        { protocol: 'tcp', addr: '0.0.0.0', port: 11010 },
        { protocol: 'udp', addr: '0.0.0.0', port: 11010 },
        { protocol: 'wg', addr: '0.0.0.0', port: 11011 },
      ],
      tunName: 'et_7_jmoh',
      mtu: 1380,
      instanceRecvLimit: '',
      networkWhitelistEnabled: false,
      networkWhitelist: '',
      customRoutesEnabled: false,
      customRoutes: '',
      socks5Enabled: false,
      socks5Port: 1080,
      socks5Username: '',
      socks5Password: '',
      exitNodes: '',
      listenMapping: '',
      latencyFirst: true,
      useSmoltcp: true,
      disableIpv6: false,
      autoIpv6: false,
      enableKcpProxy: false,
      disableKcpInput: false,
      enableQuicProxy: false,
      disableQuicInput: false,
      disableP2p: false,
      onlyP2p: false,
      latencyP2p: false,
      usePhysicalInterface: false,
      noTun: true,
      tunChoiceMade: true,
      enableExitNode: false,
      relayAllPeerRpc: false,
      needP2p: false,
      multiThread: true,
      proxyForwardBySystem: false,
      disableEncryption: false,
      disableTcpHolePunching: false,
      udpBroadcastRelay: false,
      disableUpnp: false,
      disableSymHolePunching: false,
      enableMagicDns: true,
      enablePrivateMode: false,
      disableUdpHolePunching: false,
      portForward: '',
      accessControl: '',
    },
    n2n: {
      enabled: false,
      community: 'meshdesk',
      key: '',
      supernode: 'supernode.example.com:7777',
      virtualIp: '10.127.77.14',
    },
    frp: {
      enabled: false,
      server: '',
      serverPort: 7000,
      remotePort: 21119,
      token: '',
      user: '',
      protocol: 'tcp',
      tlsEnabled: false,
      tlsServerName: '',
      tlsCaFile: '',
      tlsCertFile: '',
      tlsKeyFile: '',
      proxyName: 'meshdesk',
      localIp: '127.0.0.1',
      localPort: 21118,
      useEncryption: true,
      useCompression: true,
      bandwidthLimit: '',
      healthCheckType: 'tcp',
      healthCheckTimeoutSeconds: 3,
      healthCheckMaxFailed: 1,
      healthCheckIntervalSeconds: 10,
      logLevel: 'info',
      logMaxDays: 3,
      logTo: 'console',
    },
    server: { enabled: false, url: '', token: '' },
  },
};

const devices: DeviceRecord[] = [
  {
    code: 'P3LD7Y-8C2VKQ-9M5N7A',
    name: 'MacBook Pro',
    platform: 'macos',
    trusted: true,
    online: true,
    lastSeenAt: now - 4 * MIN,
    lastRoute: 'lan',
    lastAddr: '192.168.1.24:21118',
    rttMs: 9,
    favorite: true,
  },
  {
    code: 'R8TN4J-6K2WYM-9C5H3B',
    name: '书房台式机',
    platform: 'windows',
    trusted: true,
    online: true,
    lastSeenAt: now - 26 * MIN,
    lastRoute: 'lan',
    lastAddr: '192.168.1.31:21118',
    rttMs: 3,
    favorite: true,
  },
  {
    code: 'W2FH6Q-9M4XRP-7K3N8D',
    name: '家里的 Linux 小主机',
    platform: 'linux',
    trusted: true,
    online: false,
    lastSeenAt: now - 2 * DAY - 3 * HOUR,
    lastRoute: 'easytier',
    lastAddr: '10.126.3.9:21118',
    rttMs: 38,
  },
];

const history: RecentEntry[] = [
  {
    id: 'h1',
    code: 'P3LD7Y-8C2VKQ-9M5N7A',
    name: 'MacBook Pro',
    platform: 'macos',
    route: 'lan',
    addr: '192.168.1.24:21118',
    at: now - 42 * MIN,
    durationMs: 34 * MIN + 12_000,
    status: 'ok',
    width: 2560,
    height: 1600,
  },
  {
    id: 'h2',
    code: 'R8TN4J-6K2WYM-9C5H3B',
    name: '书房台式机',
    platform: 'windows',
    route: 'lan',
    addr: '192.168.1.31:21118',
    at: now - 1 * DAY - 2 * HOUR,
    durationMs: 1 * HOUR + 8 * MIN,
    status: 'ok',
    width: 1920,
    height: 1080,
  },
  {
    id: 'h3',
    code: 'W2FH6Q-9M4XRP-7K3N8D',
    name: '家里的 Linux 小主机',
    platform: 'linux',
    route: 'easytier',
    addr: '10.126.3.9:21118',
    at: now - 2 * DAY - 3 * HOUR,
    durationMs: 12 * MIN + 40_000,
    status: 'ok',
    width: 1920,
    height: 1080,
  },
  {
    id: 'h4',
    name: '192.168.1.77:21118',
    platform: 'windows',
    route: 'direct',
    addr: '192.168.1.77:21118',
    at: now - 4 * DAY,
    durationMs: 0,
    status: 'failed',
  },
  {
    id: 'h5',
    code: 'P3LD7Y-8C2VKQ-9M5N7A',
    name: 'MacBook Pro',
    platform: 'macos',
    route: 'ipv6',
    addr: '[2408:8207:1f3a::2c]:21118',
    at: now - 6 * DAY,
    durationMs: 22 * MIN,
    status: 'ok',
    width: 2560,
    height: 1600,
  },
];

const lanPeers: LanPeer[] = [
  {
    code: 'P3LD7Y-8C2VKQ-9M5N7A',
    name: 'MacBook Pro',
    platform: 'macos',
    addr: '192.168.1.24:21118',
    rttMs: 9,
  },
  {
    code: 'Y6KC2V-8WQ4PL-3T7M9E',
    name: '客厅 HTPC',
    platform: 'linux',
    addr: '192.168.1.42:21118',
    rttMs: 6,
  },
];

const trusted: TrustedDevice[] = [
  {
    code: 'P3LD7Y-8C2VKQ-9M5N7A',
    name: 'MacBook Pro',
    platform: 'macos',
    trustedAt: now - 30 * DAY,
    fingerprint: '91:3A:7F:2C:88:0D',
  },
  {
    code: 'R8TN4J-6K2WYM-9C5H3B',
    name: '书房台式机',
    platform: 'windows',
    trustedAt: now - 12 * DAY,
    fingerprint: '3E:2B:AC:71:06:9F',
  },
];

function baseSnapshot(): AppSnapshot {
  return {
    identity: {
      name: defaultSettings.deviceName,
      code: 'K7QM4X-2W9TAN-B4H6JR',
      fingerprint: 'A4:2F:9C:31:DE:75',
      platform: 'windows',
      publicKey: 'MCowBQYDK2VwAyEA7l6v0Vt1J0u9KcZ4Gm8Q2xN5pR7sT3wY6aB1cD0eF8h',
    },
    settings: structuredClone(defaultSettings),
    host: {
      listening: true,
      port: 21118,
      passwordSet: true,
      sessions: [],
    },
    session: null,
    devices,
    history,
    lanPeers,
    trusted,
    mcp: {
      running: false,
      port: defaultSettings.mcpPort,
      url: `http://127.0.0.1:${defaultSettings.mcpPort}/mcp`,
      token: defaultSettings.mcpToken,
      bridgePath: 'md-mcp.exe',
      tools: [],
      audit: [],
      remote: null,
      error: null,
      workspace: defaultSettings.mcpWorkspace,
    },
    sshSessions: 0,
    underlayRuntime: {
      easytier: { running: false, error: 'EasyTier sidecar not running' },
      n2n: { running: false },
      frp: { running: false },
    },
    version: '0.3.8 (dev)',
    firstRun: false,
  };
}

type Listener = (s: AppSnapshot) => void;
type EventListener = (e: AppEvent) => void;

class MockBridge {
  kind = 'mock' as const;
  private snapshot: AppSnapshot = baseSnapshot();
  private listeners = new Set<Listener>();
  private eventListeners = new Set<EventListener>();
  private timers: number[] = [];
  private pendingPassword: string | null = null;

  constructor() {
    const params = new URLSearchParams(window.location.search);
    const preview = params.get('preview');
    if (params.get('theme') === 'dark') {
      this.snapshot.settings.theme = 'dark';
    }
    const accent = params.get('accent');
    if (accent && ['clay', 'sage', 'ocean', 'plum', 'amber', 'slate'].includes(accent)) {
      this.snapshot.settings.accent = accent as Settings['accent'];
    }
    const uiStyle = params.get('style');
    if (uiStyle && ['claude', 'modern', 'editorial', 'soft'].includes(uiStyle)) {
      this.snapshot.settings.uiStyle = uiStyle as Settings['uiStyle'];
    }
    if (preview === 'onboarding') {
      this.snapshot.firstRun = true;
      this.snapshot.settings.hostEnabled = false;
      this.snapshot.host.listening = false;
    }
    if (preview === 'dark') {
      this.snapshot.settings.theme = 'dark';
    }
    if (preview === 'password' || preview === 'hostauth' || preview === 'session' || preview === 'connecting') {
      setTimeout(() => this.runPreview(preview), 400);
    }
  }

  private runPreview(preview: string) {
    if (preview === 'password') {
      this.emitEvent({
        type: 'password-required',
        peer: { code: 'P3LD7Y-8C2VKQ-9M5N7A', name: 'MacBook Pro', platform: 'macos' },
        sas: '482 917',
      });
      this.snapshot.session = {
        id: 'preview-1',
        phase: 'authenticating',
        direction: 'outgoing',
        peer: { code: 'P3LD7Y-8C2VKQ-9M5N7A', name: 'MacBook Pro', platform: 'macos', sas: '482 917' },
        viewOnly: false,
        clipboard: true,
        displays: [],
        displayId: 0,
      };
      this.emitState();
    }
    if (preview === 'hostauth') {
      this.emitEvent({
        type: 'host-auth',
        request: {
          id: 'req-1',
          peer: { code: 'W2FH6Q-9M4XRP-7K3N8D', name: '家里的 Linux 小主机', platform: 'linux' },
          sas: '613 284',
          permission: 'control',
          address: '10.126.3.9:21118',
        },
      });
    }
    if (preview === 'connecting' || preview === 'session') {
      void this.connect('P3LD7Y-8C2VKQ-9M5N7A', {
        method: 'auto',
        password: preview === 'session' ? 'preview' : undefined,
      });
    }
  }

  async getState(): Promise<AppSnapshot> {
    return this.snapshot;
  }

  onState(cb: Listener): () => void {
    this.listeners.add(cb);
    cb(this.snapshot);
    return () => this.listeners.delete(cb);
  }

  onEvent(cb: EventListener): () => void {
    this.eventListeners.add(cb);
    return () => this.eventListeners.delete(cb);
  }

  private emitState() {
    const snap = structuredClone(this.snapshot);
    this.listeners.forEach((l) => l(snap));
  }

  private emitEvent(e: AppEvent) {
    this.eventListeners.forEach((l) => l(e));
  }

  private setSession(session: SessionState | null) {
    this.snapshot.session = session;
    this.emitState();
  }

  private later(fn: () => void, ms: number) {
    const t = window.setTimeout(fn, ms);
    this.timers.push(t);
    return t;
  }

  private clearTimers() {
    this.timers.forEach((t) => window.clearTimeout(t));
    this.timers = [];
  }

  async setSettings(settings: Settings): Promise<AppSnapshot> {
    const wasEnabled = this.snapshot.settings.hostEnabled;
    this.snapshot.settings = structuredClone(settings);
    this.snapshot.identity.name = settings.deviceName;
    this.snapshot.host.port = settings.port;
    if (settings.hostEnabled !== wasEnabled) {
      this.snapshot.host.listening = settings.hostEnabled;
    }
    this.emitState();
    return this.snapshot;
  }

  async setDeviceName(name: string): Promise<void> {
    this.snapshot.identity.name = name;
    this.snapshot.settings.deviceName = name;
    this.emitState();
  }

  async setPassword(_password: string): Promise<void> {
    this.snapshot.host.passwordSet = true;
    this.emitState();
  }

  async finishSetup(name: string, password?: string): Promise<void> {
    this.snapshot.identity.name = name;
    this.snapshot.settings.deviceName = name;
    if (password) {
      this.snapshot.host.passwordSet = true;
      this.snapshot.settings.hostEnabled = true;
      this.snapshot.host.listening = true;
    } else {
      this.snapshot.settings.hostEnabled = false;
      this.snapshot.host.listening = false;
    }
    this.snapshot.firstRun = false;
    this.emitState();
  }

  async clearPassword(): Promise<void> {
    this.snapshot.host.passwordSet = false;
    this.emitState();
  }

  async startHost(): Promise<void> {
    this.snapshot.host.listening = true;
    this.snapshot.settings.hostEnabled = true;
    this.emitState();
  }

  async stopHost(): Promise<void> {
    this.snapshot.host.listening = false;
    this.snapshot.settings.hostEnabled = false;
    this.emitState();
  }

  async connect(target: string, opts: ConnectOptions): Promise<void> {
    this.clearTimers();
    const peerName =
      this.snapshot.devices.find((d) => d.code === target)?.name ??
      this.snapshot.lanPeers.find((d) => d.code === target)?.name ??
      (target.includes(':') ? target : target);
    const platform =
      this.snapshot.devices.find((d) => d.code === target)?.platform ?? 'windows';
    const base: SessionState = {
      id: `mock-${Date.now()}`,
      phase: 'resolving',
      direction: 'outgoing',
      peer: { code: target, name: peerName, platform },
      viewOnly: opts.viewOnly ?? false,
      clipboard: this.snapshot.settings.clipboardDefault,
      displays: [],
      displayId: 0,
      candidates: [
        { kind: 'cache', label: '最近地址', addr: '192.168.1.24:21118', state: 'pending' },
        { kind: 'lan', label: '局域网发现', addr: '192.168.1.24:21118', state: 'pending' },
        { kind: 'ipv6', label: 'IPv6 直连', addr: '[2408:8207:1f3a::2c]:21118', state: 'pending' },
        { kind: 'easytier', label: 'EasyTier', addr: '10.126.3.9:21118', state: 'pending' },
        { kind: 'relay', label: '中继', addr: 'relay.meshdesk.net', state: 'pending' },
      ],
    };
    this.setSession(base);

    const advance = (ms: number, fn: () => void) => this.later(fn, ms);
    advance(450, () => {
      if (!this.snapshot.session) return;
      const s = this.snapshot.session;
      s.phase = 'connecting';
      if (s.candidates) s.candidates[0].state = 'ok';
      if (s.candidates) s.candidates[0].rttMs = 9;
      this.setSession(s);
    });
    advance(900, () => {
      if (!this.snapshot.session) return;
      const s = this.snapshot.session;
      if (s.candidates) {
        s.candidates[1].state = 'probing';
        s.candidates[2].state = 'skipped';
        s.candidates[3].state = 'skipped';
        s.candidates[4].state = 'skipped';
      }
      this.setSession(s);
    });
    advance(1650, () => {
      if (!this.snapshot.session) return;
      const s = this.snapshot.session;
      if (s.candidates) s.candidates[1].state = 'ok';
      this.setSession(s);
    });
    advance(1950, () => {
      if (!this.snapshot.session) return;
      if (opts.password === undefined && this.snapshot.host.passwordSet) {
        const s = this.snapshot.session;
        s.phase = 'authenticating';
        s.peer.sas = '482 917';
        this.setSession(s);
        this.emitEvent({
          type: 'password-required',
          peer: { ...s.peer },
          sas: '482 917',
        });
        return;
      }
      this.finishConnect();
    });
  }

  private finishConnect() {
    const s = this.snapshot.session;
    if (!s) return;
    s.phase = 'connected';
    s.route = {
      kind: 'lan',
      label: '局域网',
      addr: '192.168.1.24:21118',
      rttMs: 9,
    };
    s.startedAt = Date.now();
    s.displays = [
      { id: 0, x: 0, y: 0, w: 1920, h: 1080, scale: 1, name: '内置显示器', primary: true },
    ];
    s.displayId = 0;
    s.stats = {
      fps: 58,
      kbps: 2380,
      rttMs: 9,
      width: 1920,
      height: 1080,
      codec: 'H.264',
      encoder: 'gpu',
      frames: 0,
    };
    this.setSession(s);
    const tick = () => {
      const cur = this.snapshot.session;
      if (!cur || cur.phase !== 'connected' || !cur.stats) return;
      cur.stats.frames += Math.round(56 + Math.random() * 4);
      cur.stats.fps = Math.round(56 + Math.random() * 4);
      cur.stats.kbps = Math.round(2200 + Math.random() * 500);
      cur.stats.rttMs = Math.round(7 + Math.random() * 4);
      this.setSession(cur);
      this.later(tick, 1000);
    };
    this.later(tick, 1000);
  }

  async cancelConnect(): Promise<void> {
    this.clearTimers();
    this.setSession(null);
  }

  async disconnect(): Promise<void> {
    const s = this.snapshot.session;
    if (!s) return;
    this.clearTimers();
    if (s.startedAt) {
      this.snapshot.history = [
        {
          id: `h-${Date.now()}`,
          code: s.peer.code,
          name: s.peer.name,
          platform: s.peer.platform,
          route: s.route?.kind ?? 'lan',
          addr: s.route?.addr,
          at: s.startedAt,
          durationMs: Date.now() - s.startedAt,
          status: 'ok',
          width: s.stats?.width,
          height: s.stats?.height,
        },
        ...this.snapshot.history,
      ];
    }
    this.setSession(null);
    this.emitEvent({ type: 'toast', tone: 'info', message: '会话已结束' });
  }

  async submitPassword(_password: string, _remember: boolean): Promise<void> {
    const s = this.snapshot.session;
    if (!s) return;
    s.phase = 'connected';
    s.route = { kind: 'lan', label: '局域网', addr: '192.168.1.24:21118', rttMs: 9 };
    s.startedAt = Date.now();
    s.displays = [
      { id: 0, x: 0, y: 0, w: 1920, h: 1080, scale: 1, name: '内置显示器', primary: true },
    ];
    s.stats = { fps: 58, kbps: 2460, rttMs: 9, width: 1920, height: 1080, codec: 'H.264', encoder: 'gpu', frames: 0 };
    this.setSession(s);
    const tick = () => {
      const cur = this.snapshot.session;
      if (!cur || cur.phase !== 'connected' || !cur.stats) return;
      cur.stats.frames += Math.round(56 + Math.random() * 4);
      cur.stats.fps = Math.round(56 + Math.random() * 4);
      cur.stats.kbps = Math.round(2200 + Math.random() * 500);
      cur.stats.rttMs = Math.round(7 + Math.random() * 4);
      this.setSession(cur);
      this.later(tick, 1000);
    };
    this.later(tick, 1000);
  }

  async respondHostAuth(_requestId: string, _approve: boolean, _permission: 'control' | 'view'): Promise<void> {
    /* mock no-op */
  }

  async readClipboard(): Promise<string> {
    try {
      return await navigator.clipboard.readText();
    } catch {
      return '';
    }
  }

  sendPointer(_e: PointerBatch): void {}
  sendKey(_e: KeyInput): void {}

  async setViewOnly(viewOnly: boolean): Promise<void> {
    const s = this.snapshot.session;
    if (s) {
      s.viewOnly = viewOnly;
      this.setSession(s);
    }
  }

  async requestControl(): Promise<void> {
    const s = this.snapshot.session;
    if (s) {
      s.viewOnly = false;
      s.controlAllowed = true;
      this.setSession(s);
      this.emitEvent({ type: 'toast', tone: 'ok', message: '已恢复远程控制（预览）' });
    }
  }

  async setClipboardSync(enabled: boolean): Promise<void> {
    const s = this.snapshot.session;
    if (s) {
      s.clipboard = enabled;
      this.setSession(s);
    }
  }

  async selectDisplay(displayId: number): Promise<void> {
    const s = this.snapshot.session;
    if (s) {
      s.displayId = displayId;
      this.setSession(s);
    }
  }

  async setQuality(_quality: string): Promise<void> {}

  async getVideoBridge(): Promise<{ url: string; token: string } | null> {
    return null;
  }
  async getCodecCaps(): Promise<{ h264Hardware: string | null; h265Encode: boolean; localRefreshHz: number }> {
    return { h264Hardware: 'Mock GPU', h265Encode: true, localRefreshHz: 144 };
  }
  async getEasyTierToml(): Promise<string> {
    return `instance_name = "meshdesk"
[network_identity]
network_name = "mock"
network_secret = ""
`;
  }
  async getFrpToml(): Promise<string> {
    return `serverAddr = "frp.example.com"
serverPort = 7000
log.to = "console"
`;
  }

  async checkUpdate(): Promise<UpdateInfo> {
    return {
      current: '0.3.8',
      latest: '0.3.8',
      available: false,
      url: 'https://github.com/GhostQAQ-VRC/remote-agent-bridge/releases',
      notes: '',
      publishedAt: '',
      assets: [],
    };
  }
  async openRelease(): Promise<void> {}
  async startEasyTierElevated(): Promise<void> {}
  async diagnoseUnderlay(kind: string): Promise<UnderlayDiag> {
    return {
      kind,
      ok: false,
      summary: '1 项失败 · 预览数据',
      steps: [
        { label: '中继 TCP', status: 'ok', detail: 'relay.example.com:11010 可连接', ms: 42 },
        { label: 'sidecar 进程', status: 'fail', detail: '未检测到 easytier-core，MeshDesk 不会自动启动 sidecar' },
        { label: '虚拟网卡', status: 'fail', detail: '本机未找到 10.126.77.14' },
      ],
      checkedAt: Date.now(),
    };
  }
  private sshListeners = new Set<(e: SshEvent) => void>();
  async sshConnect(): Promise<string> {
    const id = 'mock-ssh';
    this.snapshot.sshSessions += 1;
    this.emitState();
    window.setTimeout(() => {
      this.sshListeners.forEach((cb) =>
        cb({ id, kind: 'data', data: 'Welcome to MeshDesk SSH\r\n$ ' }),
      );
    }, 200);
    return id;
  }
  async sshWrite(id: string, data: string): Promise<void> {
    this.sshListeners.forEach((cb) => cb({ id, kind: 'data', data }));
  }
  async sshDisconnect(id: string): Promise<void> {
    this.snapshot.sshSessions = Math.max(0, this.snapshot.sshSessions - 1);
    this.emitState();
    this.sshListeners.forEach((cb) => cb({ id, kind: 'closed' }));
  }
  onSsh(cb: (e: SshEvent) => void): () => void {
    this.sshListeners.add(cb);
    return () => this.sshListeners.delete(cb);
  }

  async addTrusted(code: string, name: string, platform: string): Promise<void> {
    if (!this.snapshot.trusted.find((t) => t.code === code)) {
      this.snapshot.trusted.push({
        code,
        name,
        platform: platform as TrustedDevice['platform'],
        trustedAt: Date.now(),
        fingerprint: '00:00:00:00:00:00',
      });
      this.emitState();
    }
  }

  async removeTrusted(code: string): Promise<void> {
    this.snapshot.trusted = this.snapshot.trusted.filter((t) => t.code !== code);
    this.emitState();
  }

  async shareInfo(): Promise<{ code: string; lan: string[]; port: number }> {
    return { code: this.snapshot.identity.code, lan: ['192.168.1.18'], port: this.snapshot.host.port };
  }

  async openLogs(): Promise<void> {
    this.emitEvent({ type: 'toast', tone: 'info', message: '浏览器预览模式下无法打开日志目录' });
  }

  async setFullscreen(_fullscreen: boolean): Promise<void> {
    /* preview: the session view stays inside the page */
  }

  windowControl(_action: 'minimize' | 'maximize' | 'close'): void {}
}

export const mockBridge = new MockBridge();
