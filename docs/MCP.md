# MCP 接入（AI Agent ↔ 远程桌面）

MeshDesk 内置一个 **Model Context Protocol** 服务端，把桌面能力暴露为工具。AI 客户端
（Claude Desktop、Cursor、Claude Code、Codex 等）可以通过两种传输方式连接：

- **Streamable HTTP**：`http://127.0.0.1:<mcpPort>/mcp`
- **stdio**：用 `md-mcp.exe` 桥接到同一个 HTTP 端点

工具调用有两个目标：

| target | 执行位置 | 前置条件 |
|---|---|---|
| `local`（默认） | 运行 MCP 服务的这台电脑 | 本机权限开关 |
| `remote` | 当前出站远程会话的目标电脑 | 会话已连接且主机允许远端 AI 调用 |

“双向”指同一套工具既能操作本机，也能通过已加密的 MD/1 会话转发到目标电脑，结果沿
原通道返回；两台电脑各自运行 MeshDesk 时，任意一端都可以作为 MCP 服务端。

## 通道结构

```text
Claude / Cursor / Claude Code
        │  Streamable HTTP 或 stdio (md-mcp.exe)
        ▼
MeshDesk MCP Server (127.0.0.1, Bearer Token)
        │
        ├── target=local  ──► md-mcp executor ──► 本机文件/命令/截图/输入
        │
        └── target=remote ──► MD/1 Control frame McpCall
                                  │ XSalsa20-Poly1305
                                  ▼
                           目标机 MeshDesk host
                                  │ 主机权限校验
                                  ▼
                           md-mcp executor ──► 目标机文件/命令/截图/输入
                                  │ McpResult
                                  ▼
                           控制端 MCP 返回给 Agent
```

远端调用由**目标主机**独立校验：控制器不能绕过主机的权限设置；仅查看会话会拒绝写入、
命令与输入。调用记录同时写入两端的审计列表（内存中保留最近 50 条）。

## 启用

1. 打开 **AI 接入** 页面，启用 **MCP 服务端**。
2. 复制访问令牌；令牌等同本机控制权限，只提供给可信客户端。
3. 按需开启能力：
   - 文件与系统读取：系统信息、目录、读取文件、进程
   - 屏幕截图：捕获目标桌面并返回 PNG
   - 文件写入：创建/覆盖/追加
   - 命令执行：`cmd.exe`，默认 30 秒超时、120 秒上限
   - 鼠标与键盘：点击、文本输入、快捷键
   - 剪贴板写入
4. 文件工具限制在“工作区”目录内（默认用户主目录），路径会规范化后校验。
5. 要让 Agent 操作**远端目标**，还需在目标主机的同一页面开启 **接受远端 AI 调用**。

服务默认只绑定 `127.0.0.1`，不会暴露到局域网。

## 客户端配置

### Claude Desktop / Cursor（HTTP）

```json
{
  "mcpServers": {
    "meshdesk": {
      "type": "http",
      "url": "http://127.0.0.1:21119/mcp",
      "headers": {
        "Authorization": "Bearer <你的令牌>"
      }
    }
  }
}
```

### Claude Desktop（stdio，兼容旧客户端）

先确保 `md-mcp.exe` 在 PATH 中，或写绝对路径：

```json
{
  "mcpServers": {
    "meshdesk": {
      "command": "C:\\Path\\To\\md-mcp.exe",
      "args": [
        "--url", "http://127.0.0.1:21119/mcp",
        "--token", "<你的令牌>"
      ]
    }
  }
}
```

桥接器也支持 `MESHDESK_MCP_URL` / `MESHDESK_MCP_TOKEN` 环境变量与
`--token-file <path>`，避免令牌出现在进程参数里。

### Claude Code

```bash
claude mcp add --transport http meshdesk \
  http://127.0.0.1:21119/mcp \
  --header "Authorization: Bearer <你的令牌>"
```

## 工具

| 工具 | 能力 | 主要参数 |
|---|---|---|
| `meshdesk_get_info` | 主机、系统、显示器、权限、会话 | `target` |
| `meshdesk_list_files` | 列目录 | `path`, `target` |
| `meshdesk_read_file` | 读文本/二进制（base64） | `path`, `maxBytes`, `target` |
| `meshdesk_write_file` | 写/追加文件 | `path`, `content`, `append`, `createDirs`, `target` |
| `meshdesk_run_command` | 执行命令 | `command`, `cwd`, `timeoutMs`, `target` |
| `meshdesk_capture_screen` | PNG 截图 | `displayId`, `maxWidth`, `target` |
| `meshdesk_mouse` | 移动/点击/双击/右键/滚动 | `action`, `x`, `y`, `delta`, `target` |
| `meshdesk_type_text` | Unicode 文本输入 | `text`, `target` |
| `meshdesk_hotkey` | 组合键 | `keys`, `target` |
| `meshdesk_clipboard` | 读/写剪贴板 | `action`, `text`, `target` |
| `meshdesk_list_processes` | 进程列表 | `target` |
| `meshdesk_session` | 当前会话与路径 | `target` |

推荐让 Agent 先 `get_info` / `capture_screen`，再读文件，最后才写入或执行命令。截图工具
返回 MCP image content；命令返回 `{exitCode, stdout, stderr, timedOut, cwd}`。

## 直接调用示例

```bash
curl -s http://127.0.0.1:21119/mcp \
  -H 'content-type: application/json' \
  -H 'authorization: Bearer <token>' \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},
        "clientInfo":{"name":"curl","version":"1"}}}'

curl -s http://127.0.0.1:21119/mcp \
  -H 'content-type: application/json' \
  -H 'authorization: Bearer <token>' \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
        "name":"meshdesk_run_command",
        "arguments":{"command":"dir","target":"local"}}}'
```

远端调用只需把 `target` 设为 `remote`，并在控制端已连接到目标主机时发起。

## 安全边界

- Bearer Token 鉴权；`401` 拒绝缺失/错误令牌。
- 只允许本机回环地址；不提供公网监听开关。
- 主机侧独立权限校验；仅查看会话强制拒绝写入/命令/输入。
- 文件路径解析会规范化并校验是否位于工作区；阻断 `..` 与混合分隔符逃逸。
- 命令有超时、输出截断（stdout/stderr 各 128 KB）与长度限制。
- 审计仅保存在内存，退出即清空；不记录文件内容或剪贴板正文。

## 构建桥接器

```bash
cargo build --release -p md-mcp
# Windows: target/release/md-mcp.exe
```

## 当前限制

- 仅 Windows 目标实现了完整的文件/命令/截图/输入工具；其他平台可编译但输入/截图为空实现。
- 没有 OAuth / 多用户令牌；令牌是单个本机秘密。
- 未提供逐次人工确认；安全模型是“能力开关 + 主机许可 + 审计”。
- 审计不持久化，重启后清空。


> **Linux 服务器限制**：`target=remote` 需要目标运行 MeshDesk Windows 桌面端；Linux 服务器目前通过 SSH 终端操作，尚未接入 MCP。
