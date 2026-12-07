import { useState } from 'react';
import {
  Download,
  FileText,
  FolderOpen,
  RefreshCw,
  ShieldCheck,
  Terminal,
  Trash2,
} from 'lucide-react';
import { useApp } from '../../store/app';
import { bridge } from '../../lib/bridge';
import { Badge, Button } from '../../components/ui/primitives';
import { Modal, ModalFooter, ModalHeader } from '../../components/ui/overlays';
import { MeshGlyph } from '../../components/Logo';
import { SettingsCard, SettingsNote } from './controls';

export function About() {
  const snapshot = useApp((s) => s.snapshot)!;
  const pushToast = useApp((s) => s.pushToast);
  const updateInfo = useApp((s) => s.updateInfo);
  const updateChecking = useApp((s) => s.updateChecking);
  const checkUpdate = useApp((s) => s.checkUpdate);
  const [clearOpen, setClearOpen] = useState(false);

  const { version, trusted, identity } = snapshot;

  return (
    <div className="space-y-4">
      <SettingsCard title="关于">
        <div className="flex items-center gap-4 py-5">
          <div className="flex h-14 w-14 items-center justify-center rounded-[16px] border border-line bg-surface-2/50 text-accent">
            <MeshGlyph size={34} />
          </div>
          <div className="flex-1">
            <div className="flex items-baseline gap-2">
              <span className="font-serif text-[22px] font-semibold tracking-[-0.015em] text-ink">
                MeshDesk
              </span>
              <span className="font-mono text-[10.5px] text-ink-4">v{version}</span>
            </div>
            <div className="mt-0.5 text-[11.5px] text-ink-3">
              精简、可控、P2P 优先的远程桌面。
            </div>
          </div>
          <Button
            variant="secondary"
            size="sm"
            loading={updateChecking}
            icon={<RefreshCw size={12.5} />}
            onClick={() => void checkUpdate(false)}
          >
            {updateChecking ? '检查中' : '检查更新'}
          </Button>
        </div>
        <div className="grid grid-cols-2 gap-x-6 gap-y-0 border-t border-line/60 py-1">
          {[
            ['协议', 'MD/1 · protobuf'],
            ['加密', 'X25519 · XSalsa20-Poly1305'],
            ['采集', 'DXGI Desktop Duplication'],
            ['编码', 'H.264 · H.265'],
            ['框架', 'Tauri 2 · Rust'],
            ['界面', 'React 19 · 自绘'],
          ].map(([k, v], i) => (
            <div
              key={k}
              className={`flex items-center justify-between border-line/60 py-2.5 ${i < 4 ? 'border-b' : ''}`}
            >
              <span className="text-[10.5px] text-ink-4">{k}</span>
              <span className="text-[10.5px] text-ink-2">{v}</span>
            </div>
          ))}
        </div>
        <div className="border-t border-line/60 py-3">
          <SettingsNote icon={<ShieldCheck size={11} />} tone="ok">
            核心协议、加密与采集为净室实现，仅参考公开行为，未复制 AGPL 代码。身份私钥存放于系统安全存储，界面不读取明文。
          </SettingsNote>
        </div>
      </SettingsCard>

      <SettingsCard
        title="软件更新"
        description="更新源：GitHub Releases · GhostQAQ-VRC/remote-agent-bridge"
        action={
          <Badge tone={updateInfo?.available ? 'accent' : 'neutral'}>
            {updateInfo?.available ? `v${updateInfo.latest}` : updateInfo ? '已是最新' : '未检查'}
          </Badge>
        }
      >
        <div className="flex items-start justify-between gap-4 py-3.5">
          <div className="min-w-0">
            <div className="text-[12.5px] font-medium text-ink">
              {updateInfo?.available
                ? `发现新版本 v${updateInfo.latest}`
                : updateInfo
                  ? '当前已是最新版本'
                  : '启动时自动检查，也可以手动检查'}
            </div>
            <div className="mt-0.5 text-[11px] leading-relaxed text-ink-3">
              {updateInfo?.available
                ? '下载并安装新版客户端后即可获得 H.265、刷新率与 MCP 更新。'
                : '新版本发布会通过 GitHub Release 推送到这里，不会上传设备信息。'}
            </div>
            {updateInfo?.available && updateInfo.notes && (
              <pre className="mt-2 max-h-[120px] overflow-auto whitespace-pre-wrap rounded-[8px] bg-inset/60 px-3 py-2 font-mono text-[10px] leading-relaxed text-ink-3">
                {updateInfo.notes.slice(0, 1200)}
              </pre>
            )}
          </div>
          <Button
            variant={updateInfo?.available ? 'primary' : 'ghost'}
            size="sm"
            icon={<Download size={12.5} />}
            disabled={!updateInfo?.available}
            onClick={() => {
              if (updateInfo?.url) void bridge.openRelease(updateInfo.url);
            }}
          >
            前往下载
          </Button>
        </div>
      </SettingsCard>

      <SettingsCard title="诊断" description="日志在本地滚动保存，不上传任何内容。">
        <div className="flex flex-wrap items-center gap-2 py-3.5">
          <Button
            variant="secondary"
            size="sm"
            icon={<FolderOpen size={12.5} />}
            onClick={() => void bridge.openLogs()}
          >
            打开日志目录
          </Button>
          <Button
            variant="secondary"
            size="sm"
            icon={<Download size={12.5} />}
            onClick={() => {
              void navigator.clipboard.writeText(
                `MeshDesk ${version}\n设备码 ${identity.code}\n监听端口 ${snapshot.host.port}\n平台 ${navigator.userAgent}`,
              );
              pushToast('ok', '诊断信息已复制');
            }}
          >
            复制诊断信息
          </Button>
          <Button
            variant="ghost"
            size="sm"
            icon={<FileText size={12.5} />}
            onClick={() => pushToast('info', '文档位于仓库 docs/ 目录')}
          >
            查看文档
          </Button>
        </div>
      </SettingsCard>

      <SettingsCard
        title="信任与数据"
        description="MeshDesk 不保存会话内容、密码或密钥副本。"
      >
        <div className="flex items-center justify-between gap-4 py-3.5">
          <div>
            <div className="text-[12.5px] font-medium text-ink">信任的设备</div>
            <div className="mt-0.5 text-[11px] text-ink-3">
              共 {trusted.length} 台。移除后下次连接需要重新确认安全码。
            </div>
          </div>
          <Button
            variant="danger"
            size="sm"
            icon={<Trash2 size={12.5} />}
            disabled={trusted.length === 0}
            onClick={() => setClearOpen(true)}
          >
            清除全部信任
          </Button>
        </div>
        <div className="flex items-center justify-between gap-4 border-t border-line/60 py-3.5">
          <div>
            <div className="text-[12.5px] font-medium text-ink">许可路径</div>
            <div className="mt-0.5 text-[11px] text-ink-3">
              净室实现（A2），未链接 AGPL 组件；RustDesk 源码仅作行为参考。
            </div>
          </div>
          <Badge tone="neutral">待法务确认</Badge>
        </div>
      </SettingsCard>

      <div className="pb-2 text-center text-[9.5px] text-ink-4">
        MD/1 · 2026 · 为你的设备织一张网
      </div>

      <Modal open={clearOpen} onClose={() => setClearOpen(false)} width={400}>
        <ModalHeader
          eyebrow="清除信任"
          title="移除所有信任设备？"
          description="此操作不可撤销。已建立的会话不会中断，但下次连接需要重新比对 6 位安全码。"
          icon={<Trash2 size={18} />}
          tone="bad"
          onClose={() => setClearOpen(false)}
        />
        <ModalFooter>
          <Button variant="ghost" onClick={() => setClearOpen(false)}>
            取消
          </Button>
          <Button
            variant="danger"
            onClick={async () => {
              for (const d of trusted) {
                await bridge.removeTrusted(d.code);
              }
              pushToast('info', '已清除全部信任记录');
              setClearOpen(false);
            }}
          >
            清除信任
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  );
}
