import { useEffect, useState } from 'react';
import {
  Copy,
  History as HistoryIcon,
  House,
  Monitor,
  MonitorSmartphone,
  Moon,
  Settings2,
  Sparkles,
  Sun,
  TerminalSquare,
} from 'lucide-react';
import { useApp } from '../store/app';
import { bridge } from '../lib/bridge';
import { Avatar } from './Logo';
import { StatusDot, Switch, Tooltip, cn } from './ui/primitives';
import type { Page } from '../store/app';

const navItems: Array<{ key: Page; label: string; icon: React.ReactNode }> = [
  { key: 'home', label: '概览', icon: <House size={16.5} strokeWidth={1.75} /> },
  { key: 'devices', label: '设备', icon: <MonitorSmartphone size={16.5} strokeWidth={1.75} /> },
  { key: 'history', label: '记录', icon: <HistoryIcon size={16.5} strokeWidth={1.75} /> },
  { key: 'ssh', label: 'SSH', icon: <TerminalSquare size={16.5} strokeWidth={1.75} /> },
  { key: 'ai', label: 'AI 接入', icon: <Sparkles size={16.5} strokeWidth={1.75} /> },
  { key: 'settings', label: '设置', icon: <Settings2 size={16.5} strokeWidth={1.75} /> },
];

export function Sidebar() {
  const snapshot = useApp((s) => s.snapshot);
  const page = useApp((s) => s.page);
  const setPage = useApp((s) => s.setPage);
  const updateSettings = useApp((s) => s.updateSettings);
  const updateInfo = useApp((s) => s.updateInfo);
  const setSettingsSection = useApp((s) => s.setSettingsSection);
  const pushToast = useApp((s) => s.pushToast);

  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = window.setInterval(() => setNow(Date.now()), 60_000);
    return () => window.clearInterval(t);
  }, []);

  if (!snapshot) {
    return <aside className="w-[236px] shrink-0 border-r border-line bg-[var(--sidebar-bg)]" />;
  }

  const { settings, identity, host } = snapshot;
  const theme = settings.theme;
  const ThemeIcon = theme === 'light' ? Sun : theme === 'dark' ? Moon : Monitor;
  const themeLabel = theme === 'light' ? '浅色' : theme === 'dark' ? '深色' : '跟随系统';

  const toggleHost = async (next: boolean) => {
    if (next && !host.passwordSet) {
      pushToast('warn', '请先设置连接密码');
      setPage('settings');
      return;
    }
    try {
      if (next) await bridge.startHost();
      else await bridge.stopHost();
    } catch (err) {
      pushToast('error', `无法启动监听：${String(err)}`);
    }
  };

  const cycleTheme = () => {
    const next = theme === 'light' ? 'dark' : theme === 'dark' ? 'system' : 'light';
    void updateSettings({ theme: next });
  };

  const copyCode = async () => {
    try {
      await navigator.clipboard.writeText(identity.code);
      pushToast('ok', '设备码已复制');
    } catch {
      pushToast('warn', '复制失败，请手动选择');
    }
  };

  return (
    <aside className="flex w-[236px] shrink-0 flex-col border-r border-line bg-[var(--sidebar-bg)]">
      <nav className="px-3 pt-2">
        <div className="flex flex-col gap-0.5">
          {navItems.map((item) => {
            const active = page === item.key;
            return (
              <button
                key={item.key}
                onClick={() => setPage(item.key)}
                className={cn(
                  'group flex h-[34px] w-full items-center gap-2.5 rounded-[8px] px-2.5 text-[13px] transition-all duration-150',
                  active
                    ? 'border border-line/80 bg-surface font-medium text-ink shadow-[0_1px_2px_rgba(31,30,29,0.05)]'
                    : 'border border-transparent text-ink-2 hover:bg-[color-mix(in_oklab,var(--surface)_60%,transparent)] hover:text-ink',
                )}
              >
                <span className={cn('transition-colors', active ? 'text-accent' : 'text-ink-3 group-hover:text-ink-2')}>
                  {item.icon}
                </span>
                <span className="flex-1 text-left">{item.label}</span>
                {item.key === 'home' && host.listening && (
                  <StatusDot tone="ok" size={5} pulse />
                )}
                {item.key === 'ssh' && snapshot.sshSessions > 0 && (
                  <span className="flex h-[16px] min-w-[16px] items-center justify-center rounded-full bg-ok-soft px-1 font-mono text-[9px] text-ok">
                    {snapshot.sshSessions}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        <div className="mx-2 my-3 h-px bg-line/70" />

        <div className="rounded-[11px] border border-line/80 bg-surface/65 p-3">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <StatusDot tone={host.listening ? 'ok' : 'idle'} pulse={host.listening} />
              <span className="text-[12px] font-medium text-ink">
                {host.listening ? '正在监听' : '监听已关闭'}
              </span>
            </div>
            <Switch
              size="sm"
              checked={host.listening}
              onChange={toggleHost}
              ariaLabel="允许远程连接"
            />
          </div>
          <div className="mt-1.5 pl-[13px] text-[10.5px] leading-relaxed text-ink-3">
            {host.listening
              ? `端口 ${host.port} · ${settings.lanDiscovery ? '局域网可发现' : '仅手动地址'}`
              : '开启后可被其他设备连接'}
          </div>
        </div>
      </nav>

      <div className="mt-auto p-3">
        <div className="flex items-center gap-2.5 rounded-[10px] px-2 py-2">
          <Avatar name={identity.name} platform={identity.platform} size={32} />
          <button
            onClick={copyCode}
            className="group min-w-0 flex-1 text-left"
            title="点击复制设备码"
          >
            <div className="truncate text-[12.5px] font-medium leading-tight text-ink">
              {identity.name}
            </div>
            <div className="mt-0.5 flex items-center gap-1 font-mono text-[9.5px] tracking-tight text-ink-3">
              <span className="truncate">{identity.code}</span>
              <Copy
                size={10}
                className="shrink-0 opacity-0 transition-opacity group-hover:opacity-70"
              />
            </div>
          </button>
          <Tooltip label={`外观：${themeLabel}`}>
            <button
              onClick={cycleTheme}
              className="flex h-8 w-8 items-center justify-center rounded-lg text-ink-3 transition-colors hover:bg-surface hover:text-ink"
              aria-label="切换外观"
            >
              <ThemeIcon size={15} strokeWidth={1.75} />
            </button>
          </Tooltip>
        </div>
        {updateInfo?.available && (
          <button
            onClick={() => {
              setPage('settings');
              setSettingsSection('about');
            }}
            className="mx-2 mt-1 flex w-[calc(100%-16px)] items-center justify-between rounded-[8px] border border-accent/20 bg-accent-soft/50 px-2 py-1.5 text-[9.5px] text-accent-ink transition-colors hover:bg-accent-soft"
          >
            <span className="flex items-center gap-1.5 font-medium">
              <span className="h-[5px] w-[5px] rounded-full bg-accent" />
              新版本 v{updateInfo.latest}
            </span>
            <span className="opacity-70">查看</span>
          </button>
        )}
        <div className="flex items-center justify-between px-2 pt-1 text-[9.5px] text-ink-4">
          <span>端到端加密</span>
          <span className="font-mono">v{snapshot.version.split(' ')[0]}</span>
        </div>
      </div>
    </aside>
  );
}
