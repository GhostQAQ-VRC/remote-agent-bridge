import { useEffect, useState } from 'react';
import { Gauge, Sparkles, TriangleAlert } from 'lucide-react';
import { useApp } from '../../store/app';
import { bridge } from '../../lib/bridge';
import type { CodecCaps } from '../../lib/types';
import { Badge, Segmented, cn } from '../../components/ui/primitives';
import { SettingRow, SettingsCard, SettingsNote } from './controls';

const fpsChoices = [30, 60, 90, 120, 144, 240, 300, 360];

export function Streaming() {
  const snapshot = useApp((s) => s.snapshot)!;
  const updateSettings = useApp((s) => s.updateSettings);
  const pushToast = useApp((s) => s.pushToast);
  const { settings, session } = snapshot;
  const [caps, setCaps] = useState<CodecCaps | null>(null);
  const [decodeH265, setDecodeH265] = useState<boolean | null>(null);

  useEffect(() => {
    void bridge.getCodecCaps().then(setCaps).catch(() => setCaps(null));
    void (async () => {
      if (typeof window === 'undefined' || !('VideoDecoder' in window)) {
        setDecodeH265(false);
        return;
      }
      try {
        const result = await VideoDecoder.isConfigSupported({
          codec: 'hvc1.1.6.L123.B0',
          codedWidth: 1920,
          codedHeight: 1080,
        });
        setDecodeH265(!!result.supported);
      } catch {
        setDecodeH265(false);
      }
    })();
  }, []);

  const remote = session?.displays.find((d) => d.id === session.displayId);
  const localHz = caps?.localRefreshHz ?? 0;
  const remoteHz = remote?.refreshHz ?? 0;
  const h264Hardware = caps?.h264Hardware ?? null;
  const h265Encoder = caps?.h265Encode ?? false;

  const chooseCodec = async (codec: 'auto' | 'h264' | 'h265') => {
    if (codec === 'h265' && (!h265Encoder || !decodeH265)) {
      pushToast('warn', '当前设备缺少 H.265 编码器或解码器，仍可保存但会自动回退 H.264');
    }
    await updateSettings({ codec });
  };

  return (
    <div className="space-y-4">
      <SettingsCard
        title="串流编码"
        description="编码在主机端执行，解码在控制端执行；两端能力会决定最终格式。"
        action={
          <Badge tone={settings.codec === 'h265' ? 'accent' : 'neutral'}>
            {settings.codec === 'auto' ? '自动' : settings.codec === 'h265' ? 'H.265' : 'H.264'}
          </Badge>
        }
      >
        <div className="grid grid-cols-3 gap-2 py-4">
          {(
            [
              ['auto', '自动', '兼容优先，默认 H.264'],
              ['h264', 'H.264', '兼容性最好'],
              ['h265', 'H.265', '更高压缩比，需编解码支持'],
            ] as const
          ).map(([value, label, hint]) => (
            <button
              key={value}
              onClick={() => void chooseCodec(value)}
              className={cn(
                'rounded-[11px] border px-3 py-3 text-left transition-all',
                settings.codec === value
                  ? 'border-accent/60 bg-accent-soft/25 shadow-[0_0_0_1px_color-mix(in_oklab,var(--accent)_45%,transparent)]'
                  : 'border-line hover:border-line-2 hover:bg-surface-2/40',
              )}
            >
              <div className="flex items-center justify-between">
                <span className="text-[12.5px] font-medium text-ink">{label}</span>
                {value === 'h265' && (
                  <Badge tone={h265Encoder && decodeH265 ? 'ok' : 'warn'} className="h-[18px] px-1.5 text-[9px]">
                    {h265Encoder && decodeH265 ? '可用' : '受限'}
                  </Badge>
                )}
              </div>
              <div className="mt-1 text-[10px] leading-relaxed text-ink-4">{hint}</div>
            </button>
          ))}
        </div>
        <div className="border-t border-line/60">
          <SettingRow
            title="H.264 编码器"
            description={
              h264Hardware
                ? `已检测到硬件编码器：${h264Hardware}`
                : '未检测到硬件 H.264，主机将使用 OpenH264 CPU 编码'
            }
            control={
              <Badge tone={h264Hardware ? 'ok' : 'neutral'}>
                {h264Hardware ? 'GPU' : 'CPU'}
              </Badge>
            }
          />
          <SettingRow
            title="H.265 编码器"
            description={h265Encoder ? '已检测到系统 Media Foundation HEVC 编码器' : '未检测到同步 HEVC 编码器，选择 H.265 会自动回退 H.264'}
            control={
              <Badge tone={h265Encoder ? 'ok' : 'warn'}>{h265Encoder ? '可用' : '不可用'}</Badge>
            }
          />
          <SettingRow
            title="H.265 解码器"
            description="由 WebView2 / WebCodecs 与系统 HEVC 扩展决定"
            control={
              <Badge tone={decodeH265 ? 'ok' : decodeH265 === null ? 'neutral' : 'warn'}>
                {decodeH265 === null ? '检测中' : decodeH265 ? '可用' : '不可用'}
              </Badge>
            }
            last
          />
        </div>
      </SettingsCard>

      <SettingsCard title="刷新率" description="默认 60 FPS；跟随模式取双方刷新率中较低的值。">
        <div className="grid grid-cols-2 gap-2 py-4">
          {(
            [
              ['fixed', '固定帧率', '按下面的最大帧率采集'],
              ['match', '跟随对方', '对方 144Hz → 144 FPS；本机只有 144Hz 时封顶'],
            ] as const
          ).map(([value, label, hint]) => (
            <button
              key={value}
              onClick={() => void updateSettings({ fpsMode: value })}
              className={cn(
                'rounded-[11px] border px-3.5 py-3 text-left transition-all',
                settings.fpsMode === value
                  ? 'border-accent/60 bg-accent-soft/25'
                  : 'border-line hover:border-line-2 hover:bg-surface-2/40',
              )}
            >
              <div className="flex items-center gap-2">
                {value === 'fixed' ? <Gauge size={13} className="text-accent" /> : <Sparkles size={13} className="text-accent" />}
                <span className="text-[12.5px] font-medium text-ink">{label}</span>
              </div>
              <div className="mt-1 text-[10px] leading-relaxed text-ink-4">{hint}</div>
            </button>
          ))}
        </div>
        <div className="border-t border-line/60">
          <SettingRow
            title="最大帧率"
            description={
              settings.fpsMode === 'match'
                ? '跟随模式会忽略此值，使用双方刷新率上限。'
                : `默认 60 FPS；当前本机显示器上限 ${localHz || '—'} Hz。`
            }
            control={
              <div className="flex items-center gap-2">
                <select
                  value={settings.maxFps}
                  disabled={settings.fpsMode === 'match'}
                  onChange={(e) => void updateSettings({ maxFps: Number(e.target.value) })}
                  className="h-8 rounded-[8px] border border-line bg-surface px-2 text-[11.5px] text-ink outline-none disabled:opacity-45"
                >
                  {fpsChoices.map((fps) => (
                    <option key={fps} value={fps}>
                      {fps} FPS
                    </option>
                  ))}
                </select>
              </div>
            }
          />
          <SettingRow
            title="本机刷新率"
            description="用于跟随模式的本地上限；多显示器时取主显示器。"
            control={<span className="font-mono text-[11px] text-ink-2">{localHz ? `${localHz} Hz` : '—'}</span>}
          />
          <SettingRow
            title="对方刷新率"
            description={session ? '来自当前会话主机的显示器信息。' : '建立会话后显示。'}
            control={<span className="font-mono text-[11px] text-ink-2">{remoteHz ? `${remoteHz} Hz` : '—'}</span>}
            last
          />
        </div>
      </SettingsCard>

      <SettingsNote icon={<TriangleAlert size={13} />} tone="neutral">
        实际帧率还会受到捕获、网络带宽与解码能力限制；H.265 在编码器或解码器不可用时自动回退
        H.264，不会让会话黑屏。
      </SettingsNote>
    </div>
  );
}
