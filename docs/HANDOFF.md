# MeshDesk 交接摘要

> 日期：2026-12-10  
> 当前版本：**0.3.9**  
> 用途：对话上下文交接；下一轮可直接阅读本文件恢复项目状态。

---

## 1. 仓库与发布状态

| 项目 | 值 |
|---|---|
| 远程仓库 | `https://github.com/GhostQAQ-VRC/remote-agent-bridge` |
| 0.3.9 发布提交（tag 指向） | `0a62ac1003576d6e419fd5527cae7f0b74cbd375` |
| 当前 tag | `v0.3.9` |
| Release | https://github.com/GhostQAQ-VRC/remote-agent-bridge/releases/tag/v0.3.9 |
| Release id | `476100107` |

### 发布资产

- `MeshDesk-0.3.9-windows-x64.exe`
- `MeshDesk-0.3.9-windows-x64-full.zip`（推荐，含 EasyTier / N2N / FRP）
- `md-mcp-0.3.9-windows-x64.exe`
- `md-server-0.3.9-windows-x64.exe`

### Git 注意

- 0.3.9 已将本地提交重放到远程 `f559055` 之上，普通 `git push origin main` 成功；发布提交
  `0a62ac1` 是 tag `v0.3.9` 指向的 commit，后续文档提交继续追加在 `main` 上。
- `git fetch` / `git push` 本次均可用，不再需要 GitHub REST API 创建 blob/tree/commit/ref。
- 不要 force push。
- 发布资产通过 `uploads.github.com` 上传；四个资产的 `sha256` digest 与本地 `release/SHA256SUMS.txt`
  完全一致。

---

## 2. 已完成的核心功能

### 2.1 远程桌面

- Tauri 2 + React 19 + Rust 工作区。
- DXGI Desktop Duplication 采集，Intel FP16 scRGB 转换，GDI 回退。
- MD/1 加密协议：Ed25519、X25519、BLAKE2b、XSalsa20-Poly1305、SAS。
- 多显示器、剪贴板、鼠标绝对/相对模式、回环 Pointer Lock。
- 多主题（6 强调色 × 4 风格）、浅色/深色/跟随系统。
- 刷新率：默认 60 FPS，支持固定/跟随；跟随取双方较低刷新率。
- H.265 解码 WebCodecs + `hvcC`。

### 2.2 H.264 GPU 编码（0.3.5）

文件：

```text
crates/md-codec/src/h264_hw.rs
```

- Media Foundation 异步硬件 H.264 MFT。
- D3D11 NV12 纹理输入 + 异步 `METransformNeedInput` / `METransformHaveOutput`。
- 优先 Intel Quick Sync / NVIDIA / AMD 厂商 MFT。
- 失败或长时间无输出时自动回退 OpenH264。
- BT.709 limited-range，Intel 暗画面对比度修复同样生效。
- 设置页显示 GPU/CPU；会话统计显示 `H.264 · GPU`。

验证：

- Intel Arc B580：1080p 采集+编码约 95 fps。
- 解码 YUV 色条与 BT.709 源一致。
- 首帧 IDR，带 SPS/PPS。

已知限制：

- H.265 仍使用同步 Media Foundation HEVC MFT，尚未改为 QSV 异步硬件路径。
- H.264 中途强制关键帧目前是 no-op；显示/编码器重建时产生新 IDR。
- QSV 中途强制关键帧会进入持续 intra-refresh，因此没有启用。

### 2.3 EasyTier（0.3.6 / 0.3.7）

文件：

```text
apps/desktop/src-tauri/src/easytier_config.rs
apps/desktop/src-tauri/src/sidecar.rs
apps/desktop/src/pages/settings/Network.tsx
```

- 连接模式两选一：
  - **转发模式（默认）**：`--no-tun`，免管理员。
  - **TUN 虚拟网卡（可选）**：需要管理员创建 WinTun。
- 旧配置自动迁移一次到转发模式。
- “管理员启动”只在 TUN 模式/TUN 启动失败时显示。
- **0.3.7 修复了 EasyTier 2.6 配置 schema**：
  - `[network_identity]`
  - `[[peer]] uri = ...`
  - `[flags]`
- 旧平铺字段会被 EasyTier 2.6 忽略，导致默认网络、无 peer。
- `udp://` 中继自动补同端口 `tcp://` 回退。
- 日志会脱敏 secret/token/password/key。

当前环境自检：

- 中继 TCP 11010 可达，约 37–47 ms。
- 中继 UDP 11010 超时，依赖 TCP 回退。
- 当前 `meshdesk-home` 网络中没有第二台 MeshDesk 节点在线。
- 曾出现 `fg-meshdesk-home` 网络标签；若目标设备使用它，需要统一网络名/密钥。
- 转发模式无 TUN 时不能主动发起 overlay 访问；需要端口转发/SOCKS5 或切 TUN。

### 2.4 SSH

文件：

```text
apps/desktop/src-tauri/src/ssh.rs
apps/desktop/src/pages/Ssh.tsx
```

- `russh` 密码认证 + PTY + xterm.js。
- 输出在上、输入框在下，常用命令在输入框上方。
- 新增常用服务器：
  - 保存主机/端口/用户名/显示名。
  - 不保存密码。
  - 一键选回、删除。
- 页面顶部显示 `SSH N 台在线`；侧栏显示数量徽标。
- 首次连接 TOFU 固定主机密钥到 `ssh_known_hosts.json`。
- 指纹变化拒绝连接。
- 已知限制：
  - 仅密码认证，无私钥/SSH Agent。
  - PTY 固定 100×30，无动态 resize。

### 2.5 MCP / AI 工具链

- Streamable HTTP `/mcp` + Bearer token。
- `md-mcp.exe` stdio 桥接。
- 12 个工具：文件读写、shell、截图、鼠标键盘、剪贴板、进程等。
- `target=local` / `target=remote`。
- 远端调用通过 MD/1 `McpCall` / `McpResult` 加密中继。
- 审计、权限、workspace confinement。

**重要限制：**

- `target=remote` 需要目标运行 **MeshDesk Windows 桌面端**。
- **MCP 目前不能直接控制 Linux 服务器。**
- Linux 服务器只能通过 SSH 终端操作；尚未实现 SSH-MCP 执行通道。

### 2.6 托盘 / 开机启动（0.3.8）

- 关闭窗口 / Alt+F4 默认隐藏到系统托盘，后台连接继续。
- 托盘菜单：显示 MeshDesk / 退出 MeshDesk。
- 设置 → 外观 → 本机：
  - 关闭窗口时最小化到托盘（默认开启）
  - 开机启动（默认关闭）
- 开机启动写入：

```text
HKCU\Software\Microsoft\Windows\CurrentVersion\Run\MeshDesk
```

参数：`--minimized`，启动后直接隐藏到托盘。

已验证：

- `WM_CLOSE` 后窗口 `visible=False`，进程仍存活。
- `--minimized` 启动窗口隐藏。
- 注册表开启/关闭均验证。

### 2.7 内置 N2N / FRP（0.3.8）

目录：

```text
sidecars/frp/frpc.exe        FRP 0.72.0，Apache-2.0
sidecars/n2n/edge.exe        N2N 2.3，GPL-3.0
sidecars/n2n/supernode.exe
```

- 启用 N2N / FRP 后自动写配置、启动/停止子进程。
- 网络接入页显示运行状态。
- FRP 已验证能启动；测试服务器不存在时会记录连接失败。
- N2N edge 仍依赖 TAP/虚拟网卡，通常需要管理员权限。
- 单 exe 不包含 sidecar 目录；推荐 full zip。

### 2.8 安全修复（0.3.8）

- SSH 主机密钥 TOFU 固定，不再接受任意 key。
- sidecar stdout/stderr 日志脱敏：
  - `network_secret`
  - token
  - password
  - key
- 旧日志下次启动时清理；实测明文 secret 已清零，替换为 `<redacted>`。
- Tauri CSP 移除 `unsafe-eval`。
- 管理员启动 PowerShell 路径参数做单引号转义。

---

## 3. 验证状态

| 检查 | 结果 |
|---|---|
| `cargo test --workspace` | **34 passed** |
| `cargo clippy --workspace --all-targets -- -D warnings` | 通过 |
| `npm run build` | 通过 |
| `npm run tauri build -- --no-bundle` | 通过 |
| 托盘关闭 | 窗口隐藏、进程存活 |
| `--minimized` | 窗口隐藏 |
| 开机启动注册表 | 开启/关闭均验证 |
| FRP 子进程 | 已验证启动 |
| 日志脱敏 | 已验证 |
| H.264 QSV | B580 1080p ~95 fps，YUV 色条正确 |
| EasyTier 2.6 | 正确 schema；中继 TCP 可连；UDP 超时 |

---

## 4. 关键文件

```text
apps/desktop/src-tauri/src/lib.rs             托盘 / 窗口 / autostart / 启动参数
apps/desktop/src-tauri/src/runtime.rs         sidecar / SSH / 快照
apps/desktop/src-tauri/src/sidecar.rs         EasyTier / ChildSidecar / FRP / N2N / 日志脱敏
apps/desktop/src-tauri/src/easytier_config.rs EasyTier 2.6 TOML
apps/desktop/src-tauri/src/ssh.rs             SSH / TOFU 主机密钥 / 会话计数
apps/desktop/src-tauri/src/commands.rs        Tauri commands / settings
apps/desktop/src-tauri/src/mcp_server.rs      MCP HTTP
apps/desktop/src/pages/Ssh.tsx                常用服务器 / 在线数量
apps/desktop/src/pages/settings/Network.tsx   EasyTier 模式 / N2N / FRP
apps/desktop/src/pages/settings/Appearance.tsx 托盘 / 开机启动
crates/md-codec/src/h264_hw.rs                H.264 硬件编码
crates/md-core/src/settings.rs                设置与迁移
```

---

## 5. 构建与发布

### 构建

```powershell
cd apps/desktop
npm run tauri build -- --no-bundle
```

```powershell
cargo build --release -p md-mcp -p md-server
```

产物：

```text
target/release/meshdesk.exe
target/release/md-mcp.exe
target/release/md-server.exe
```

### Full zip 内容

```text
MeshDesk-0.3.9-windows-x64.exe
md-mcp-0.3.9-windows-x64.exe
md-server-0.3.9-windows-x64.exe
easytier/
frp/
n2n/
README.md
```

### GitHub 发布流程（0.3.9 实际使用）

1. 更新 `Cargo.toml` / `package.json` / `tauri.conf.json` 版本，构建三个二进制和 full zip。
2. `git fetch origin main`，确认远程 main；将本地提交重放到远程 main 之上（`git reset --soft origin/main` 后重新提交）。
3. `git push origin main`（本次普通 push 成功，不再需要 REST API 创建 blob/tree）。
4. `git tag -a v0.3.9 -m "..." && git push origin v0.3.9`。
5. 通过 `git credential fill` 获取 token（不要打印），POST `/repos/.../releases` 创建 release。
6. 用 `uploads.github.com` 上传四个资产；用 release API 核对返回的 `sha256` digest 与本地
   `release/SHA256SUMS.txt` 一致。
7. 发布后在 `release/` 保留同版本 exe、`SHA256SUMS.txt` 和 `README.md`；full zip 是 release
   asset，git 忽略。

---

## 6. 已知问题 / 下一步建议

1. **MCP 控制 Linux**
   - 当前不支持。
   - 如需实现，建议新增 SSH-MCP 通道；需要先确定密码/密钥的安全保存方式。

2. **H.265 GPU**
   - 当前仍为同步 MFT，未走 QSV 异步硬件编码。
   - 可复用 `h264_hw.rs` 的 D3D11 + 异步事件模型。

3. **N2N 管理员权限**
   - `edge.exe` 需要 TAP/虚拟网卡，权限不足会启动失败。
   - 可增加 N2N 管理员启动按钮或 TAP 驱动检测。

4. **EasyTier 转发模式**
   - 无 TUN 节点不能主动发起访问。
   - 目标设备未在线时无法建立远程会话。
   - 端口转发/SOCKS5 配置仍需完善引导。

5. **SSH**
   - 无私钥/SSH Agent。
   - 无动态 PTY resize。

6. **托盘 / 开机启动**
   - 注册表路径指向当前 exe；移动安装目录后需要重新开关一次开机启动。
   - 关闭到托盘默认开启，可在外观设置关闭。

7. **Git**
   - 本地/远程历史 hash 不同，tree 一致。
   - 后续继续使用 API 发布，避免直接 push 冲突。

---

## 7. 用户环境注意事项

- EasyTier 当前启用，转发模式，配置了公网中继。
- 中继 TCP 可用，UDP 不可用；依赖 TCP 回退。
- 当前没有第二台目标设备在线，因此还不能建立远程会话。
- 不要把 `state.json` 中的 `networkSecret`、token、密码打印到对话或日志。
- 不要上传包含真实桌面的截图；测试截图仅限应用窗口。

## 8. 第三轮审查修复（2026-12-10，未发布）

`CODE_REVIEW_3.md` 的 4 项新增 P0、20 项新增 P1 及遗留 P0 已处理，详见 `CHANGELOG.md`
的 Unreleased 段和 `docs/VERIFICATION.md` §11。关键变化：

- 日志脱敏重写：单/双引号、`=`/`:`、大小写、URL userinfo、全部出现；非 UTF-8 不再断流；
  EasyTier 改用 `--file-log-level off`，其自有未脱敏日志文件不再产生。
- N2N：community/supernode/key 必填，`N2N_KEY` 环境变量传密钥，显式 `-A4`，管理员权限错误
  有明确提示。
- SSH：known_hosts 损坏即隔离并拒绝连接、原子写、进程级共享表、host 归一化（末尾点、
  `127.1`、IPv6、IDN）、指纹变化有专门提示。
- SSH 会话提到页面外的 store，切页不再断连；侧栏在线数现在可以 > 1。
- 托盘失败禁用“关闭到托盘”；`--minimized` 只隐藏首次加载；autostart 只在启用时写注册表。
- MCP 先鉴权再读 body，CORS 只回显回环/WebView 来源；主机审计不再记录文件内容且
  `ok` 反映真实结果。
- 主机发送队列改为有界（8）+ 5 秒控制超时；慢链路丢视频帧而不是无限堆积。
- FRP TOML 由后端生成；`console,file` 时 frpc 自有日志与 MeshDesk 管道日志分文件。
- 硬件 H.264 不再返回陈旧帧；流变化选择 H.264 并刷新尺寸；HEVC 重配置使用实际码率并在
  错误路径释放 sample；DXGI `ACCESS_LOST` 优先上报。

验证：`cargo test --workspace` 45 passed；clippy 0 warning；前端构建和
`tauri build --no-bundle` 通过；真实 EasyTier 日志中测试密钥 0 次、`<redacted>` 9 次；
autostart 哑值在 `startWithWindows=false` 启动后仍存在；无头 UI 验证 SSH 切页会话保持。

Git 仍未提交；发布时继续按 §5 的 GitHub REST API 流程，并注意 N2N GPL 源码归档需随
release 附件提供（见 `sidecars/n2n/README.md`）。
