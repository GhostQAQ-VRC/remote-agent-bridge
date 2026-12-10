import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import {
  ArrowUpRight,
  ChevronRight,
  CircleStop,
  Eraser,
  Plus,
  Save,
  Server,
  ShieldAlert,
  TerminalSquare,
  Trash2,
} from 'lucide-react';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import '@xterm/xterm/css/xterm.css';
import { useApp } from '../store/app';
import {
  connectSsh,
  disconnectSsh,
  getSshState,
  subscribeSsh,
  writeSsh,
} from '../lib/sshSession';
import { PageHeader } from '../components/PageHeader';
import { Badge, Button, StatusDot } from '../components/ui/primitives';
import { Modal, ModalFooter, ModalHeader } from '../components/ui/overlays';

const defaultQuick = ['ls -la', 'pwd', 'df -h', 'uname -a', 'top'];
const fieldClass =
  'h-10 w-full rounded-[9px] border border-line bg-surface px-3 text-[12px] text-ink outline-none transition-colors placeholder:text-ink-4 focus:border-accent/60';

export function Ssh() {
  const snapshot = useApp((s) => s.snapshot)!;
  const updateSettings = useApp((s) => s.updateSettings);
  const pushToast = useApp((s) => s.pushToast);
  const ssh = useSyncExternalStore(subscribeSsh, getSshState);
  const [host, setHost] = useState('');
  const [port, setPort] = useState('22');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [localError, setLocalError] = useState('');
  const [input, setInput] = useState('');
  const [history, setHistory] = useState<string[]>([]);
  const [historyIndex, setHistoryIndex] = useState(-1);
  const [editingQuick, setEditingQuick] = useState(false);
  const [draftQuick, setDraftQuick] = useState<string[]>([]);
  const terminalHost = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal | null>(null);
  const writtenSeq = useRef(-1);

  const quick = snapshot.settings.sshQuickCommands?.length
    ? snapshot.settings.sshQuickCommands
    : defaultQuick;
  const profiles = snapshot.settings.sshProfiles ?? [];
  const connecting = ssh.status === 'connecting';
  const error = localError || (ssh.status === 'error' && !ssh.id ? ssh.error : '');

  const portNumber = () => {
    const value = Number(port);
    if (!Number.isInteger(value) || value < 1 || value > 65535) {
      pushToast('warn', '端口需要在 1–65535 之间');
      return null;
    }
    return value;
  };

  const sameProfile = (
    p: { host: string; port: number; username: string },
    targetHost = host.trim(),
    targetPort = Number(port),
    targetUser = username.trim(),
  ) =>
    p.host.trim().toLowerCase() === targetHost.toLowerCase() &&
    p.port === targetPort &&
    p.username.trim().toLowerCase() === targetUser.toLowerCase();

  const saveProfile = () => {
    if (!host.trim() || !username.trim()) {
      pushToast('warn', '请先填写主机和用户名');
      return;
    }
    const targetPort = portNumber();
    if (!targetPort) return;
    const latest = useApp.getState().snapshot;
    const currentProfiles = latest?.settings.sshProfiles ?? [];
    const existing = currentProfiles.find((p) =>
      sameProfile(p, host.trim(), targetPort, username.trim()),
    );
    if (existing) {
      pushToast('info', '这台服务器已在常用列表中');
      return;
    }
    const next = [
      {
        id: crypto.randomUUID(),
        name: `${username.trim()}@${host.trim()}`,
        host: host.trim(),
        port: targetPort,
        username: username.trim(),
        lastConnectedAt: 0,
      },
      ...currentProfiles,
    ];
    void updateSettings({ sshProfiles: next });
    pushToast('ok', '已保存到常用服务器');
  };

  const removeProfile = (id: string) => {
    if (!window.confirm('删除这条常用服务器？')) return;
    const currentProfiles = useApp.getState().snapshot?.settings.sshProfiles ?? [];
    void updateSettings({ sshProfiles: currentProfiles.filter((p) => p.id !== id) });
  };

  const useProfile = (profile: (typeof profiles)[number]) => {
    setHost(profile.host);
    setPort(String(profile.port));
    setUsername(profile.username);
    setPassword('');
    setLocalError('');
  };

  // Re-create the terminal whenever a new session id appears. The session
  // itself lives outside this component, so switching pages no longer kills
  // the SSH connection.
  useEffect(() => {
    if (!ssh.id || !terminalHost.current) return;
    const term = new Terminal({
      cursorBlink: true,
      fontFamily: '"JetBrains Mono Variable", Consolas, monospace',
      fontSize: 12,
      lineHeight: 1.35,
      scrollback: 5000,
      theme: {
        background: '#151412',
        foreground: '#ece7dc',
        cursor: '#d97757',
        selectionBackground: '#4a4238',
        black: '#23211d',
        red: '#e08274',
        green: '#8fbf9f',
        yellow: '#d6a84f',
        blue: '#8fa8d8',
        magenta: '#c08bab',
        cyan: '#7fb7b7',
        white: '#ece7dc',
      },
    });
    const addon = new FitAddon();
    term.loadAddon(addon);
    term.open(terminalHost.current);
    addon.fit();
    terminal.current = term;
    writtenSeq.current = -1;
    for (const chunk of getSshState().output) {
      term.write(chunk.data);
      writtenSeq.current = Math.max(writtenSeq.current, chunk.seq);
    }
    const resize = new ResizeObserver(() => {
      try {
        addon.fit();
      } catch {
        /* ignore */
      }
    });
    resize.observe(terminalHost.current);
    term.focus();
    return () => {
      resize.disconnect();
      term.dispose();
      terminal.current = null;
      writtenSeq.current = -1;
    };
  }, [ssh.id]);

  // Stream new output into the terminal without replaying the buffer.
  useEffect(() => {
    const term = terminal.current;
    if (!term) return;
    for (const chunk of ssh.output) {
      if (chunk.seq > writtenSeq.current) {
        term.write(chunk.data);
        writtenSeq.current = chunk.seq;
      }
    }
  }, [ssh.output]);

  const connect = async () => {
    if (!host.trim() || !username.trim()) {
      pushToast('warn', '请填写主机和用户名');
      return;
    }
    const targetPort = portNumber();
    if (!targetPort) return;
    setLocalError('');
    try {
      await connectSsh({
        host: host.trim(),
        port: targetPort,
        username: username.trim(),
        password,
        cols: 100,
        rows: 30,
      });
      setPassword('');
      // Read the latest snapshot instead of the render-time closure: another
      // settings update may have landed while the connection was opening.
      const latestProfiles = useApp.getState().snapshot?.settings.sshProfiles ?? [];
      const existing = latestProfiles.find((p) =>
        sameProfile(p, host.trim(), targetPort, username.trim()),
      );
      if (existing) {
        void updateSettings({
          sshProfiles: latestProfiles.map((p) =>
            p.id === existing.id ? { ...p, lastConnectedAt: Date.now() } : p,
          ),
        });
      }
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const send = (text: string) => {
    if (!ssh.id || !text) return;
    writeSsh(`${text}\r`);
    setHistory((h) => [...h.filter((item) => item !== text).slice(-30), text]);
    setHistoryIndex(-1);
    setInput('');
    terminal.current?.focus();
  };

  const disconnect = () => {
    disconnectSsh();
    setLocalError('');
    setInput('');
  };

  return (
    <div className="mx-auto flex h-full w-full max-w-[1160px] flex-col px-9 pb-6 pt-7">
      <PageHeader
        eyebrow={
          <>
            <span>SSH</span>
            <span className="h-[3px] w-[3px] rounded-full bg-ink-4" />
            <span>加密终端</span>
          </>
        }
        title="SSH 终端"
        description="不经过远程桌面，直接连接服务器的 shell。输出在上方终端，输入框在下方，常用命令在输入框上方。"
        actions={
          <>
            <Badge tone={snapshot.sshSessions > 0 ? 'ok' : 'neutral'} dot>
              SSH {snapshot.sshSessions} 台在线
            </Badge>
            {ssh.id ? (
              <Badge
                tone={
                  ssh.status === 'connected'
                    ? 'ok'
                    : ssh.status === 'error'
                      ? 'bad'
                      : 'warn'
                }
                dot
                pulse={ssh.status === 'connected'}
              >
                {ssh.status === 'connected'
                  ? '已连接'
                  : ssh.status === 'error'
                    ? '连接错误'
                    : '已关闭'}
              </Badge>
            ) : (
              <Badge tone="neutral" dot>未连接</Badge>
            )}
          </>
        }
      />

      {!ssh.id ? (
        <div className="mt-6 grid grid-cols-[minmax(0,1fr)_320px] items-start gap-5">
          <section className="card overflow-hidden">
            <div className="border-b border-line/70 px-5 py-4">
              <div className="flex items-center gap-2.5">
                <span className="flex h-8 w-8 items-center justify-center rounded-[9px] bg-accent-soft text-accent">
                  <TerminalSquare size={15} />
                </span>
                <div>
                  <h2 className="font-serif text-[16.5px] font-medium text-ink">新建 SSH 连接</h2>
                  <p className="mt-0.5 text-[11px] text-ink-3">密码认证 · PTY 终端 · 标准 22 端口</p>
                </div>
              </div>
            </div>
            <div className="grid grid-cols-[minmax(0,1fr)_110px] gap-3 px-5 py-4">
              <label className="block">
                <span className="mb-1.5 block text-[11px] font-medium text-ink-2">主机</span>
                <input
                  value={host}
                  onChange={(e) => setHost(e.target.value)}
                  placeholder="192.168.1.10 或 server.example.com"
                  className={fieldClass}
                  autoFocus
                />
              </label>
              <label className="block">
                <span className="mb-1.5 block text-[11px] font-medium text-ink-2">端口</span>
                <input value={port} onChange={(e) => setPort(e.target.value)} className={fieldClass} />
              </label>
              <label className="block">
                <span className="mb-1.5 block text-[11px] font-medium text-ink-2">用户名</span>
                <input
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder="root"
                  className={fieldClass}
                />
              </label>
              <label className="block">
                <span className="mb-1.5 block text-[11px] font-medium text-ink-2">密码</span>
                <input
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="仅保存在本次连接内"
                  className={fieldClass}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void connect();
                  }}
                />
              </label>
            </div>
            {error && (
              <div className="mx-5 mb-3 flex items-start gap-2 rounded-[8px] bg-bad-soft/60 px-3 py-2 text-[10.5px] text-bad">
                <ShieldAlert size={12} className="mt-px shrink-0" />
                {error}
              </div>
            )}
            <div className="flex items-center justify-between border-t border-line/60 px-5 py-3.5">
              <div className="text-[10px] text-ink-4">
                首次连接会记录服务器主机密钥指纹；后续指纹不一致将拒绝连接。
              </div>
              <div className="flex items-center gap-2">
                <Button
                  variant="secondary"
                  icon={<Save size={12} />}
                  onClick={saveProfile}
                >
                  保存常用
                </Button>
                <Button
                  variant="primary"
                  loading={connecting}
                  icon={<ArrowUpRight size={13} />}
                  onClick={() => void connect()}
                >
                  {connecting ? '连接中' : '连接'}
                </Button>
              </div>
            </div>
          </section>

          <div className="space-y-4">
            <div className="rounded-[14px] border border-line/70 bg-surface/55 p-4">
              <div className="flex items-center gap-2 text-[11.5px] font-medium text-ink">
                <Server size={13} className="text-accent" /> 常用服务器
                <span className="ml-auto text-[9px] text-ink-4">{profiles.length} 台</span>
              </div>
              {profiles.length === 0 ? (
                <div className="mt-2 text-[10px] leading-relaxed text-ink-4">
                  填写连接信息后点“保存常用”，下次可直接选回，不需要重新输入。
                </div>
              ) : (
                <div className="mt-2 max-h-[320px] space-y-1.5 overflow-y-auto pr-0.5">
                  {profiles.map((profile) => (
                    <div
                      key={profile.id}
                      className="group flex items-center gap-1 rounded-[7px] border border-line/60 bg-surface px-2 py-1.5"
                    >
                      <button
                        onClick={() => useProfile(profile)}
                        className="min-w-0 flex-1 text-left"
                      >
                        <div className="truncate text-[10.5px] text-ink">{profile.name}</div>
                        <div className="truncate font-mono text-[9px] text-ink-4">
                          {profile.username}@{profile.host}:{profile.port}
                        </div>
                        {profile.lastConnectedAt > 0 && (
                          <div className="mt-0.5 text-[8.5px] text-ink-4">
                            最近连接 {new Date(profile.lastConnectedAt).toLocaleDateString('zh-CN')}
                          </div>
                        )}
                      </button>
                      <button
                        onClick={() => removeProfile(profile.id)}
                        className="flex h-5 w-5 shrink-0 items-center justify-center rounded-[5px] text-ink-4 opacity-0 transition-opacity hover:bg-bad-soft hover:text-bad group-hover:opacity-100"
                        title="删除常用服务器"
                      >
                        <Trash2 size={10} />
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
            <div className="rounded-[14px] border border-line/70 bg-surface/55 p-4">
              <div className="flex items-center gap-2 text-[11.5px] font-medium text-ink">
                <Server size={13} className="text-accent" /> 连接能力
              </div>
              <div className="mt-2 space-y-1.5 text-[10px] leading-relaxed text-ink-3">
                <div>· 密码认证与交互式 PTY</div>
                <div>· ANSI 色彩、滚动回看与复制</div>
                <div>· 常用命令本机持久化</div>
              </div>
            </div>
            <div className="rounded-[14px] border border-line/70 bg-surface/55 p-4">
              <div className="flex items-center gap-2 text-[11.5px] font-medium text-ink">
                <TerminalSquare size={13} className="text-accent" /> 常用命令
              </div>
              <div className="mt-2 flex flex-wrap gap-1.5">
                {quick.slice(0, 8).map((cmd) => (
                  <code
                    key={cmd}
                    className="rounded-full border border-line bg-inset/60 px-2 py-1 font-mono text-[9.5px] text-ink-3"
                  >
                    {cmd}
                  </code>
                ))}
              </div>
            </div>
          </div>
        </div>
      ) : (
        <div className="mt-5 flex min-h-0 flex-1 flex-col overflow-hidden rounded-[16px] border border-line bg-[#151412] shadow-[0_30px_80px_-40px_rgba(0,0,0,0.7)]">
          <div className="flex items-center justify-between border-b border-white/[0.07] px-4 py-3">
            <div className="flex items-center gap-2.5">
              <StatusDot
                tone={ssh.status === 'connected' ? 'ok' : ssh.status === 'error' ? 'bad' : 'warn'}
                pulse={ssh.status === 'connected'}
              />
              <span className="font-mono text-[11px] text-white/80">
                {ssh.username}@{ssh.host}:{ssh.port}
              </span>
              <span className="text-[10px] text-white/30">SSH · PTY</span>
            </div>
            <div className="flex items-center gap-1">
              <button
                onClick={() => terminal.current?.clear()}
                className="flex h-7 items-center gap-1 rounded-[6px] px-2 text-[10px] text-white/50 hover:bg-white/10 hover:text-white/80"
              >
                <Eraser size={12} /> 清屏
              </button>
              <button
                onClick={disconnect}
                className="flex h-7 items-center gap-1 rounded-[6px] px-2 text-[10px] text-[#f0a596] hover:bg-[#b03a2c]/25"
              >
                <CircleStop size={12} /> 断开
              </button>
            </div>
          </div>
          <div ref={terminalHost} className="min-h-[320px] flex-1 px-3 py-2" />
          <div className="border-t border-white/[0.07] bg-[#1b1917] px-4 py-3">
            <div className="mb-2 flex items-center gap-2">
              <span className="shrink-0 text-[9.5px] uppercase tracking-[0.1em] text-white/30">
                常用命令
              </span>
              <div className="flex flex-1 gap-1.5 overflow-x-auto">
                {quick.map((cmd) => (
                  <button
                    key={cmd}
                    onClick={() => setInput(cmd)}
                    onDoubleClick={() => send(cmd)}
                    title="单击填入，双击执行"
                    className="shrink-0 rounded-full border border-white/10 bg-white/[0.04] px-2.5 py-1 font-mono text-[9.5px] text-white/60 transition-colors hover:border-white/20 hover:text-white/90"
                  >
                    {cmd}
                  </button>
                ))}
              </div>
              <button
                onClick={() => {
                  setDraftQuick([...quick]);
                  setEditingQuick(true);
                }}
                className="flex h-6 w-6 shrink-0 items-center justify-center rounded-[6px] text-white/40 hover:bg-white/10 hover:text-white/75"
                title="编辑常用命令"
              >
                <Plus size={12} />
              </button>
            </div>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                send(input);
              }}
              className="flex items-center gap-2"
            >
              <span className="font-mono text-[13px] text-[#8fbf9f]">$</span>
              <input
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'ArrowUp') {
                    e.preventDefault();
                    const next = Math.min(history.length - 1, historyIndex + 1);
                    setHistoryIndex(next);
                    setInput(history[history.length - 1 - next] ?? '');
                  } else if (e.key === 'ArrowDown') {
                    e.preventDefault();
                    const next = Math.max(-1, historyIndex - 1);
                    setHistoryIndex(next);
                    setInput(next < 0 ? '' : (history[history.length - 1 - next] ?? ''));
                  }
                }}
                placeholder="输入命令后回车执行…"
                className="h-10 min-w-0 flex-1 rounded-[8px] border border-white/10 bg-black/25 px-3 font-mono text-[12px] text-white outline-none placeholder:text-white/25 focus:border-[#6fbb95]/50"
                autoFocus
              />
              <button
                type="submit"
                className="flex h-10 items-center gap-1.5 rounded-[8px] bg-[#6fbb95]/15 px-3.5 text-[11px] font-medium text-[#a5dcc0] hover:bg-[#6fbb95]/25"
              >
                运行 <ChevronRight size={12} />
              </button>
            </form>
            <div className="mt-2 flex items-center gap-3 text-[9px] text-white/25">
              <span>↑↓ 历史</span>
              <button onClick={() => writeSsh('\u0003')} className="hover:text-white/60">
                Ctrl+C
              </button>
              <button onClick={() => writeSsh('\u0004')} className="hover:text-white/60">
                Ctrl+D
              </button>
              <span className="ml-auto">主机密钥首次自动接受</span>
            </div>
          </div>
        </div>
      )}

      <Modal open={editingQuick} onClose={() => setEditingQuick(false)} width={480}>
        <ModalHeader
          eyebrow="SSH"
          title="编辑常用命令"
          description="这些命令会显示在输入框上方，保存在本机。"
          icon={<TerminalSquare size={18} />}
          onClose={() => setEditingQuick(false)}
        />
        <div className="max-h-[320px] space-y-2 overflow-y-auto px-6 py-4">
          {draftQuick.map((cmd, index) => (
            <div key={`${index}-${cmd}`} className="flex items-center gap-2">
              <input
                value={cmd}
                onChange={(e) =>
                  setDraftQuick((list) => list.map((item, i) => (i === index ? e.target.value : item)))
                }
                className="h-9 min-w-0 flex-1 rounded-[8px] border border-line bg-surface px-2.5 font-mono text-[11px] text-ink outline-none focus:border-accent/50"
              />
              <button
                onClick={() => setDraftQuick((list) => list.filter((_, i) => i !== index))}
                className="flex h-8 w-8 items-center justify-center rounded-[7px] text-ink-4 hover:bg-bad-soft/50 hover:text-bad"
                aria-label="删除"
              >
                <Trash2 size={12} />
              </button>
            </div>
          ))}
          <button
            onClick={() => setDraftQuick((list) => [...list, ''])}
            className="flex h-9 w-full items-center justify-center gap-1.5 rounded-[8px] border border-dashed border-line text-[10.5px] text-ink-3 hover:border-line-2 hover:text-ink"
          >
            <Plus size={12} /> 添加命令
          </button>
        </div>
        <ModalFooter>
          <Button variant="ghost" onClick={() => setEditingQuick(false)}>
            取消
          </Button>
          <Button
            variant="primary"
            onClick={async () => {
              const cleaned = draftQuick.map((cmd) => cmd.trim()).filter(Boolean);
              await updateSettings({ sshQuickCommands: cleaned.length ? cleaned : defaultQuick });
              setEditingQuick(false);
              pushToast('ok', '常用命令已保存');
            }}
          >
            保存
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  );
}
