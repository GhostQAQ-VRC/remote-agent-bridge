import { Info, MonitorPlay, Network, Palette, ShieldCheck } from 'lucide-react';
import { useApp, type SettingsSection } from '../store/app';
import { cn } from '../components/ui/primitives';
import { PageHeader } from '../components/PageHeader';
import { Appearance } from './settings/Appearance';
import { Security } from './settings/Security';
import { NetworkSettings } from './settings/Network';
import { About } from './settings/About';
import { Streaming } from './settings/Streaming';

const sections: Array<{
  key: SettingsSection;
  label: string;
  hint: string;
  icon: React.ReactNode;
}> = [
  { key: 'appearance', label: '外观', hint: '主题 · 风格', icon: <Palette size={15.5} strokeWidth={1.7} /> },
  { key: 'streaming', label: '串流', hint: '编码 · 刷新率', icon: <MonitorPlay size={15.5} strokeWidth={1.7} /> },
  { key: 'security', label: '安全', hint: '密码 · 指纹', icon: <ShieldCheck size={15.5} strokeWidth={1.7} /> },
  { key: 'network', label: '网络接入', hint: '路径 · sidecar', icon: <Network size={15.5} strokeWidth={1.7} /> },
  { key: 'about', label: '关于', hint: '版本 · 诊断', icon: <Info size={15.5} strokeWidth={1.7} /> },
];

export function Settings() {
  const section = useApp((s) => s.settingsSection);
  const setSection = useApp((s) => s.setSettingsSection);

  return (
    <div className="mx-auto w-full max-w-[1040px] px-9 pb-16 pt-7">
      <PageHeader
        eyebrow={
          <>
            <span>设置</span>
            <span className="h-[3px] w-[3px] rounded-full bg-ink-4" />
            <span>保存在本机</span>
          </>
        }
        title="偏好设置"
        description="所有更改自动保存，不会同步到任何服务器。"
        actions={
          <div className="flex items-center gap-1.5 rounded-full border border-line bg-surface px-3 py-1.5 text-[10.5px] text-ink-3">
            <span className="h-[5px] w-[5px] rounded-full bg-ok" />
            自动保存
          </div>
        }
      />

      <div className="mt-6 grid grid-cols-[176px_minmax(0,1fr)] items-start gap-7">
        <nav className="sticky top-0 flex flex-col gap-0.5">
          {sections.map((s) => {
            const active = section === s.key;
            return (
              <button
                key={s.key}
                onClick={() => setSection(s.key)}
                className={cn(
                  'group flex items-center gap-2.5 rounded-[9px] border px-2.5 py-2 text-left transition-all duration-150',
                  active
                    ? 'border-line/80 bg-surface shadow-[0_1px_2px_rgba(31,30,29,0.05)]'
                    : 'border-transparent hover:bg-[color-mix(in_oklab,var(--surface)_60%,transparent)]',
                )}
              >
                <span
                  className={cn(
                    'transition-colors',
                    active ? 'text-accent' : 'text-ink-3 group-hover:text-ink-2',
                  )}
                >
                  {s.icon}
                </span>
                <span className="min-w-0 flex-1">
                  <span
                    className={cn(
                      'block text-[12.5px]',
                      active ? 'font-medium text-ink' : 'text-ink-2',
                    )}
                  >
                    {s.label}
                  </span>
                  <span className="mt-px block text-[9.5px] text-ink-4">{s.hint}</span>
                </span>
              </button>
            );
          })}
          <div className="mt-4 rounded-[10px] border border-line/70 bg-surface/45 px-3 py-2.5 text-[9.5px] leading-relaxed text-ink-3">
            配置存放于用户数据目录，设备身份私钥位于系统安全存储。
          </div>
        </nav>

        <div className="anim-fade-up min-w-0" key={section}>
          {section === 'appearance' && <Appearance />}
          {section === 'streaming' && <Streaming />}
          {section === 'security' && <Security />}
          {section === 'network' && <NetworkSettings />}
          {section === 'about' && <About />}
        </div>
      </div>
    </div>
  );
}
