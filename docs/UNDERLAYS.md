# 虚拟网络诊断（EasyTier / N2N / FRP / 信令）

MeshDesk 内置 **EasyTier v2.6.4、N2N 2.3 与 FRP 0.72.0** 的 Windows sidecar：启用任一
虚拟网络后，客户端生成对应配置并自动启动子进程，关闭开关或退出应用时停止。EasyTier 的
自有文件日志已关闭（`--file-log-level off`），控制台输出经脱敏后写入
`<data>/logs/easytier.log`；N2N 密钥通过 `N2N_KEY` 环境变量传递，不进入命令行。

设置 → 网络接入 → 展开 EasyTier/N2N/FRP/信令 → **诊断连接**会执行：

| 检查 | 说明 |
|---|---|
| 配置 | 是否启用、网络名/CIDR、密钥是否为空 |
| 中继 TCP | 解析 peers/frps/信令地址并尝试 TCP 连接，附延迟 |
| 中继 UDP | N2N/EasyTier UDP 地址只发送探测包；无响应不代表服务端不可用 |
| sidecar 进程 | 查找内置 `easytier-core.exe`、或外部 `easytier-gui.exe` / `edge.exe` / `frpc.exe` |
| 虚拟网卡 | `ipconfig` 中是否出现按设备码派生的虚拟 IP |
| 本机监听 | FRP 的 `localPort` 是否可以连接 |

启用任意虚拟网络后会自动执行一次诊断。状态会显示 **待诊断 / 检查通过 / 有失败项**，并在
下方逐项展示失败原因和耗时。

常见结论：

- `中继 TCP` 失败 + `sidecar 进程` 失败：中继地址不可达且 EasyTier 未运行，异地设备必然连不上。
- `中继 TCP` 成功但 `虚拟网卡` 失败：中继可达，但 EasyTier 没有用本页配置建立网卡。
- `easytier-gui.exe` 正在运行但虚拟 IP 不符：GUI 使用的是另一套网络/IP，需要让两端使用同一
  network name、secret 和派生 IP。

默认使用转发模式（`--no-tun`，免管理员），`easytier-core` 会继续运行并参与组网；TUN 是需要管理员权限的可选项。转发模式下其他节点仍可通过虚拟 IP 访问本机，但本机不能主动访问其他节点；需要主动连接时使用 TUN、端口转发或 SOCKS5。Windows 首次创建 WinTun 适配器需要管理员权限，在 TUN 模式下可点击“管理员启动”走 UAC。
N2N / FRP 的二进制已随 full zip 分发；N2N 的 GPL-3.0 源码归档需随发布附件提供（见
`sidecars/n2n/README.md`）。
