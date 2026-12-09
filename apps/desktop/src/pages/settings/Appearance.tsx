import { Check, Monitor, Moon, Sun } from 'lucide-react';
import { useApp } from '../../store/app';
import type { Settings } from '../../lib/types';
import { Segmented, Switch, cn } from '../../components/ui/primitives';
import { SettingRow, SettingsCard, TextField } from './controls';

type Theme = Settings['theme'];

const palettes = {
  light: {
    bg: '#FAF9F5',
    side: '#F1EFE7',
    card: '#FFFFFF',
    line: '#E5E0D4',
    ink: '#1F1E1D',
    accent: '#C2603C',
  },
  dark: {
    bg: '#1E1D1B',
    side: '#191817',
    card: '#292724',
    line: '#3A3832',
    ink: '#F2EFE7',
    accent: '#D97757',
  },
};

type AccentKey = Settings['accent'];
type StyleKey = Settings['uiStyle'];

const accents: Array<{ key: AccentKey; label: string; light: string; dark: string }> = [
  { key: 'clay', label: '陶土', light: '#C2603C', dark: '#D97757' },
  { key: 'sage', label: '鼠尾草', light: '#5F7D62', dark: '#8FB093' },
  { key: 'ocean', label: '深海', light: '#3B6F8D', dark: '#6EA8C5' },
  { key: 'plum', label: '梅紫', light: '#8A5A78', dark: '#C08BAB' },
  { key: 'amber', label: '琥珀', light: '#A56A1F', dark: '#D7A342' },
  { key: 'slate', label: '石墨', light: '#5B6774', dark: '#93A3B4' },
];

const styles: Array<{
  key: StyleKey;
  label: string;
  hint: string;
  bg: string;
  side: string;
  card: string;
  ink: string;
  line: string;
  soft: string;
  accent: string;
  radius: string;
}> = [
  {
    key: 'claude',
    label: 'Claude 经典',
    hint: '暖象牙纸感 · 衬线标题 · 柔和留白',
    bg: '#FAF9F5',
    side: '#F1EFE7',
    card: '#FFFEFB',
    ink: '#1F1E1D',
    line: '#E7E3D7',
    soft: '#F4E4DA',
    accent: '#C2603C',
    radius: '8px',
  },
  {
    key: 'modern',
    label: '现代极简',
    hint: '冷灰底 · 无衬线标题 · 紧凑圆角',
    bg: '#F6F7F9',
    side: '#EEF1F5',
    card: '#FFFFFF',
    ink: '#181B20',
    line: '#E3E7ED',
    soft: '#E2EDF3',
    accent: '#3B6F8D',
    radius: '5px',
  },
  {
    key: 'editorial',
    label: '纸感编辑',
    hint: '高对比纸面 · 细边框 · 编辑排版',
    bg: '#FCFBF7',
    side: '#F4F1E6',
    card: '#FFFEFA',
    ink: '#151310',
    line: '#DDD5C4',
    soft: '#EFE9DB',
    accent: '#8A5A78',
    radius: '3px',
  },
  {
    key: 'soft',
    label: '柔雾',
    hint: '暖粉底 · 大圆角 · 低对比阴影',
    bg: '#FBF7F5',
    side: '#F8F1EE',
    card: '#FFFDFC',
    ink: '#2B2321',
    line: '#EEE1DC',
    soft: '#F4EBE7',
    accent: '#A56A1F',
    radius: '12px',
  },
];

type Palette = typeof palettes.light;

function MiniWindow({ p, clipRight }: { p: Palette; clipRight?: boolean }) {
  return (
    <div
      className="absolute inset-0"
      style={{
        background: p.bg,
        clipPath: clipRight ? 'inset(0 0 0 50%)' : undefined,
      }}
    >
      <div
        className="flex h-[14px] items-center gap-[3px] border-b px-1.5"
        style={{ background: p.side, borderColor: p.line }}
      >
        <span className="h-[3px] w-[3px] rounded-full bg-[#ff5f57]" />
        <span className="h-[3px] w-[3px] rounded-full bg-[#febc2e]" />
        <span className="h-[3px] w-[3px] rounded-full bg-[#28c840]" />
      </div>
      <div className="flex h-[calc(100%-14px)]">
        <div className="w-[27%] border-r p-1.5" style={{ background: p.side, borderColor: p.line }}>
          <div className="h-[2px] w-[55%] rounded-full" style={{ background: p.accent }} />
          <div className="mt-1.5 h-[2px] w-[72%] rounded-full opacity-25" style={{ background: p.ink }} />
          <div className="mt-1 h-[2px] w-[50%] rounded-full opacity-20" style={{ background: p.ink }} />
        </div>
        <div className="flex-1 p-1.5">
          <div className="h-[2px] w-[38%] rounded-full opacity-60" style={{ background: p.ink }} />
          <div className="mt-1.5 flex gap-1">
            <div
              className="h-[15px] flex-[1.3] rounded-[2px] border"
              style={{ background: p.card, borderColor: p.line }}
            />
            <div
              className="h-[15px] flex-1 rounded-[2px] border"
              style={{ background: p.card, borderColor: p.line }}
            />
          </div>
          <div className="mt-1.5 h-[6px] w-[42%] rounded-[2px]" style={{ background: p.accent }} />
        </div>
      </div>
    </div>
  );
}

function ThemePreview({ mode }: { mode: Theme }) {
  return (
    <div className="relative h-[78px] overflow-hidden rounded-[8px] border border-black/[0.08]">
      {mode === 'system' ? (
        <>
          <MiniWindow p={palettes.light} />
          <MiniWindow p={palettes.dark} clipRight />
          <div className="absolute inset-y-0 left-1/2 w-px bg-black/20" />
        </>
      ) : (
        <MiniWindow p={mode === 'dark' ? palettes.dark : palettes.light} />
      )}
    </div>
  );
}

function ThemeOption({
  mode,
  label,
  icon,
  active,
  onClick,
}: {
  mode: Theme;
  label: string;
  icon: React.ReactNode;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        'rounded-[12px] border p-2 text-left transition-all duration-150',
        active
          ? 'border-accent/70 bg-accent-soft/25 shadow-[0_0_0_1px_color-mix(in_oklab,var(--accent)_55%,transparent)]'
          : 'border-line hover:border-line-2 hover:bg-surface-2/40',
      )}
    >
      <ThemePreview mode={mode} />
      <div className="mt-2 flex items-center justify-between px-0.5">
        <span className="flex items-center gap-1.5 text-[11.5px] font-medium text-ink">
          <span className={cn(active ? 'text-accent' : 'text-ink-4')}>{icon}</span>
          {label}
        </span>
        <span
          className={cn(
            'flex h-[14px] w-[14px] items-center justify-center rounded-full border',
            active ? 'border-accent bg-accent text-white' : 'border-line-2',
          )}
        >
          {active && <Check size={9} strokeWidth={3} />}
        </span>
      </div>
    </button>
  );
}

export function Appearance() {
  const snapshot = useApp((s) => s.snapshot)!;
  const updateSettings = useApp((s) => s.updateSettings);
  const { settings } = snapshot;

  return (
    <div className="space-y-4">
      <SettingsCard title="外观" description="界面会跟随选择立即切换，设置保存在本机。">
        <div className="grid grid-cols-3 gap-3 py-4">
          <ThemeOption
            mode="light"
            label="浅色"
            icon={<Sun size={12} />}
            active={settings.theme === 'light'}
            onClick={() => void updateSettings({ theme: 'light' })}
          />
          <ThemeOption
            mode="dark"
            label="深色"
            icon={<Moon size={12} />}
            active={settings.theme === 'dark'}
            onClick={() => void updateSettings({ theme: 'dark' })}
          />
          <ThemeOption
            mode="system"
            label="跟随系统"
            icon={<Monitor size={12} />}
            active={settings.theme === 'system'}
            onClick={() => void updateSettings({ theme: 'system' })}
          />
        </div>
      </SettingsCard>

      <SettingsCard title="强调色" description="只改变强调色与选中态，不影响内容的可读性。">
        <div className="grid grid-cols-6 gap-2 py-4">
          {accents.map((a) => {
            const active = settings.accent === a.key;
            return (
              <button
                key={a.key}
                type="button"
                onClick={() => void updateSettings({ accent: a.key })}
                className={cn(
                  'group flex flex-col items-center gap-2 rounded-[10px] border px-1 py-2.5 transition-all duration-150',
                  active
                    ? 'border-accent/70 bg-accent-soft/25'
                    : 'border-line hover:border-line-2 hover:bg-surface-2/40',
                )}
              >
                <span
                  className="relative flex h-7 w-7 items-center justify-center rounded-full shadow-[inset_0_0_0_1px_rgba(0,0,0,0.08)]"
                  style={{
                    background: `linear-gradient(135deg, ${a.light} 0 50%, ${a.dark} 50% 100%)`,
                  }}
                >
                  {active && (
                    <span className="flex h-4 w-4 items-center justify-center rounded-full bg-white/90 text-ink shadow-sm">
                      <Check size={9} strokeWidth={3} />
                    </span>
                  )}
                </span>
                <span className={cn('text-[10.5px]', active ? 'font-medium text-ink' : 'text-ink-3')}>
                  {a.label}
                </span>
              </button>
            );
          })}
        </div>
      </SettingsCard>

      <SettingsCard title="界面风格" description="同一套信息架构，不同的材质、圆角与排版气质。">
        <div className="grid grid-cols-2 gap-3 py-4">
          {styles.map((v) => {
            const active = settings.uiStyle === v.key;
            return (
              <button
                key={v.key}
                type="button"
                onClick={() => void updateSettings({ uiStyle: v.key })}
                className={cn(
                  'group overflow-hidden rounded-[12px] border text-left transition-all duration-150',
                  active
                    ? 'border-accent/70 bg-accent-soft/20 shadow-[0_0_0_1px_color-mix(in_oklab,var(--accent)_50%,transparent)]'
                    : 'border-line hover:border-line-2 hover:bg-surface-2/30',
                )}
              >
                <div className="relative h-[64px] p-2" style={{ background: v.bg }}>
                  <div className="flex h-full overflow-hidden" style={{ borderRadius: v.radius }}>
                    <div
                      className="w-[26%] p-1.5"
                      style={{ background: v.side, borderRight: `1px solid ${v.line}` }}
                    >
                      <div className="h-[2px] w-[70%] rounded-full" style={{ background: v.accent }} />
                      <div className="mt-1.5 h-[2px] w-[84%] rounded-full opacity-25" style={{ background: v.ink }} />
                      <div className="mt-1 h-[2px] w-[58%] rounded-full opacity-20" style={{ background: v.ink }} />
                    </div>
                    <div className="flex-1 p-2" style={{ background: v.card }}>
                      <div className="h-[2px] w-[42%] rounded-full opacity-70" style={{ background: v.ink }} />
                      <div className="mt-1.5 h-[2px] w-[72%] rounded-full opacity-25" style={{ background: v.ink }} />
                      <div className="mt-2 flex gap-1">
                        <div className="h-3 flex-1 rounded-[2px]" style={{ background: v.soft }} />
                        <div className="h-3 flex-1 rounded-[2px]" style={{ background: v.soft }} />
                      </div>
                    </div>
                  </div>
                </div>
                <div className="flex items-start justify-between gap-2 px-3 py-2.5">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[11.5px] font-medium text-ink">{v.label}</span>
                      {v.key === 'claude' && (
                        <span className="rounded-full bg-accent-soft px-1.5 py-[1px] text-[8.5px] font-medium text-accent-ink">
                          默认
                        </span>
                      )}
                    </div>
                    <div className="mt-0.5 text-[9.5px] leading-relaxed text-ink-4">{v.hint}</div>
                  </div>
                  <span
                    className={cn(
                      'mt-0.5 flex h-[14px] w-[14px] shrink-0 items-center justify-center rounded-full border',
                      active ? 'border-accent bg-accent text-white' : 'border-line-2',
                    )}
                  >
                    {active && <Check size={9} strokeWidth={3} />}
                  </span>
                </div>
              </button>
            );
          })}
        </div>
      </SettingsCard>

      <SettingsCard title="本机" description="这些信息会出现在分享二维码与其他设备的列表中。">
        <SettingRow
          title="设备名称"
          description="留空时使用系统主机名。"
          control={
            <TextField
              value={settings.deviceName}
              onCommit={(v) => {
                if (v.trim()) void updateSettings({ deviceName: v.trim() });
              }}
              ariaLabel="设备名称"
              className="w-[200px]"
            />
          }
        />
        <SettingRow
          title="界面语言"
          description="English 界面正在准备中。"
          control={
            <Segmented
              value={settings.language}
              onChange={(v) => void updateSettings({ language: v })}
              options={[
                { value: 'zh', label: '简体中文' },
                { value: 'en', label: 'English' },
              ]}
            />
          }
        />
        <SettingRow
          title="关闭窗口时最小化到托盘"
          description="点击标题栏关闭按钮或 Alt+F4 时隐藏到系统托盘，后台保持连接。托盘菜单可退出。"
          control={
            <Switch
              checked={settings.minimizeToTray}
              onChange={(v) => void updateSettings({ minimizeToTray: v })}
              ariaLabel="关闭窗口时最小化到托盘"
            />
          }
        />
        <SettingRow
          title="开机启动"
          description="登录 Windows 后自动启动 MeshDesk，并最小化到托盘。默认关闭。"
          control={
            <Switch
              checked={settings.startWithWindows}
              onChange={(v) => void updateSettings({ startWithWindows: v })}
              ariaLabel="开机启动"
            />
          }
        />
        <SettingRow
          title="减少动画"
          description="关闭页面过渡、脉冲与雷达动画。系统级减少动态效果始终生效。"
          control={
            <Switch
              checked={settings.reduceMotion}
              onChange={(v) => void updateSettings({ reduceMotion: v })}
              ariaLabel="减少动画"
            />
          }
          last
        />
      </SettingsCard>
    </div>
  );
}
