import { useEffect, useMemo, useState } from 'react';
import {
  ArrowLeft,
  ArrowRight,
  Check,
  Copy,
  Eye,
  EyeOff,
  KeyRound,
  Lock,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Zap,
} from 'lucide-react';
import { bridge } from '../lib/bridge';
import { useApp } from '../store/app';
import { Button, PlatformIcon, cn } from '../components/ui/primitives';
import { Logo, DecorativeMesh } from '../components/Logo';
import { QR } from '../components/QR';

function strength(pw: string): { score: number; label: string; tone: string } {
  let s = 0;
  if (pw.length >= 8) s++;
  if (pw.length >= 12) s++;
  if (/[A-Z]/.test(pw) && /[a-z]/.test(pw)) s++;
  if (/\d/.test(pw)) s++;
  if (/[^A-Za-z0-9]/.test(pw)) s++;
  const score = Math.min(4, s);
  const labels = ['太短', '一般', '尚可', '良好', '很强'];
  const tones = ['var(--bad)', 'var(--warn)', 'var(--warn)', 'var(--ok)', 'var(--ok)'];
  return { score, label: labels[score], tone: tones[score] };
}

function randomPassword(): string {
  const alphabet = 'abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789!@#$%^&*';
  const bytes = new Uint32Array(14);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join('');
}

const features = [
  {
    icon: <ShieldCheck size={15} />,
    title: '端到端加密',
    desc: 'X25519 握手 · 每帧 XSalsa20-Poly1305',
  },
  {
    icon: <Zap size={15} />,
    title: '直连优先',
    desc: '局域网、IPv6、虚拟局域网自动优选',
  },
  {
    icon: <Lock size={15} />,
    title: '不需要服务端',
    desc: '没有账号，没有云端通讯录',
  },
];

export function Onboarding() {
  const snapshot = useApp((s) => s.snapshot)!;
  const pushToast = useApp((s) => s.pushToast);
  const [step, setStep] = useState(0);
  const [name, setName] = useState(snapshot.settings.deviceName || '我的电脑');
  const [pw, setPw] = useState('');
  const [confirm, setConfirm] = useState('');
  const [show, setShow] = useState(false);
  const [finishing, setFinishing] = useState(false);
  const st = strength(pw);
  const identity = snapshot.identity;

  useEffect(() => {
    if (!snapshot.firstRun) return;
  }, [snapshot.firstRun]);

  const invite = useMemo(
    () => `meshdesk://device/${identity.code}?port=${snapshot.host.port}`,
    [identity.code, snapshot.host.port],
  );

  const finish = async (withPassword: boolean) => {
    setFinishing(true);
    try {
      await new Promise((r) => window.setTimeout(r, 550));
      await bridge.finishSetup(name.trim() || '我的电脑', withPassword ? pw : undefined);
      pushToast(
        withPassword ? 'ok' : 'info',
        withPassword
          ? `已就绪，正在监听 ${snapshot.host.port} 端口`
          : '已跳过密码设置，可随时在「安全」中启用',
      );
    } catch (e) {
      pushToast('error', `初始化失败：${String(e)}`);
      setFinishing(false);
    }
  };

  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-bg">
      <div className="pointer-events-none absolute inset-0">
        <div className="absolute -top-40 left-1/2 h-[520px] w-[820px] -translate-x-1/2 rounded-full bg-accent-soft/50 blur-[110px]" />
        <div className="absolute -bottom-48 -left-24 h-[420px] w-[520px] rounded-full bg-[#dfe6f5]/50 blur-[110px] dark:bg-[#26303f]/40" />
        <div className="absolute inset-0 opacity-[0.28] [background-image:radial-gradient(circle_at_1px_1px,color-mix(in_oklab,var(--ink)_14%,transparent)_1px,transparent_0)] [background-size:24px_24px] [mask-image:radial-gradient(ellipse_at_center,black,transparent_72%)]" />
        <DecorativeMesh className="absolute -bottom-6 left-[6%] h-[220px] w-[380px] text-accent opacity-[0.13]" />
      </div>

      <header className="relative flex items-center justify-between px-8 py-6">
        <Logo />
        <div className="flex items-center gap-2 text-[10.5px] text-ink-3">
          <Sparkles size={12} className="text-accent" />
          首次启动 · 约 1 分钟
        </div>
      </header>

      <div className="relative flex flex-1 items-center justify-center px-8 pb-12">
        <div className="grid w-full max-w-[980px] grid-cols-1 items-center gap-12 lg:grid-cols-[1fr_420px]">
          <div className="hidden lg:block">
            <div className="eyebrow mb-3 text-accent/80">MESHDESK · 首次启动</div>
            <h1 className="font-serif text-[46px] font-medium leading-[1.08] tracking-[-0.025em] text-ink">
              给这台电脑，
              <br />
              <span className="text-accent">织一张网。</span>
            </h1>
            <p className="mt-5 max-w-[420px] text-[13px] leading-relaxed text-ink-3">
              不用注册账号，不用记住服务器地址。输入设备码，就能连回你的电脑——没有服务端时也一样。
            </p>
            <div className="mt-8 space-y-4">
              {features.map((f) => (
                <div key={f.title} className="flex items-start gap-3">
                  <span className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-[9px] border border-line bg-surface/70 text-accent-ink">
                    {f.icon}
                  </span>
                  <div>
                    <div className="text-[12.5px] font-medium text-ink">{f.title}</div>
                    <div className="mt-0.5 text-[10.5px] text-ink-3">{f.desc}</div>
                  </div>
                </div>
              ))}
            </div>
          </div>

          <div className="card relative mx-auto w-full max-w-[420px] rounded-[22px] p-6 shadow-pop">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-1.5">
                {[0, 1, 2].map((i) => (
                  <span
                    key={i}
                    className={cn(
                      'h-[3px] rounded-full transition-all duration-300',
                      i < step ? 'w-6 bg-accent/55' : i === step ? 'w-8 bg-accent' : 'w-6 bg-line',
                    )}
                  />
                ))}
              </div>
              <span className="font-mono text-[10px] text-ink-4">0{step + 1} / 03</span>
            </div>

            <div className="mt-5" key={step}>
              {step === 0 && (
                <div className="anim-fade-up">
                  <h2 className="font-serif text-[25px] font-medium leading-tight tracking-[-0.015em] text-ink">
                    这台电脑叫什么？
                  </h2>
                  <p className="mt-1.5 text-[12px] leading-relaxed text-ink-3">
                    给对方一个一眼能认出的名字。之后可以随时修改。
                  </p>
                  <label className="eyebrow mb-1.5 mt-6 block">设备名称</label>
                  <input
                    autoFocus
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' && name.trim()) setStep(1);
                    }}
                    maxLength={24}
                    placeholder="例如：林间工作站"
                    className="h-11 w-full rounded-[10px] border border-line bg-surface px-3.5 text-[14px] outline-none transition-all placeholder:text-ink-4 focus:border-accent/50 focus:shadow-[0_0_0_4px_color-mix(in_oklab,var(--accent)_10%,transparent)]"
                  />
                  <div className="mt-3 flex items-center gap-2 rounded-[10px] border border-line/70 bg-surface-2/45 px-3 py-2.5">
                    <PlatformIcon platform={identity.platform} size="sm" />
                    <div className="text-[10.5px] text-ink-3">
                      这台设备 · {identity.platform === 'windows' ? 'Windows' : identity.platform === 'macos' ? 'macOS' : 'Linux'}
                    </div>
                    <span className="ml-auto font-mono text-[9.5px] text-ink-4">{identity.code}</span>
                  </div>
                  <Button
                    variant="primary"
                    className="mt-6 w-full"
                    disabled={!name.trim()}
                    trailing={<ArrowRight size={15} />}
                    onClick={() => setStep(1)}
                  >
                    继续
                  </Button>
                  <p className="mt-3 text-center text-[9.5px] text-ink-4">
                    首次连接会显示 6 位安全码，用于确认双方身份
                  </p>
                </div>
              )}

              {step === 1 && (
                <div className="anim-fade-up">
                  <h2 className="font-serif text-[25px] font-medium leading-tight tracking-[-0.015em] text-ink">
                    设置连接密码
                  </h2>
                  <p className="mt-1.5 text-[12px] leading-relaxed text-ink-3">
                    其他设备连接这台电脑时需要输入。只保存为 Argon2id 哈希。
                  </p>

                  <div className="mt-5">
                    <div className="mb-1.5 flex items-center justify-between">
                      <label className="eyebrow">密码</label>
                      <button
                        onClick={() => {
                          const p = randomPassword();
                          setPw(p);
                          setConfirm(p);
                          setShow(true);
                        }}
                        className="flex items-center gap-1 text-[10px] font-medium text-ink-3 transition-colors hover:text-accent"
                      >
                        <RefreshCw size={10} />
                        随机生成
                      </button>
                    </div>
                    <div className="relative">
                      <input
                        autoFocus
                        type={show ? 'text' : 'password'}
                        value={pw}
                        onChange={(e) => setPw(e.target.value)}
                        placeholder="至少 8 位"
                        className="h-11 w-full rounded-[10px] border border-line bg-surface px-3.5 pr-10 font-mono text-[13px] outline-none transition-all placeholder:font-sans placeholder:text-ink-4 focus:border-accent/50 focus:shadow-[0_0_0_4px_color-mix(in_oklab,var(--accent)_10%,transparent)]"
                      />
                      <button
                        onClick={() => setShow((v) => !v)}
                        className="absolute right-3 top-1/2 -translate-y-1/2 text-ink-4 hover:text-ink-2"
                      >
                        {show ? <EyeOff size={14} /> : <Eye size={14} />}
                      </button>
                    </div>
                    <div className="mt-2 flex items-center gap-1.5">
                      <div className="flex flex-1 gap-1">
                        {[0, 1, 2, 3].map((i) => (
                          <div
                            key={i}
                            className="h-[3px] flex-1 rounded-full"
                            style={{ background: i < st.score ? st.tone : 'var(--line)' }}
                          />
                        ))}
                      </div>
                      <span className="w-8 text-right text-[9.5px] text-ink-4">{pw ? st.label : ''}</span>
                    </div>
                  </div>

                  <div className="mt-4">
                    <label className="eyebrow mb-1.5 block">确认密码</label>
                    <input
                      type={show ? 'text' : 'password'}
                      value={confirm}
                      onChange={(e) => setConfirm(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' && pw.length >= 8 && pw === confirm) setStep(2);
                      }}
                      placeholder="再次输入"
                      className={cn(
                        'h-11 w-full rounded-[10px] border bg-surface px-3.5 font-mono text-[13px] outline-none transition-all placeholder:font-sans placeholder:text-ink-4',
                        confirm && confirm !== pw
                          ? 'border-bad/60 focus:shadow-[0_0_0_4px_color-mix(in_oklab,var(--bad)_10%,transparent)]'
                          : 'border-line focus:border-accent/50 focus:shadow-[0_0_0_4px_color-mix(in_oklab,var(--accent)_10%,transparent)]',
                      )}
                    />
                    {confirm && confirm !== pw && (
                      <div className="mt-1 text-[10px] text-bad">两次输入不一致</div>
                    )}
                  </div>

                  <div className="mt-5 flex gap-2">
                    <Button variant="ghost" icon={<ArrowLeft size={14} />} onClick={() => setStep(0)}>
                      上一步
                    </Button>
                    <Button
                      variant="primary"
                      className="flex-1"
                      disabled={pw.length < 8 || pw !== confirm}
                      trailing={<ArrowRight size={15} />}
                      onClick={() => setStep(2)}
                    >
                      继续
                    </Button>
                  </div>
                  <button
                    onClick={() => void finish(false)}
                    disabled={finishing}
                    className="mt-3 w-full text-center text-[10px] text-ink-4 transition-colors hover:text-ink-3"
                  >
                    暂时跳过 — 此电脑将保持不可被连接
                  </button>
                </div>
              )}

              {step === 2 && (
                <div className="anim-fade-up">
                  <div className="flex items-center gap-2">
                    <span className="flex h-8 w-8 items-center justify-center rounded-full bg-ok-soft text-ok">
                      <Check size={16} strokeWidth={2.5} />
                    </span>
                    <h2 className="font-serif text-[25px] font-medium leading-tight tracking-[-0.015em] text-ink">
                      一切就绪
                    </h2>
                  </div>
                  <p className="mt-2 text-[12px] leading-relaxed text-ink-3">
                    本机将开始监听，局域网内可被发现。你也可以把这串设备码交给对方。
                  </p>

                  <div className="mt-5 flex items-center gap-3 rounded-[12px] border border-line bg-surface-2/45 p-3">
                    <QR value={invite} size={72} />
                    <div className="min-w-0 flex-1">
                      <div className="eyebrow">本机设备码</div>
                      <div className="mt-1 break-all font-mono text-[13px] font-medium leading-snug tracking-[0.02em] text-ink">
                        {identity.code}
                      </div>
                      <button
                        onClick={() => {
                          void navigator.clipboard.writeText(identity.code);
                          pushToast('ok', '设备码已复制');
                        }}
                        className="mt-1.5 flex items-center gap-1 text-[10px] text-ink-3 hover:text-accent"
                      >
                        <Copy size={10} />
                        复制
                      </button>
                    </div>
                  </div>

                  <div className="mt-3 divide-y divide-line/70 overflow-hidden rounded-[12px] border border-line">
                    {[
                      ['设备名称', name],
                      ['监听端口', String(snapshot.host.port)],
                      ['连接密码', '已设置'],
                      ['加密', '端到端 · 指纹验证'],
                    ].map(([k, v]) => (
                      <div key={k} className="flex items-center justify-between px-3.5 py-2">
                        <span className="text-[10.5px] text-ink-3">{k}</span>
                        <span className="max-w-[210px] truncate text-[11px] font-medium text-ink">{v}</span>
                      </div>
                    ))}
                  </div>

                  <div className="mt-5 flex gap-2">
                    <Button variant="ghost" disabled={finishing} onClick={() => setStep(1)}>
                      上一步
                    </Button>
                    <Button
                      variant="primary"
                      className="flex-1"
                      loading={finishing}
                      trailing={!finishing ? <ArrowRight size={15} /> : undefined}
                      onClick={() => void finish(true)}
                    >
                      {finishing ? '正在启动监听…' : '开始使用'}
                    </Button>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      </div>

      <footer className="relative flex items-center justify-between px-8 pb-6 text-[9.5px] text-ink-4">
        <span className="flex items-center gap-1.5">
          <ShieldCheck size={10} />
          私钥保存在系统安全存储，不经过任何服务器
        </span>
        <span className="font-mono">MD/1</span>
      </footer>
    </div>
  );
}
