# MeshDesk

> 一份精简、可控、**P2P 优先**的远程桌面。输入设备码或地址就能连上；没有服务器也能用。
> 前端参考 Claude 的设计语言：暖纸色、赤陶色强调、衬线标题、克制的动效。

![status](https://img.shields.io/badge/status-M1%20preview-c2603c)
![license](https://img.shields.io/badge/license-clean--room%20(A2%20pending)-57544c)

## 界面

设计语言参考 Claude：暖纸色背景、赤陶色强调、Newsreader 衬线标题、细边框与克制动效，
完整支持浅色 / 深色 / 跟随系统。

| | |
|---|---|
| ![概览](docs/screenshots/home-light.png) | ![首次启动](docs/screenshots/onboarding.png) |
| ![会话](docs/screenshots/session-preview.png) | ![网络接入](docs/screenshots/settings-network.png) |

更多截图：[SSH 终端](docs/screenshots/ssh.png) ·
[串流编码与刷新率](docs/screenshots/settings-streaming.png) ·
[AI / MCP 接入](docs/screenshots/ai-light.png) ·
[MCP 运行中](docs/screenshots/ai-running.png) ·
[调用审计](docs/screenshots/ai-audit.png) ·
[现代极简 · 深海](docs/screenshots/ai-modern-ocean.png) ·
[主题与风格](docs/screenshots/appearance-themes.png) ·
[纸感编辑 · 梅紫](docs/screenshots/home-editorial-plum.png) ·
[FRP 参数页](docs/screenshots/settings-frp.png) ·
[EasyTier 高级设置](docs/screenshots/settings-easytier-top.png) ·
[EasyTier 功能开关](docs/screenshots/settings-easytier-toggles.png) ·
[设备页](docs/screenshots/devices.png) · [记录页](docs/screenshots/history.png)。
完整说明见 [`docs/VERIFICATION.md`](docs/VERIFICATION.md)。

## 已实现

- Windows 桌面客户端（Tauri 2 + React 19，无边框自绘界面）
- **多主题与风格**：浅色/深色/跟随系统，6 套强调色（陶土、鼠尾草、深海、梅紫、琥珀、
  石墨），4 种界面风格（Claude 经典、现代极简、纸感编辑、柔雾），统一变量驱动、即时切换
- 真实屏幕采集：DXGI Desktop Duplication（含光标合成）、多显示器列表与切换；
  自动处理 Intel Arc 的 FP16 scRGB 桌面格式，并在异常时回退 GDI 采集，避免远端的暗画面对比度
- **H.264 / H.265 编码**：H.264 优先使用 Media Foundation 硬件编码器（Intel Quick Sync、
  NVIDIA/AMD 厂商 MFT，D3D11 NV12 输入），不可用时回退 OpenH264 CPU 编码；H.265 使用
  Windows Media Foundation HEVC MFT，WebCodecs 解码并自动处理 `hvcC` 参数集；不可用时
  回退 H.264。设置页与实时统计会标出当前是 GPU 还是 CPU 编码
- **刷新率**：默认 60 FPS，可选 30–360 FPS；跟随模式取“对方刷新率”和“本机刷新率”的较低值
  （对方 144 → 144，本机只有 144 而对方 300 → 144）
- **SSH 终端**：密码认证、交互式 PTY、ANSI 输出、命令历史；输出在上、输入框在下，
  上方是可自定义并持久化的常用命令；支持保存常用服务器、删除/一键选回，页面和侧栏显示
  在线 SSH 会话数；首次连接固定服务器主机密钥，指纹变化时拒绝连接
- **鼠标模式**：绝对/相对一键切换；本机回环自动使用相对模式，点击画面锁定指针、Esc 释放
- H.264 / H.265 → TCP → WebView2 WebCodecs 解码渲染
- 鼠标 / 键盘注入（SendInput，绝对坐标、扩展扫描码）
- 端到端加密握手：X25519 + Ed25519 签名 + XSalsa20-Poly1305 帧加密，SAS 6 位安全码
- Argon2id 密码、主机端逐次授权、5 次失败锁定 10 分钟、每 IP 握手并发限制
- 手动地址 / 局域网 UDP 发现 / 最近地址缓存 / 设备码直连
- 文本剪贴板双向同步、连接质量与路径展示、会话历史、可信设备
- **隐私默认**：局域网 / EasyTier / N2N / 中继只显示“当前模式”，不展示对端 IP；
  需要排障时可在会话统计里手动“显示地址”
- **控制 / 仅查看**：会话内可暂停输入；主机若只授权查看，可一键重新请求控制（需重新验证密码）
- **完整 FRP 参数**：Token、用户、TCP/KCP/QUIC/WebSocket/WSS、TLS、代理、健康检查、日志，
  并可一键复制生成的 frpc.toml
- **完整 EasyTier 参数**：主机名、网络名/密钥、子网代理 CIDR、26 项功能开关、VPN Portal、
  TCP/UDP/WG 监听（可增删）、TUN 名称、MTU、实例收包上限、网络白名单、自定义路由、
  SOCKS5、出口节点、监听映射、端口转发、访问控制，并可复制 easytier.toml
- **内置 EasyTier sidecar**：随客户端打包 `easytier-core`，按 EasyTier 2.6 的
  `[network_identity]` / `[[peer]]` / `[flags]` 结构写入 TOML 并自动启动/停止；`udp://` 中继
  会自动补一个同端口 `tcp://` 回退；诊断检查 DNS/TCP、进程、虚拟网卡与本地监听
- **N2N / FRP 内置**：N2N edge/supernode 与 FRP frpc/frps 随客户端打包；启用后自动写配置、
  启动/停止进程，并在网络接入页显示运行状态
- **N2N / FRP / 信令诊断**：sidecar 未启动时不再显示模糊的“等待”，而是给出具体失败项
- **MCP / AI 工具链**：内置 Streamable HTTP MCP 服务端（`/mcp`、Bearer Token）与
  `md-mcp.exe` stdio 桥接；12 个工具覆盖文件读写、命令、截图、鼠标键盘、剪贴板、进程；
  所有工具支持 `target=local|remote`，可沿加密会话操作远端目标
- **独立服务端程序**：`md-server` 可单独构建与部署（TOML 配置、设备目录、WebSocket 信令、
  health/version 端点），有单独的 release 二进制
- **软件更新**：启动时检查 GitHub Releases，发现新版本后在侧栏与“设置 → 关于”提示并跳转下载
- 无界面 CLI：`md-cli host|connect|selfcheck|probe-capture`，用于 CI 和排障

## 快速开始

### 依赖

- Windows 10/11（WebView2 运行时、Windows 10/11 SDK、MSVC 2022）
- Rust stable ≥ 1.82（`rustup default stable-x86_64-pc-windows-msvc`）
- Node.js ≥ 20

### 开发

```bash
# 前端 + 桌面壳（首次编译较慢）
cd apps/desktop
npm install
npm run tauri dev
```

> 局域网互联时，请允许 MeshDesk 通过 Windows 防火墙（TCP 21118 / UDP 21118）。
> 发布版二进制位于 `target/release/meshdesk.exe`（`npm run tauri build -- --no-bundle`）。

### 仅预览 UI（浏览器，Mock 数据，不需要 Rust）

```bash
cd apps/desktop
npm run dev
# http://127.0.0.1:5173
```

可用的预览参数：

| URL | 内容 |
|---|---|
| `/?theme=dark` | 深色主题 |
| `/?page=devices` / `?page=history` / `?page=settings&section=network` | 页面直达 |
| `/?preview=onboarding` | 首次启动向导 |
| `/?preview=connecting` | 选路探测动画 |
| `/?preview=password` | 密码 + 安全码弹窗 |
| `/?preview=hostauth` | 主机授权弹窗 |
| `/?preview=session` | 远程会话界面（演示桌面） |

### 在本机体验两台设备（双实例）

用两个隔离的数据目录和 WebView2 配置启动两个窗口（PowerShell）：

```powershell
# 窗口 A（主控/被控都可以）
$env:MESHDESK_DATA_DIR="$PWD	ests\demo-a"
$env:WEBVIEW2_USER_DATA_FOLDER="$PWD	ests\wv-a"
.	arget
elease\meshdesk.exe

# 窗口 B（另开一个 PowerShell；端口保持默认，不要开启监听）
$env:MESHDESK_DATA_DIR="$PWD	ests\demo-b"
$env:WEBVIEW2_USER_DATA_FOLDER="$PWD	ests\wv-b"
.	arget
elease\meshdesk.exe
```

在 A 的首次启动向导中设置密码并开始监听；在 B 中跳过密码（不监听），
然后在首页输入 `127.0.0.1:21118` 连接 A，输入密码并在 A 上批准即可看到真实桌面。
（两个实例共享同一块物理屏幕，远程画面里会看到递归窗口，这是正常的。）

### AI / MCP 接入

在 **AI 接入** 页启用 MCP 服务后，将配置粘贴到 Claude Desktop、Cursor 或 Claude Code：

```json
{
  "mcpServers": {
    "meshdesk": {
      "type": "http",
      "url": "http://127.0.0.1:21119/mcp",
      "headers": { "Authorization": "Bearer <页面里的令牌>" }
    }
  }
}
```

旧客户端可构建 `md-mcp.exe` 作为 stdio 桥接：

```bash
cargo build --release -p md-mcp
```

工具默认操作本机；建立远程会话并在目标主机允许“接受远端 AI 调用”后，Agent 可传
`"target": "remote"` 操作目标电脑。**目前 `target=remote` 需要目标运行 MeshDesk 桌面端
（Windows）；Linux 服务器请使用 SSH 终端，MCP 尚未提供 SSH 执行通道。**
完整工具表、权限模型与安全边界见 [`docs/MCP.md`](docs/MCP.md)。

### SSH 终端

侧栏 **SSH** 页面直接连接服务器：主机、端口、用户名、密码，连接后进入 PTY 终端。
命令在下方输入框执行；常用命令显示在输入框上方，单击填入、双击执行，右侧 `+` 可增删并
保存到本机。连接信息可保存为常用服务器（不保存密码），并显示当前 SSH 在线会话数。
首次连接会记录服务器主机密钥指纹，后续不一致将拒绝连接。实现与安全边界见
[`docs/SSH.md`](docs/SSH.md)。

### 更新源

更新检查读取 `https://github.com/GhostQAQ-VRC/remote-agent-bridge/releases/latest`，只读取
Release 元数据，不上传设备信息。发布新 tag（如 `v0.2.1`）并附带 Windows 包后，客户端会自动
收到新版本提示。

### 服务端（独立程序）

服务端是**单独的程序**，不随客户端启动，也不是客户端运行的前提：

```bash
cargo build --release -p md-server
# Windows: target/release/md-server.exe
target/release/md-server --config server/server.toml.example
# 或直接指定监听地址：
target/release/md-server 0.0.0.0:21116
```

- `/healthz`、`/v1/version`、`/v1/devices`
- `/v1/signal`：WebSocket 设备注册 / 查询（`register`、`lookup`、`ping`）
- 配置：`server/server.toml.example`（bind / max_devices / log_level）
- 详细部署、API 与安全注意事项见 [server/README.md](server/README.md)
- 信令客户端注册仍是 P1；当前客户端优先走直连 / 局域网 / 虚拟局域网，无需服务端

### 构建安装包

```bash
cd apps/desktop
npm run build
npm run tauri build
# 产物在 src-tauri/target/release/bundle/nsis/
```

### 测试协议 / 采集之外的整条链路

```bash
cargo test --workspace
cargo run -p md-cli -- selfcheck
# 两个终端：
cargo run -p md-cli -- host --port 21118 --password test12345
cargo run -p md-cli -- connect 127.0.0.1:21118 --password test12345 --seconds 5
```

## 架构

```
┌──────────────────── 客户端（Windows） ────────────────────┐
│ React UI  ── Tauri commands/events ──  Rust runtime        │
│                                     ├─ Controller session  │
│                                     ├─ Host listener       │
│                                     ├─ DXGI capture thread │
│                                     ├─ QSV/MF H.264 encoder │
│                                     ├─ OpenH264 fallback    │
│                                     ├─ SendInput injection │
│                                     └─ local WS media bridge│
└────────────────────────────────────────────────────────────┘
```

crate 依赖：`apps/desktop` → `md-transport` / `md-capture` / `md-codec` / `md-input` /
`md-underlay` → `md-core`。协议与安全细节见 [`docs/PLAN.md`](docs/PLAN.md)。

## 安全模型（v1）

- 身份：Ed25519 密钥对；私钥写入 Windows 凭据管理器，文件回退（Unix 0600）。
- 握手：临时 X25519 + 主机签名绑定 + 双方公钥派生 SAS；首次连接需人工比对 6 位码。
- 传输：所有帧 NaCl secretbox 认证加密；每方向单调计数器，重放直接断链。
- 密码：Argon2id 哈希；加密通道内传输；5 次失败锁 10 分钟；主机 UI 逐次确认。
- 媒体：本机回环 WebSocket 需要每次启动随机 token，仅绑定 127.0.0.1。
- 日志：不记录密码、密钥、画面内容。

> 许可路径：净室实现（A2），未复制 RustDesk（AGPL）代码；详见
> [`docs/adr/0001-license-and-stack.md`](docs/adr/0001-license-and-stack.md)。发布前仍需法务确认。

## 当前限制

- 仅 Windows 采集/注入；macOS/Linux 尚未实现（crate 已隔离平台代码）。
- EasyTier、N2N、FRP 的 core 已随客户端打包；启用后自动启动。N2N edge 仍依赖系统虚拟网卡/TAP
  驱动和管理员权限；启用前必须填写 community、supernode 与加密密钥（留空会被拒绝，避免静默
  连接公共 supernode 或明文传输）。
  EasyTier 默认使用转发模式（`--no-tun`，免管理员），节点仍可被其他节点通过虚拟 IP 访问，
  但本机不能主动访问其他节点（可用端口转发/SOCKS5）。需要双向访问时可在设置中切换 TUN（可选，需管理员）。
  详见 [`docs/UNDERLAYS.md`](docs/UNDERLAYS.md)。
- MCP 服务默认只监听回环地址；远端调用需要目标主机显式开启，且没有逐次人工确认。
  详见 [`docs/MCP.md`](docs/MCP.md)。
- H.265 编码依赖 Windows 的同步 HEVC MFT；没有编码器的机器会回退 H.264。Android/Linux
  客户端尚未随本仓库交付。
- 信令服务器只有注册/查询；打洞与中继未实现（P1）。
- 单路上行/下行会话；无音频、文件传输、2FA、移动端。关闭窗口默认最小化到托盘；开机启动默认关闭。
- MCP 的 `target=remote` 只控制运行 MeshDesk 的 Windows 桌面端；Linux 服务器目前通过 SSH 终端操作，尚未接入 MCP。
- 剪贴板仅文本；Ctrl+Alt+Del 由系统保留，无法注入。

## 目录

```
crates/md-core        协议 / 加密 / 身份 / 配置
crates/md-transport   TCP 加密通道与握手
crates/md-capture     Windows DXGI 采集
crates/md-codec       BGRA→I420/NV12 + MF 硬件 H.264 + OpenH264 回退
crates/md-input       SendInput 注入
crates/md-underlay    局域网发现与地址工具
crates/md-mcp         MCP 工具执行器 + stdio 桥接二进制
crates/md-cli         无界面 host/controller/selfcheck
apps/desktop          Tauri + React 桌面应用
server/md-server      可选信令服务
proto/control.proto   MD/1 控制消息
docs/                 PLAN、ADR、MCP、验证报告
```
