# 虚拟网络诊断（EasyTier / N2N / FRP / 信令）

MeshDesk 保存虚拟网络配置并生成对应的 TOML，但**当前版本不会自动启动 sidecar 进程**
（`easytier-core`、`edge`、`frpc`）。因此“已启用”只代表配置存在，不代表已经连上中继。

设置 → 网络接入 → 展开 EasyTier/N2N/FRP/信令 → **诊断连接**会执行：

| 检查 | 说明 |
|---|---|
| 配置 | 是否启用、网络名/CIDR、密钥是否为空 |
| 中继 TCP | 解析 peers/frps/信令地址并尝试 TCP 连接，附延迟 |
| 中继 UDP | N2N/EasyTier UDP 地址只发送探测包；无响应不代表服务端不可用 |
| sidecar 进程 | tasklist 中查找 `easytier-core.exe` / `easytier-gui.exe` / `edge.exe` / `frpc.exe` |
| 虚拟网卡 | `ipconfig` 中是否出现按设备码派生的虚拟 IP |
| 本机监听 | FRP 的 `localPort` 是否可以连接 |

启用任意虚拟网络后会自动执行一次诊断。状态会显示 **待诊断 / 检查通过 / 有失败项**，并在
下方逐项展示失败原因和耗时。

常见结论：

- `中继 TCP` 失败 + `sidecar 进程` 失败：中继地址不可达且 EasyTier 未运行，异地设备必然连不上。
- `中继 TCP` 成功但 `虚拟网卡` 失败：中继可达，但 EasyTier 没有用本页配置建立网卡。
- `easytier-gui.exe` 正在运行但虚拟 IP 不符：GUI 使用的是另一套网络/IP，需要让两端使用同一
  network name、secret 和派生 IP。

要达到真正的自动连接，需要把对应 sidecar 二进制作为可选组件安装，并由客户端托管其生命
周期；这需要额外处理各项目许可证与跨平台打包，尚未包含在 0.3.1 中。
