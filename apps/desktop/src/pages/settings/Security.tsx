import { useState } from 'react';
import {
  Copy,
  Eye,
  EyeOff,
  Fingerprint,
  KeyRound,
  Lock,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  Trash2,
} from 'lucide-react';
import { useApp } from '../../store/app';
import { bridge } from '../../lib/bridge';
import { formatDeviceCode, relativeTime } from '../../lib/format';
import { Badge, Button, PlatformIcon, Switch, cn } from '../../components/ui/primitives';
import { Modal, ModalFooter, ModalHeader } from '../../components/ui/overlays';
import { SettingRow, SettingsCard, SettingsNote } from './controls';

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
  const bytes = new Uint32Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join('');
}

function PasswordModal({ open, onClose, isSet }: { open: boolean; onClose: () => void; isSet: boolean }) {
  const pushToast = useApp((s) => s.pushToast);
  const [pw, setPw] = useState('');
  const [confirm, setConfirm] = useState('');
  const [show, setShow] = useState(false);
  const [saving, setSaving] = useState(false);
  const st = strength(pw);
  const valid = pw.length >= 8 && pw === confirm;

  const close = () => {
    setPw('');
    setConfirm('');
    setShow(false);
    onClose();
  };

  return (
    <Modal open={open} onClose={close} width={430}>
      <ModalHeader
        eyebrow="连接密码"
        title={isSet ? '修改连接密码' : '设置连接密码'}
        description="其他设备连接这台电脑时需要输入。密码只保存为 Argon2id 哈希。"
        icon={<KeyRound size={18} />}
        onClose={close}
      />
      <div className="mt-5 space-y-3">
        <div>
          <div className="mb-1.5 flex items-center justify-between">
            <label className="eyebrow">新密码</label>
            <button
              onClick={() => {
                const p = randomPassword();
                setPw(p);
                setConfirm(p);
                setShow(true);
              }}
              className="flex items-center gap-1 text-[10.5px] font-medium text-ink-3 transition-colors hover:text-accent"
            >
              <RefreshCw size={10.5} />
              生成随机密码
            </button>
          </div>
          <div className="relative">
            <input
              type={show ? 'text' : 'password'}
              value={pw}
              onChange={(e) => setPw(e.target.value)}
              placeholder="至少 8 位"
              autoFocus
              className="h-10 w-full rounded-[9px] border border-line bg-surface px-3 pr-9 font-mono text-[12.5px] outline-none transition-all placeholder:font-sans placeholder:text-ink-4 focus:border-accent/50 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--accent)_10%,transparent)]"
            />
            <button
              onClick={() => setShow((v) => !v)}
              className="absolute right-2.5 top-1/2 -translate-y-1/2 text-ink-4 hover:text-ink-2"
              aria-label="显示密码"
            >
              {show ? <EyeOff size={13} /> : <Eye size={13} />}
            </button>
          </div>
          <div className="mt-1.5 flex items-center gap-1.5">
            <div className="flex flex-1 gap-1">
              {[0, 1, 2, 3].map((i) => (
                <div
                  key={i}
                  className="h-[3px] flex-1 rounded-full transition-colors"
                  style={{
                    background: i < st.score ? st.tone : 'var(--line)',
                    opacity: i < st.score ? 1 : 0.7,
                  }}
                />
              ))}
            </div>
            <span className="text-[10px] text-ink-4">{pw ? st.label : ''}</span>
          </div>
        </div>
        <div>
          <label className="eyebrow mb-1.5 block">确认密码</label>
          <input
            type={show ? 'text' : 'password'}
            value={confirm}
            onChange={(e) => setConfirm(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && valid) {
                void bridge.setPassword(pw).then(() => {
                  pushToast('ok', '连接密码已更新');
                  close();
                });
              }
            }}
            placeholder="再次输入"
            className={cn(
              'h-10 w-full rounded-[9px] border bg-surface px-3 font-mono text-[12.5px] outline-none transition-all placeholder:font-sans placeholder:text-ink-4',
              confirm && confirm !== pw
                ? 'border-bad/60 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--bad)_10%,transparent)]'
                : 'border-line focus:border-accent/50 focus:shadow-[0_0_0_3px_color-mix(in_oklab,var(--accent)_10%,transparent)]',
            )}
          />
          {confirm && confirm !== pw && (
            <div className="mt-1 text-[10px] text-bad">两次输入不一致</div>
          )}
        </div>
        <SettingsNote icon={<Lock size={11} />}>
          连续 5 次密码错误将锁定该来源 10 分钟。密码经加密通道传输，不会出现在日志中。
        </SettingsNote>
      </div>
      <ModalFooter>
        <Button variant="ghost" onClick={close}>
          取消
        </Button>
        <Button
          variant="primary"
          disabled={!valid}
          loading={saving}
          onClick={async () => {
            if (!valid) return;
            setSaving(true);
            try {
              await bridge.setPassword(pw);
              pushToast('ok', '连接密码已更新');
              close();
            } catch (err) {
              pushToast('error', `保存失败：${String(err)}`);
            } finally {
              setSaving(false);
            }
          }}
        >
          保存密码
        </Button>
      </ModalFooter>
    </Modal>
  );
}

export function Security() {
  const snapshot = useApp((s) => s.snapshot)!;
  const updateSettings = useApp((s) => s.updateSettings);
  const pushToast = useApp((s) => s.pushToast);
  const [pwOpen, setPwOpen] = useState(false);
  const [revealKey, setRevealKey] = useState(false);

  const { settings, host, identity, trusted } = snapshot;

  const copy = (text: string, label: string) => {
    void navigator.clipboard.writeText(text);
    pushToast('ok', `${label}已复制`);
  };

  return (
    <div className="space-y-4">
      <SettingsCard
        title="连接密码"
        description="用于验证控制端。每次连接都需要，除非该设备已被信任。"
        action={
          <Badge tone={host.passwordSet ? 'ok' : 'warn'} dot>
            {host.passwordSet ? '已设置' : '未设置'}
          </Badge>
        }
      >
        <SettingRow
          title="密码状态"
          description={
            host.passwordSet
              ? '保存为 Argon2id 哈希，无法查看原文。建议定期更换。'
              : '未设置密码时，其他设备无法完成连接。'
          }
          control={
            <Button variant="secondary" size="sm" icon={<KeyRound size={12.5} />} onClick={() => setPwOpen(true)}>
              {host.passwordSet ? '修改密码' : '设置密码'}
            </Button>
          }
        />
        <SettingRow
          title="双重验证"
          description="连接时额外要求 6 位动态验证码。"
          control={<Badge tone="neutral">计划中</Badge>}
        />
        <SettingRow
          title="锁屏时拒绝新连接"
          description="本机锁屏后，新的远程会话会被直接拒绝，不影响已建立的会话。"
          control={
            <Switch
              checked={settings.autoRejectOnLock}
              onChange={(v) => void updateSettings({ autoRejectOnLock: v })}
              ariaLabel="锁屏时拒绝"
            />
          }
          last
        />
      </SettingsCard>

      <SettingsCard
        title="设备身份"
        description="身份由首次运行时生成的 Ed25519 密钥对定义，私钥保存在系统安全存储中。"
      >
        <div className="flex items-center justify-between gap-4 py-3.5">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-[11px] border border-accent/15 bg-accent-soft text-accent-ink">
              <Fingerprint size={19} strokeWidth={1.6} />
            </div>
            <div>
              <div className="text-[12.5px] font-medium text-ink">安全码指纹</div>
              <div className="mt-0.5 text-[10.5px] text-ink-3">首次连接时两端显示的 6 位码由此派生</div>
            </div>
          </div>
          <button
            onClick={() => copy(identity.fingerprint, '指纹')}
            className="group flex items-center gap-2 rounded-[8px] border border-line bg-surface-2/50 px-2.5 py-1.5 font-mono text-[11px] text-ink-2 hover:border-line-2"
          >
            {identity.fingerprint}
            <Copy size={11} className="text-ink-4 group-hover:text-accent" />
          </button>
        </div>
        <SettingRow
          title="公钥"
          description="可安全公开，用于标识本机身份。"
          control={
            <div className="flex items-center gap-1.5">
              <span className="max-w-[190px] truncate rounded-[7px] border border-line bg-inset/60 px-2 py-1 font-mono text-[9.5px] text-ink-3">
                {revealKey ? identity.publicKey : `${identity.publicKey.slice(0, 14)}••••••••`}
              </span>
              <button
                onClick={() => setRevealKey((v) => !v)}
                className="text-ink-4 hover:text-ink-2"
                aria-label="显示公钥"
              >
                {revealKey ? <EyeOff size={12} /> : <Eye size={12} />}
              </button>
              <button
                onClick={() => copy(identity.publicKey, '公钥')}
                className="text-ink-4 hover:text-ink-2"
                aria-label="复制公钥"
              >
                <Copy size={12} />
              </button>
            </div>
          }
          last
        />
      </SettingsCard>

      <SettingsCard
        title="信任的设备"
        description="通过安全码确认过的设备。信任只影响体验，不绕过加密。"
        action={<span className="text-[10.5px] text-ink-4">{trusted.length} 台</span>}
      >
        {trusted.map((d, i) => (
          <div
            key={d.code}
            className={cn('flex items-center gap-3 py-3', i < trusted.length - 1 && 'border-b border-line/60')}
          >
            <PlatformIcon platform={d.platform} size="sm" />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5 text-[12px] font-medium text-ink">
                {d.name}
                <ShieldCheck size={11.5} className="text-ok/75" />
              </div>
              <div className="mt-0.5 truncate font-mono text-[9.5px] text-ink-4">
                {d.code} · {relativeTime(d.trustedAt)}确认
              </div>
            </div>
            <span className="hidden font-mono text-[9.5px] text-ink-4 sm:block">{d.fingerprint}</span>
            <button
              onClick={() => {
                void bridge.removeTrusted(d.code);
                pushToast('info', `已移除对 ${d.name} 的信任`);
              }}
              className="flex h-7 w-7 items-center justify-center rounded-[7px] text-ink-4 transition-colors hover:bg-bad-soft hover:text-bad"
              aria-label="移除信任"
            >
              <Trash2 size={13} />
            </button>
          </div>
        ))}
        {trusted.length === 0 && (
          <div className="flex flex-col items-center gap-2 py-8 text-center">
            <Smartphone size={18} className="text-ink-4" />
            <div className="text-[11.5px] text-ink-3">还没有信任的设备</div>
            <div className="text-[10.5px] text-ink-4">连接时确认 6 位安全码即可加入</div>
          </div>
        )}
      </SettingsCard>

      <PasswordModal open={pwOpen} onClose={() => setPwOpen(false)} isSet={host.passwordSet} />
    </div>
  );
}
