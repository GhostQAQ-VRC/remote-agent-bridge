export type Platform = 'windows' | 'macos' | 'linux';

export type RouteKind =
  | 'cache'
  | 'direct'
  | 'lan'
  | 'ipv6'
  | 'easytier'
  | 'n2n'
  | 'frp'
  | 'rendezvous'
  | 'relay';

export interface RouteInfo {
  kind: RouteKind;
  label: string;
  addr: string;
  via?: string;
  rttMs?: number;
}

export interface CandidateState {
  kind: RouteKind;
  label: string;
  addr?: string;
  state: 'pending' | 'probing' | 'ok' | 'failed' | 'skipped';
  rttMs?: number;
}

export interface DisplayInfo {
  id: number;
  x: number;
  y: number;
  w: number;
  h: number;
  scale: number;
  name: string;
  primary?: boolean;
  refreshHz?: number;
}

export interface DeviceRecord {
  code: string;
  name: string;
  platform: Platform;
  trusted: boolean;
  online?: boolean;
  lastSeenAt: number | null;
  lastRoute?: RouteKind;
  lastAddr?: string;
  rttMs?: number;
  favorite?: boolean;
}

export interface RecentEntry {
  id: string;
  code?: string;
  name: string;
  platform: Platform;
  route: RouteKind;
  addr?: string;
  at: number;
  durationMs: number;
  status: 'ok' | 'failed' | 'canceled';
  width?: number;
  height?: number;
}

export interface LanPeer {
  code: string;
  name: string;
  platform: Platform;
  addr: string;
  rttMs?: number;
}

export interface TrustedDevice {
  code: string;
  name: string;
  platform: Platform;
  trustedAt: number;
  fingerprint: string;
}

export interface UnderlaySettings {
  lan: { enabled: boolean };
  ipv6: { enabled: boolean };
  easytier: {
    enabled: boolean;
    networkName: string;
    networkSecret: string;
    peers: string;
    virtualIp: string;
    hostname: string;
    subnetProxyCidr: string;
    vpnPortalEnabled: boolean;
    vpnPortal: string;
    listeners: Array<{ protocol: string; addr: string; port: number }>;
    tunName: string;
    mtu: number;
    instanceRecvLimit: string;
    networkWhitelistEnabled: boolean;
    networkWhitelist: string;
    customRoutesEnabled: boolean;
    customRoutes: string;
    socks5Enabled: boolean;
    socks5Port: number;
    socks5Username: string;
    socks5Password: string;
    exitNodes: string;
    listenMapping: string;
    latencyFirst: boolean;
    useSmoltcp: boolean;
    disableIpv6: boolean;
    autoIpv6: boolean;
    enableKcpProxy: boolean;
    disableKcpInput: boolean;
    enableQuicProxy: boolean;
    disableQuicInput: boolean;
    disableP2p: boolean;
    onlyP2p: boolean;
    latencyP2p: boolean;
    usePhysicalInterface: boolean;
    noTun: boolean;
    tunChoiceMade: boolean;
    enableExitNode: boolean;
    relayAllPeerRpc: boolean;
    needP2p: boolean;
    multiThread: boolean;
    proxyForwardBySystem: boolean;
    disableEncryption: boolean;
    disableTcpHolePunching: boolean;
    udpBroadcastRelay: boolean;
    disableUpnp: boolean;
    disableSymHolePunching: boolean;
    enableMagicDns: boolean;
    enablePrivateMode: boolean;
    disableUdpHolePunching: boolean;
    portForward: string;
    accessControl: string;
  };
  n2n: {
    enabled: boolean;
    community: string;
    key: string;
    supernode: string;
    virtualIp: string;
  };
  frp: {
    enabled: boolean;
    server: string;
    serverPort: number;
    remotePort: number;
    token: string;
    user: string;
    protocol: string;
    tlsEnabled: boolean;
    tlsServerName: string;
    tlsCaFile: string;
    tlsCertFile: string;
    tlsKeyFile: string;
    proxyName: string;
    localIp: string;
    localPort: number;
    useEncryption: boolean;
    useCompression: boolean;
    bandwidthLimit: string;
    healthCheckType: string;
    healthCheckTimeoutSeconds: number;
    healthCheckMaxFailed: number;
    healthCheckIntervalSeconds: number;
    logLevel: string;
    logMaxDays: number;
    logTo: string;
  };
  server: { enabled: boolean; url: string; token: string };
}

export interface Settings {
  deviceName: string;
  theme: 'light' | 'dark' | 'system';
  accent: 'clay' | 'sage' | 'ocean' | 'plum' | 'amber' | 'slate';
  uiStyle: 'claude' | 'modern' | 'editorial' | 'soft';
  language: 'zh' | 'en';
  port: number;
  lanDiscovery: boolean;
  hostEnabled: boolean;
  clipboardDefault: boolean;
  autoRejectOnLock: boolean;
  underlays: UnderlaySettings;
  quality: 'auto' | 'high' | 'balanced' | 'low';
  codec: 'auto' | 'h264' | 'h265';
  fpsMode: 'fixed' | 'match';
  maxFps: number;
  sshQuickCommands: string[];
  sshProfiles: SshProfile[];
  reduceMotion: boolean;
  startWithWindows: boolean;
  minimizeToTray: boolean;
  mcpEnabled: boolean;
  mcpPort: number;
  mcpToken: string;
  mcpAllowRemote: boolean;
  mcpAllowRead: boolean;
  mcpAllowWrite: boolean;
  mcpAllowShell: boolean;
  mcpAllowInput: boolean;
  mcpAllowScreen: boolean;
  mcpAllowClipboardWrite: boolean;
  mcpWorkspace: string;
}

export interface SshProfile {
  id: string;
  name: string;
  host: string;
  port: number;
  username: string;
  lastConnectedAt: number;
}

export interface SessionStats {
  fps: number;
  kbps: number;
  rttMs: number;
  width: number;
  height: number;
  codec: string;
  encoder?: string;
  frames: number;
  lostPct?: number;
}

export interface SessionState {
  id: string;
  phase:
    | 'resolving'
    | 'connecting'
    | 'authenticating'
    | 'awaiting-host'
    | 'connected'
    | 'reconnecting'
    | 'ended';
  direction: 'outgoing' | 'incoming';
  peer: { code: string; name: string; platform: Platform; sas?: string };
  route?: RouteInfo;
  candidates?: CandidateState[];
  stats?: SessionStats;
  viewOnly: boolean;
  /** Host granted control (false when the host chose view-only). */
  controlAllowed?: boolean;
  clipboard: boolean;
  displays: DisplayInfo[];
  displayId: number;
  startedAt?: number;
  error?: string;
  /** Host-side: this session is controlled by a remote peer. */
  remoteControl?: boolean;
}

export interface IncomingSession {
  id: string;
  peerName: string;
  peerCode: string;
  platform: Platform;
  viewOnly: boolean;
  startedAt: number;
}

export interface AppIdentity {
  name: string;
  code: string;
  fingerprint: string;
  platform: Platform;
  publicKey: string;
}

export interface SshEvent {
  id: string;
  kind: 'opened' | 'data' | 'closed' | 'error';
  data?: string;
  message?: string;
}

export interface SshConnectOptions {
  host: string;
  port: number;
  username: string;
  password: string;
  cols: number;
  rows: number;
}

export interface DiagStep {
  label: string;
  status: 'ok' | 'warn' | 'fail' | 'info';
  detail: string;
  ms?: number;
}

export interface UnderlayDiag {
  kind: string;
  ok: boolean;
  summary: string;
  steps: DiagStep[];
  checkedAt: number;
}

export interface UpdateAsset {
  name: string;
  url: string;
  size: number;
}

export interface UpdateInfo {
  current: string;
  latest: string;
  available: boolean;
  url: string;
  notes: string;
  publishedAt: string;
  assets: UpdateAsset[];
}

export interface SidecarStatus {
  running: boolean;
  pid?: number;
  binary?: string;
  error?: string;
}

export interface UnderlayRuntime {
  easytier: SidecarStatus;
  n2n: SidecarStatus;
  frp: SidecarStatus;
}

export interface CodecCaps {
  h264Hardware: string | null;
  h265Encode: boolean;
  localRefreshHz: number;
}

export interface McpToolSpec {
  name: string;
  title?: string;
  description: string;
  inputSchema: Record<string, unknown>;
  annotations?: {
    readOnlyHint?: boolean;
    destructiveHint?: boolean;
    openWorldHint?: boolean;
  };
}

export interface McpAudit {
  id: string;
  at: number;
  tool: string;
  target: 'local' | 'remote' | string;
  ok: boolean;
  durationMs: number;
  summary: string;
}

export interface McpRemote {
  code: string;
  name: string;
  viewOnly: boolean;
  controlAllowed: boolean;
  route: string;
}

export interface McpRuntime {
  running: boolean;
  port: number;
  url: string;
  token: string;
  bridgePath: string;
  tools: McpToolSpec[];
  audit: McpAudit[];
  remote: McpRemote | null;
  error: string | null;
  workspace: string;
}

export interface AppSnapshot {
  identity: AppIdentity;
  settings: Settings;
  host: {
    listening: boolean;
    port: number;
    passwordSet: boolean;
    sessions: IncomingSession[];
  };
  session: SessionState | null;
  devices: DeviceRecord[];
  history: RecentEntry[];
  lanPeers: LanPeer[];
  trusted: TrustedDevice[];
  mcp: McpRuntime;
  sshSessions: number;
  underlayRuntime: UnderlayRuntime;
  version: string;
  firstRun: boolean;
}

export type AppEvent =
  | {
      type: 'host-auth';
      request: {
        id: string;
        peer: { code: string; name: string; platform: Platform };
        sas: string;
        permission: 'control' | 'view';
        address: string;
      };
    }
  | {
      type: 'password-required';
      peer: { code: string; name: string; platform: Platform };
      sas?: string;
      attemptsLeft?: number;
      error?: string;
    }
  | { type: 'sas'; sas: string; peer: { code: string; name: string; platform: Platform } }
  | { type: 'ended'; reason: string; kind: 'local' | 'remote' | 'error' }
  | { type: 'toast'; tone: 'info' | 'ok' | 'warn' | 'error'; message: string }
  | { type: 'lan-peers'; peers: LanPeer[] }
  | { type: 'incoming'; session: IncomingSession }
  | { type: 'clipboard'; text: string };

export interface PointerBatch {
  x: number;
  y: number;
  displayId: number;
  buttons: number;
  wheel: number;
}

export interface KeyInput {
  down: boolean;
  scancode: number;
  extended?: boolean;
}

export type MethodChoice = RouteKind | 'auto';

export interface ConnectOptions {
  method: MethodChoice;
  password?: string;
  viewOnly?: boolean;
}

export const ROUTE_META: Record<RouteKind, { label: string; short: string; tone: string }> = {
  cache: { label: '上次路径', short: 'CACHE', tone: 'neutral' },
  direct: { label: '直连', short: 'DIRECT', tone: 'neutral' },
  lan: { label: '局域网', short: 'LAN', tone: 'green' },
  ipv6: { label: 'IPv6', short: 'V6', tone: 'blue' },
  easytier: { label: 'EasyTier', short: 'ET', tone: 'violet' },
  n2n: { label: 'N2N', short: 'N2N', tone: 'amber' },
  frp: { label: 'FRP', short: 'FRP', tone: 'orange' },
  rendezvous: { label: '打洞', short: 'P2P', tone: 'teal' },
  relay: { label: '中继', short: 'RELAY', tone: 'gray' },
};

export const PLATFORM_LABEL: Record<Platform, string> = {
  windows: 'Windows',
  macos: 'macOS',
  linux: 'Linux',
};
