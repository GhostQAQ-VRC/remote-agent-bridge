import { useState } from 'react';
import {
  ArrowUpRight,
  Bot,
  Check,
  Clipboard,
  Code2,
  Copy,
  FileText,
  FolderOpen,
  KeyRound,
  LockKeyhole,
  Monitor,
  MousePointer2,
  RefreshCw,
  Server,
  ShieldCheck,
  Sparkles,
  Terminal,
  WandSparkles,
  Waypoints,
} from 'lucide-react';
import { useApp } from '../store/app';
import type { Settings } from '../lib/types';
import { PageHeader } from '../components/PageHeader';
import { Badge, Button, StatusDot, Switch, cn } from '../components/ui/primitives';
import { SettingRow, SettingsCard, SettingsNote, TextField } from './settings/controls';

type Access = 'read' | 'screen' | 'write' | 'shell' | 'input';

const toolMeta: Array<{
  name: string;
  title: string;
  description: string;
  access: Access;
  icon: React.ReactNode;
}> = [
  {
    name: 'meshdesk_get_info',
    title: '系统信息',
    description: '主机、系统、显示器、工作区与会话状态',
    access: 'read',
    icon: <Server size={14} />,
  },
  {
    name: 'meshdesk_list_files',
    title: '列出目录',
    description: '浏览工作区内的文件与文件夹',
    access: 'read',
    icon: <FolderOpen size={14} />,
  },
  {
    name: 'meshdesk_read_file',
    title: '读取文件',
    description: '读取 UTF-8 文本，二进制返回 base64',
    access: 'read',
    icon: <FileText size={14} />,
  },
  {
    name: 'meshdesk_write_file',
    title: '写入文件',
    description: '创建、覆盖或追加文件（需授权）',
    access: 'write',
    icon: <Code2 size={14} />,
  },
  {
    name: 'meshdesk_run_command',
    title: '执行命令',
    description: '通过 cmd.exe 运行命令并返回输出（需授权）',
    access: 'shell',
    icon: <Terminal size={14} />,
  },
  {
    name: 'meshdesk_capture_screen',
    title: '截取屏幕',
    description: '返回 PNG 截图，用于验证界面操作结果',
    access: 'screen',
    icon: <Monitor size={14} />,
  },
  {
    name: 'meshdesk_mouse',
    title: '鼠标操作',
    description: '移动、点击、双击、右键与滚动',
    access: 'input',
    icon: <MousePointer2 size={14} />,
  },
  {
    name: 'meshdesk_type_text',
    title: '输入文本',
    description: '向当前焦点窗口输入任意 Unicode 文本',
    access: 'input',
    icon: <WandSparkles size={14} />,
  },
  {
    name: 'meshdesk_hotkey',
    title: '快捷键',
    description: '按下组合键，如 Ctrl+C、Alt+Tab',
    access: 'input',
    icon: <KeyRound size={14} />,
  },
  {
    name: 'meshdesk_clipboard',
    title: '剪贴板',
    description: '读取或写入目标剪贴板',
    access: 'input',
    icon: <Clipboard size={14} />,
  },
  {
    name: 'meshdesk_list_processes',
    title: '进程列表',
    description: '查看运行中的进程、PID 与内存占用',
    access: 'read',
    icon: <Waypoints size={14} />,
  },
  {
    name: 'meshdesk_session',
    title: '会话状态',
    description: '返回连接路径、权限与当前远端目标',
    access: 'read',
    icon: <Bot size={14} />,
  },
];

const accessLabel: Record<Access, string> = {
  read: '只读',
  screen: '屏幕',
  write: '文件写入',
  shell: '命令执行',
  input: '输入控制',
};

function accessAllowed(settings: Settings, access: Access): boolean {
  switch (access) {
    case 'read':
      return settings.mcpAllowRead;
    case 'screen':
      return settings.mcpAllowScreen;
    case 'write':
      return settings.mcpAllowWrite;
    case 'shell':
      return settings.mcpAllowShell;
    case 'input':
      return settings.mcpAllowInput;
  }
}

function CodeBlock({ code, onCopy }: { code: string; onCopy: () => void }) {
  return (
    <div className="group relative overflow-hidden rounded-[10px] border border-line/80 bg-[var(--stage)]">
      <pre className="max-h-[280px] overflow-auto whitespace-pre-wrap break-all px-4 py-3.5 pr-12 font-mono text-[10.5px] leading-[1.7] text-[#e8e2d5]">
        {code}
      </pre>
      <button
        onClick={onCopy}
        className="absolute right-2.5 top-2.5 flex h-7 w-7 items-center justify-center rounded-[7px] bg-white/10 text-white/70 opacity-0 backdrop-blur transition-all hover:bg-white/20 hover:text-white group-hover:opacity-100"
        aria-label="复制配置"
      >
        <Copy size={12} />
      </button>
    </div>
  );
}

export function AI() {
  const snapshot = useApp((s) => s.snapshot)!;
  const updateSettings = useApp((s) => s.updateSettings);
  const pushToast = useApp((s) => s.pushToast);
  const { settings, mcp, session } = snapshot;
  const [tab, setTab] = useState<'http' | 'stdio'>('http');
  const [revealToken, setRevealToken] = useState(false);

  const copy = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      pushToast('ok', `${label}已复制`);
    } catch {
      pushToast('warn', '复制失败，请手动选择');
    }
  };

  const endpoint = mcp.url || `http://127.0.0.1:${settings.mcpPort}/mcp`;
  const token = settings.mcpToken;
  const bridgePath = mcp.bridgePath || 'md-mcp.exe';
  const httpConfig = JSON.stringify(
    {
      mcpServers: {
        meshdesk: {
          type: 'http',
          url: endpoint,
          headers: { Authorization: `Bearer ${token}` },
        },
      },
    },
    null,
    2,
  );
  const stdioConfig = JSON.stringify(
    {
      mcpServers: {
        meshdesk: {
          command: bridgePath,
          args: ['--url', endpoint, '--token', token],
        },
      },
    },
    null,
    2,
  );
  const cli = `claude mcp add --transport http meshdesk ${endpoint} --header "Authorization: Bearer ${token}"`;

  const remote = mcp.remote;
  const remoteConnected =
    !!remote && session?.direction === 'outgoing' && session.phase === 'connected';

  return (
    <div className="mx-auto w-full max-w-[1120px] px-9 pb-16 pt-7">
      <PageHeader
        eyebrow={
          <>
            <span>AI 接入</span>
            <span className="h-[3px] w-[3px] rounded-full bg-ink-4" />
            <span>Model Context Protocol</span>
          </>
        }
        title="让 Agent 成为操作者"
        description="把桌面能力封装成 MCP 工具：AI 客户端既能操作本机，也能通过加密会话操作远端目标。"
        actions={
          <Badge tone={mcp.running ? 'ok' : 'neutral'} dot pulse={mcp.running}>
            {mcp.running ? `服务运行中 · ${mcp.port}` : '服务未启动'}
          </Badge>
        }
      />

      <div className="mt-6 grid grid-cols-[minmax(0,1fr)_340px] items-start gap-5">
        <div className="min-w-0 space-y-5">
          <section className="card relative overflow-hidden">
            <div
              className="pointer-events-none absolute -right-16 -top-24 h-[220px] w-[320px] rounded-full opacity-60 blur-[70px]"
              style={{ background: 'var(--accent-soft)' }}
            />
            <div className="relative flex items-start justify-between gap-4 border-b border-line/70 px-5 py-4">
              <div className="flex items-start gap-3">
                <div className="flex h-9 w-9 items-center justify-center rounded-[11px] border border-accent/20 bg-accent-soft text-accent">
                  <Sparkles size={16} strokeWidth={1.8} />
                </div>
                <div>
                  <h2 className="font-serif text-[17px] font-medium tracking-[-0.01em] text-ink">
                    MCP 服务端
                  </h2>
                  <p className="mt-0.5 text-[11.5px] leading-relaxed text-ink-3">
                    Streamable HTTP · 仅监听 127.0.0.1 · Bearer Token 鉴权
                  </p>
                </div>
              </div>
              <Switch
                checked={settings.mcpEnabled}
                onChange={(v) => void updateSettings({ mcpEnabled: v })}
                ariaLabel="启用 MCP 服务"
              />
            </div>
            <div className="relative px-5">
              <SettingRow
                title={
                  <span className="flex items-center gap-2">
                    会话端点
                    <span
                      className={cn(
                        'h-1.5 w-1.5 rounded-full',
                        mcp.running ? 'bg-ok' : 'bg-ink-4',
                      )}
                    />
                  </span>
                }
                description={
                  mcp.error
                    ? mcp.error
                    : mcp.running
                      ? 'AI 客户端通过此地址连接；令牌只在本机可见。'
                      : '打开上方开关后服务会在本机启动。'
                }
                control={
                  <div className="flex items-center gap-1.5">
                    <code className="rounded-[7px] border border-line bg-inset/60 px-2 py-1 font-mono text-[10px] text-ink-2">
                      {endpoint}
                    </code>
                    <button
                      onClick={() => void copy(endpoint, '端点')}
                      className="flex h-7 w-7 items-center justify-center rounded-[7px] text-ink-3 transition-colors hover:bg-inset hover:text-ink"
                      aria-label="复制端点"
                    >
                      <Copy size={12} />
                    </button>
                  </div>
                }
              />
              <SettingRow
                title="访问令牌"
                description="等同本机控制权限，请只提供给可信的 AI 客户端。"
                control={
                  <div className="flex items-center gap-1.5">
                    <code className="max-w-[190px] truncate rounded-[7px] border border-line bg-inset/60 px-2 py-1 font-mono text-[10px] text-ink-2">
                      {revealToken
                        ? token
                        : `••••••••••••${token.slice(-4) || ''}`}
                    </code>
                    <button
                      onClick={() => setRevealToken((v) => !v)}
                      className="flex h-7 w-7 items-center justify-center rounded-[7px] text-ink-3 transition-colors hover:bg-inset hover:text-ink"
                      aria-label={revealToken ? '隐藏令牌' : '显示令牌'}
                    >
                      <LockKeyhole size={12} />
                    </button>
                    <button
                      onClick={() => void copy(token, '令牌')}
                      className="flex h-7 w-7 items-center justify-center rounded-[7px] text-ink-3 transition-colors hover:bg-inset hover:text-ink"
                      aria-label="复制令牌"
                    >
                      <Copy size={12} />
                    </button>
                    <button
                      onClick={() => {
                        const next = crypto.randomUUID().replaceAll('-', '');
                        void updateSettings({ mcpToken: next });
                        pushToast('ok', '已生成新的访问令牌');
                      }}
                      className="flex h-7 w-7 items-center justify-center rounded-[7px] text-ink-3 transition-colors hover:bg-inset hover:text-ink"
                      aria-label="重新生成令牌"
                    >
                      <RefreshCw size={12} />
                    </button>
                  </div>
                }
              />
              <SettingRow
                title="监听端口"
                description="更改端口会重启 MCP 服务。"
                control={
                  <TextField
                    value={settings.mcpPort}
                    type="number"
                    onCommit={(v) => {
                      const port = Number(v);
                      if (port >= 1024 && port <= 65535) {
                        void updateSettings({ mcpPort: port });
                      } else {
                        pushToast('warn', '端口需要在 1024–65535 之间');
                      }
                    }}
                    ariaLabel="MCP 端口"
                    className="w-[92px] font-mono"
                  />
                }
              />
              <SettingRow
                title="工作区"
                description="文件工具只能访问此目录及其子目录。"
                control={
                  <TextField
                    value={settings.mcpWorkspace}
                    onCommit={(v) => {
                      if (v.trim()) void updateSettings({ mcpWorkspace: v.trim() });
                    }}
                    ariaLabel="MCP 工作区"
                    className="w-[230px]"
                    mono
                  />
                }
                last
              />
            </div>
          </section>

          <section className="card overflow-hidden">
            <div className="flex items-center justify-between gap-4 border-b border-line/70 px-5 py-4">
              <div>
                <h2 className="font-serif text-[16.5px] font-medium tracking-[-0.01em] text-ink">
                  能力与权限
                </h2>
                <p className="mt-0.5 text-[11.5px] text-ink-3">
                  默认只读。写入、命令与输入控制需要你显式开启。
                </p>
              </div>
              <Badge tone="accent">{toolMeta.length} 个工具</Badge>
            </div>
            <div className="grid grid-cols-2 gap-x-6 px-5">
              <SettingRow
                title="文件与系统读取"
                description="信息、目录、文件读取、进程"
                control={
                  <Switch
                    checked={settings.mcpAllowRead}
                    onChange={(v) => void updateSettings({ mcpAllowRead: v })}
                    ariaLabel="允许文件与系统读取"
                  />
                }
              />
              <SettingRow
                title="屏幕截图"
                description="捕获目标桌面并返回 PNG"
                control={
                  <Switch
                    checked={settings.mcpAllowScreen}
                    onChange={(v) => void updateSettings({ mcpAllowScreen: v })}
                    ariaLabel="允许屏幕截图"
                  />
                }
              />
              <SettingRow
                title="文件写入"
                description="创建、覆盖、追加文件"
                control={
                  <Switch
                    checked={settings.mcpAllowWrite}
                    onChange={(v) => void updateSettings({ mcpAllowWrite: v })}
                    ariaLabel="允许文件写入"
                  />
                }
              />
              <SettingRow
                title="命令执行"
                description="通过 cmd.exe 运行命令"
                control={
                  <Switch
                    checked={settings.mcpAllowShell}
                    onChange={(v) => void updateSettings({ mcpAllowShell: v })}
                    ariaLabel="允许命令执行"
                  />
                }
              />
              <SettingRow
                title="鼠标与键盘"
                description="点击、输入与快捷键"
                control={
                  <Switch
                    checked={settings.mcpAllowInput}
                    onChange={(v) => void updateSettings({ mcpAllowInput: v })}
                    ariaLabel="允许鼠标与键盘"
                  />
                }
              />
              <SettingRow
                title="剪贴板写入"
                description="允许 Agent 修改本机剪贴板"
                control={
                  <Switch
                    checked={settings.mcpAllowClipboardWrite}
                    onChange={(v) => void updateSettings({ mcpAllowClipboardWrite: v })}
                    ariaLabel="允许剪贴板写入"
                  />
                }
              />
              <SettingRow
                className="col-span-2"
                title="接受远端 AI 调用"
                description="允许已连接的控制器向本机转发工具"
                control={
                  <Switch
                    checked={settings.mcpAllowRemote}
                    onChange={(v) => void updateSettings({ mcpAllowRemote: v })}
                    ariaLabel="允许远端 AI 调用"
                  />
                }
              />
            </div>
            <div className="px-5 pb-4 pt-1">
              <SettingsNote icon={<ShieldCheck size={13} />} tone="neutral">
                远端调用由<strong className="font-medium text-ink-2">目标主机</strong>独立校验；
                仅查看会话会拒绝写入、命令与输入。所有调用都会进入下方审计记录。
              </SettingsNote>
            </div>
          </section>

          <section className="card overflow-hidden">
            <div className="flex items-center justify-between border-b border-line/70 px-5 py-4">
              <div>
                <h2 className="font-serif text-[16.5px] font-medium tracking-[-0.01em] text-ink">
                  工具目录
                </h2>
                <p className="mt-0.5 text-[11.5px] text-ink-3">
                  每个工具都接受 target=local / remote。
                </p>
              </div>
              <span className="font-mono text-[10px] text-ink-4">MCP tools/list</span>
            </div>
            <div className="grid grid-cols-1 gap-x-6 px-5 py-1 md:grid-cols-2">
              {toolMeta.map((tool) => {
                const allowed = accessAllowed(settings, tool.access);
                return (
                  <div
                    key={tool.name}
                    className={cn(
                      'flex items-start gap-3 border-b border-line/50 py-3 last:border-b-0',
                      !allowed && 'opacity-55',
                    )}
                  >
                    <span
                      className={cn(
                        'mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-[8px] border',
                        allowed
                          ? 'border-line bg-inset/70 text-ink-2'
                          : 'border-line/60 bg-transparent text-ink-4',
                      )}
                    >
                      {tool.icon}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[11.5px] font-medium text-ink">{tool.title}</div>
                      <div className="mt-0.5 truncate font-mono text-[9px] text-ink-4">
                        {tool.name}
                      </div>
                      <div className="mt-0.5 truncate text-[10px] text-ink-3">
                        {tool.description}
                      </div>
                    </div>
                    <Badge
                      tone={allowed ? 'ok' : 'neutral'}
                      className="mt-0.5 h-[19px] shrink-0 px-1.5 text-[9px]"
                    >
                      {allowed ? accessLabel[tool.access] : '未授权'}
                    </Badge>
                  </div>
                );
              })}
            </div>
          </section>

          <section className="card overflow-hidden">
            <div className="flex items-center justify-between border-b border-line/70 px-5 py-4">
              <div>
                <h2 className="font-serif text-[16.5px] font-medium tracking-[-0.01em] text-ink">
                  调用审计
                </h2>
                <p className="mt-0.5 text-[11.5px] text-ink-3">
                  最近 50 次调用保留在本机内存中，退出后清空。
                </p>
              </div>
              <Badge tone="neutral">{mcp.audit.length} 条</Badge>
            </div>
            {mcp.audit.length === 0 ? (
              <div className="flex flex-col items-center justify-center px-5 py-10 text-center">
                <div className="flex h-9 w-9 items-center justify-center rounded-full border border-line bg-inset/60 text-ink-4">
                  <Sparkles size={14} />
                </div>
                <div className="mt-2.5 text-[12px] font-medium text-ink-2">还没有 Agent 调用</div>
                <p className="mt-1 max-w-[300px] text-[10.5px] leading-relaxed text-ink-4">
                  连接 Claude Desktop、Cursor 或其他 MCP 客户端后，工具调用会实时出现在这里。
                </p>
              </div>
            ) : (
              <div className="px-5 py-1">
                {mcp.audit.slice(0, 8).map((entry) => (
                  <div
                    key={entry.id}
                    className="flex items-center gap-3 border-b border-line/50 py-2.5 last:border-b-0"
                  >
                    <span
                      className={cn(
                        'flex h-6 w-6 items-center justify-center rounded-full',
                        entry.ok ? 'bg-ok-soft text-ok' : 'bg-bad-soft text-bad',
                      )}
                    >
                      {entry.ok ? <Check size={11} strokeWidth={2.6} /> : <LockKeyhole size={11} />}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <code className="font-mono text-[10.5px] text-ink">
                          {entry.tool.replace('meshdesk_', '')}
                        </code>
                        <Badge
                          tone={entry.target === 'remote' ? 'blue' : 'neutral'}
                          className="h-[18px] px-1.5 text-[9px]"
                        >
                          {entry.target === 'remote' ? '远端' : '本机'}
                        </Badge>
                        {entry.durationMs > 0 && (
                          <span className="font-mono text-[9.5px] text-ink-4">
                            {entry.durationMs}ms
                          </span>
                        )}
                      </div>
                      <div className="mt-0.5 truncate text-[10px] text-ink-4">
                        {entry.summary || (entry.ok ? '已完成' : '被拒绝')}
                      </div>
                    </div>
                    <span className="font-mono text-[9.5px] text-ink-4">
                      {new Date(entry.at).toLocaleTimeString('zh-CN', { hour12: false })}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>

        <div className="space-y-5">
          <section className="card overflow-hidden">
            <div className="border-b border-line/70 px-4 py-3.5">
              <div className="flex items-center gap-2">
                <PlugIcon />
                <h2 className="font-serif text-[15.5px] font-medium text-ink">连接 AI 客户端</h2>
              </div>
              <p className="mt-1 text-[10.5px] leading-relaxed text-ink-3">
                先启动 MCP 服务，再把下面的配置粘贴到客户端。
              </p>
            </div>
            <div className="p-4">
              <div className="mb-3 grid grid-cols-2 gap-1 rounded-[9px] border border-line bg-inset/50 p-1">
                {(['http', 'stdio'] as const).map((value) => (
                  <button
                    key={value}
                    onClick={() => setTab(value)}
                    className={cn(
                      'h-7 rounded-[7px] text-[10.5px] font-medium transition-all',
                      tab === value
                        ? 'bg-surface text-ink shadow-[0_1px_2px_rgba(31,30,29,0.08)]'
                        : 'text-ink-3 hover:text-ink-2',
                    )}
                  >
                    {value === 'http' ? 'HTTP（推荐）' : 'stdio 桥接'}
                  </button>
                ))}
              </div>
              <CodeBlock
                code={tab === 'http' ? httpConfig : stdioConfig}
                onCopy={() => void copy(tab === 'http' ? httpConfig : stdioConfig, '配置')}
              />
              <div className="mt-2.5 flex items-start gap-1.5 text-[9.5px] leading-relaxed text-ink-4">
                <ArrowUpRight size={11} className="mt-0.5 shrink-0" />
                <span>
                  {tab === 'http'
                    ? '适用于支持远程 MCP 的客户端；若客户端不识别 type，删除该字段或改用 stdio。'
                    : '把 md-mcp.exe 放到 PATH，或把 command 改成它的绝对路径。'}
                </span>
              </div>

              <div className="mt-4 border-t border-line/60 pt-3">
                <div className="mb-1.5 flex items-center justify-between">
                  <span className="text-[10px] font-medium text-ink-2">Claude Code</span>
                  <button
                    onClick={() => void copy(cli, '命令')}
                    className="flex items-center gap-1 text-[9.5px] text-ink-4 hover:text-ink-2"
                  >
                    <Copy size={10} /> 复制
                  </button>
                </div>
                <code className="block overflow-x-auto whitespace-pre-wrap break-all rounded-[8px] bg-inset/60 px-2.5 py-2 font-mono text-[9.5px] leading-relaxed text-ink-3">
                  {cli}
                </code>
              </div>
            </div>
          </section>

          <section className="card overflow-hidden">
            <div className="border-b border-line/70 px-4 py-3.5">
              <div className="flex items-center gap-2">
                <Waypoints size={14} className="text-accent" />
                <h2 className="font-serif text-[15.5px] font-medium text-ink">操作目标</h2>
              </div>
            </div>
            <div className="space-y-3 p-4">
              <div className="rounded-[10px] border border-line bg-inset/40 px-3 py-2.5">
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-2 text-[11.5px] font-medium text-ink">
                    <Monitor size={13} className="text-ink-3" /> 本机
                  </span>
                  <Badge tone="ok" className="h-[19px] px-1.5 text-[9px]">可用</Badge>
                </div>
                <div className="mt-1 truncate font-mono text-[9.5px] text-ink-4">
                  {mcp.workspace}
                </div>
              </div>
              <div
                className={cn(
                  'rounded-[10px] border px-3 py-2.5',
                  remoteConnected
                    ? 'border-accent/25 bg-accent-soft/25'
                    : 'border-line bg-inset/30',
                )}
              >
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-2 text-[11.5px] font-medium text-ink">
                    <Bot size={13} className="text-ink-3" /> 远端会话
                  </span>
                  <Badge
                    tone={remoteConnected ? (remote?.viewOnly ? 'warn' : 'ok') : 'neutral'}
                    className="h-[19px] px-1.5 text-[9px]"
                  >
                    {remoteConnected
                      ? remote?.viewOnly
                        ? '仅查看'
                        : '可控制'
                      : '未连接'}
                  </Badge>
                </div>
                <div className="mt-1 truncate text-[10px] text-ink-3">
                  {remoteConnected
                    ? `${remote?.name || '目标设备'} · ${remote?.route || '加密会话'}`
                    : '在设备页建立远程会话后，Agent 可用 target=remote 操作目标。'}
                </div>
              </div>
              <div className="flex items-center gap-1.5 text-[9.5px] leading-relaxed text-ink-4">
                <LockKeyhole size={10} className="shrink-0" />
                <span>远端调用仅在控制会话中可用，不经过任何第三方服务器。</span>
              </div>
              <div className="mt-1 text-[9px] leading-relaxed text-ink-4">
                远端目标需要运行 MeshDesk Windows 客户端；Linux 服务器请使用 SSH 页面，MCP 暂未提供 SSH 执行通道。
              </div>
            </div>
          </section>

          <section className="rounded-[14px] border border-line/70 bg-surface/50 p-4">
            <div className="flex items-center gap-2">
              <ShieldCheck size={14} className="text-ok" />
              <span className="text-[11.5px] font-medium text-ink">安全边界</span>
            </div>
            <ul className="mt-2 space-y-1.5 text-[10px] leading-relaxed text-ink-3">
              <li>· 服务默认只绑定 127.0.0.1，不暴露到局域网。</li>
              <li>· 所有工具调用都校验 Token 与主机侧权限。</li>
              <li>· 文件路径被限制在工作区，命令有超时与输出上限。</li>
              <li>· 危险能力默认关闭，随时可以一键收回。</li>
            </ul>
          </section>
        </div>
      </div>
    </div>
  );
}

function PlugIcon() {
  return (
    <span className="flex h-7 w-7 items-center justify-center rounded-[8px] bg-accent-soft text-accent">
      <Sparkles size={13} />
    </span>
  );
}
