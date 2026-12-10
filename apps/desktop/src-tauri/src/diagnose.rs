//! Reachability and local-sidecar diagnostics for underlay networks.

use crate::dto::{DiagStepDto, UnderlayDiagDto};
use crate::runtime::Runtime;
use std::process::Command;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;

#[tauri::command(rename_all = "camelCase")]
pub async fn diagnose_underlay(
    runtime: tauri::State<'_, Runtime>,
    kind: String,
) -> Result<UnderlayDiagDto, String> {
    let settings = runtime.settings();
    match kind.as_str() {
        "easytier" => Ok(diagnose_easytier(&settings.underlays.easytier).await),
        "n2n" => Ok(diagnose_n2n(&settings.underlays.n2n).await),
        "frp" => Ok(diagnose_frp(&settings.underlays.frp).await),
        "server" => Ok(diagnose_server(&settings.underlays.server).await),
        other => Err(format!("unsupported underlay: {other}")),
    }
}

fn step(label: &str, status: &str, detail: impl Into<String>, ms: Option<u64>) -> DiagStepDto {
    DiagStepDto {
        label: label.into(),
        status: status.into(),
        detail: detail.into(),
        ms,
    }
}

fn parse_host_port(raw: &str, default_port: u16) -> Option<(String, u16)> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let authority = raw
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(raw)
        .split('/')
        .next()
        .unwrap_or(raw);
    if authority.starts_with('[') {
        let end = authority.find(']')?;
        let host = authority[1..end].to_string();
        let port = authority
            .get(end + 1..)
            .and_then(|rest| rest.strip_prefix(':'))
            .and_then(|port| port.parse().ok())
            .unwrap_or(default_port);
        return Some((host, port));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => Some((host.to_string(), port.parse().ok()?)),
        None => Some((authority.to_string(), default_port)),
    }
}

fn scheme_port(raw: &str) -> u16 {
    match raw
        .split_once("://")
        .map(|(scheme, _)| scheme)
        .unwrap_or("tcp")
    {
        "wss" | "https" => 443,
        "ws" | "http" => 80,
        _ => 11010,
    }
}

async fn tcp_probe(host: String, port: u16) -> DiagStepDto {
    let started = Instant::now();
    let result = tokio::time::timeout(
        Duration::from_secs(5),
        TcpStream::connect((host.as_str(), port)),
    )
    .await;
    let ms = started.elapsed().as_millis() as u64;
    match result {
        Ok(Ok(_)) => step(
            "中继 TCP",
            "ok",
            format!("{host}:{port} 可建立 TCP 连接"),
            Some(ms),
        ),
        Ok(Err(err)) => step(
            "中继 TCP",
            "fail",
            format!("{host}:{port} 连接失败：{err}"),
            Some(ms),
        ),
        Err(_) => step(
            "中继 TCP",
            "fail",
            format!("{host}:{port} 连接超时"),
            Some(ms),
        ),
    }
}

fn virtual_ip_present(ip: &str) -> DiagStepDto {
    if ip.trim().is_empty() {
        return step("虚拟网卡", "warn", "尚未分配虚拟 IP", None);
    }
    let text = hidden_command("ipconfig", &[])
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).to_string())
        .unwrap_or_default();
    if text.contains(ip.trim()) {
        step("虚拟网卡", "ok", format!("本机已存在地址 {ip}"), None)
    } else {
        step(
            "虚拟网卡",
            "fail",
            format!("本机未找到 {ip}；sidecar 未启动或配置不一致"),
            None,
        )
    }
}

fn process_present(names: &[&str], hint: &str) -> DiagStepDto {
    let text = hidden_command("tasklist", &["/FO", "CSV", "/NH"])
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).to_lowercase())
        .unwrap_or_default();
    for name in names {
        if text.contains(&name.to_lowercase()) {
            return step(
                "sidecar 进程",
                "ok",
                format!("检测到 {name} 正在运行"),
                None,
            );
        }
    }
    step(
        "sidecar 进程",
        "fail",
        format!("未检测到 {}；{}", names.join(" / "), hint),
        None,
    )
}

#[cfg(windows)]
fn hidden_command(program: &str, args: &[&str]) -> Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.creation_flags(0x0800_0000);
    cmd
}

#[cfg(not(windows))]
fn hidden_command(program: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd
}

async fn diagnose_easytier(cfg: &md_core::settings::EasyTierSettings) -> UnderlayDiagDto {
    let mut steps = Vec::new();
    steps.push(if cfg.enabled {
        step(
            "配置",
            "ok",
            format!("网络 {} · {}", cfg.network_name, cfg.virtual_ip),
            None,
        )
    } else {
        step("配置", "warn", "EasyTier 当前未启用", None)
    });
    steps.push(if cfg.network_secret.trim().is_empty() {
        step(
            "网络密钥",
            "warn",
            "networkSecret 为空；私有网络需要填写",
            None,
        )
    } else {
        step("网络密钥", "ok", "已配置网络密钥", None)
    });
    let peers = cfg
        .peers
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|peer| !peer.trim().is_empty())
        .collect::<Vec<_>>();
    if peers.is_empty() {
        steps.push(step(
            "中继/Peer",
            "fail",
            "未配置 peers，异地设备无法找到中继服务器",
            None,
        ));
    } else {
        for peer in peers.iter().take(4) {
            let scheme = peer.split_once("://").map(|(s, _)| s).unwrap_or("tcp");
            let Some((host, port)) = parse_host_port(peer, scheme_port(peer)) else {
                steps.push(step("中继 TCP", "fail", format!("无法解析 {peer}"), None));
                continue;
            };
            if scheme == "udp" {
                steps.push(tcp_probe(host.clone(), port).await);
                steps.push(step(
                    "中继 UDP",
                    "info",
                    format!("{host}:{port} 使用 UDP；MeshDesk 同时尝试同端口 TCP 作为回退"),
                    None,
                ));
            } else {
                steps.push(tcp_probe(host, port).await);
            }
        }
    }
    steps.push(process_present(
        &["easytier-core.exe", "easytier.exe", "easytier-gui.exe"],
        "内置 core 可能启动失败；查看 logs/easytier.log",
    ));
    if cfg.no_tun {
        steps.push(step(
            "虚拟网卡",
            "info",
            "转发模式（无 TUN）：默认免管理员，不创建虚拟网卡；其他节点仍可通过虚拟 IP 访问本机，但本机不能主动发起访问",
            None,
        ));
    } else {
        steps.push(virtual_ip_present(&cfg.virtual_ip));
    }
    finish("easytier", steps)
}

async fn diagnose_n2n(cfg: &md_core::settings::N2nSettings) -> UnderlayDiagDto {
    let mut steps = Vec::new();
    steps.push(if cfg.enabled {
        step(
            "配置",
            "ok",
            format!("社区 {} · {}", cfg.community, cfg.virtual_ip),
            None,
        )
    } else {
        step("配置", "warn", "N2N 当前未启用", None)
    });
    if let Some((host, port)) = parse_host_port(&cfg.supernode, 7777) {
        let started = Instant::now();
        match tokio::net::UdpSocket::bind("0.0.0.0:0").await {
            Ok(socket) => match socket.connect((host.as_str(), port)).await {
                Ok(()) => {
                    let sent = socket.send(&[0u8; 4]).await.is_ok();
                    steps.push(step(
                        "Supernode UDP",
                        if sent { "info" } else { "fail" },
                        format!(
                            "{host}:{port} UDP 探测包{}；无响应不代表服务器不可用",
                            if sent { "已发送" } else { "发送失败" }
                        ),
                        Some(started.elapsed().as_millis() as u64),
                    ));
                }
                Err(err) => steps.push(step(
                    "Supernode UDP",
                    "fail",
                    format!("{host}:{port} 不可达：{err}"),
                    None,
                )),
            },
            Err(err) => steps.push(step(
                "Supernode UDP",
                "fail",
                format!("创建 UDP socket 失败：{err}"),
                None,
            )),
        }
    } else {
        steps.push(step("Supernode", "fail", "未配置 supernode", None));
    }
    steps.push(process_present(
        &["edge.exe", "n2n.exe"],
        "未找到内置 edge.exe；请确认 sidecars/n2n 随客户端安装",
    ));
    steps.push(virtual_ip_present(&cfg.virtual_ip));
    finish("n2n", steps)
}

async fn diagnose_frp(cfg: &md_core::settings::FrpSettings) -> UnderlayDiagDto {
    let mut steps = Vec::new();
    steps.push(if cfg.enabled {
        step(
            "配置",
            "ok",
            format!("{}:{} → {}", cfg.server, cfg.server_port, cfg.remote_port),
            None,
        )
    } else {
        step("配置", "warn", "FRP 当前未启用", None)
    });
    if let Some((host, port)) = parse_host_port(&cfg.server, cfg.server_port) {
        steps.push(tcp_probe(host, port).await);
    } else {
        steps.push(step("FRPS TCP", "fail", "未填写 FRP 服务器地址", None));
    }
    steps.push(process_present(
        &["frpc.exe"],
        "未找到内置 frpc.exe；请确认 sidecars/frp 随客户端安装",
    ));
    let started = Instant::now();
    let local = tokio::time::timeout(
        Duration::from_secs(2),
        TcpStream::connect(("127.0.0.1", cfg.local_port)),
    )
    .await;
    steps.push(match local {
        Ok(Ok(_)) => step(
            "本机监听",
            "ok",
            format!("127.0.0.1:{} 可连接", cfg.local_port),
            Some(started.elapsed().as_millis() as u64),
        ),
        Ok(Err(err)) => step(
            "本机监听",
            "warn",
            format!("127.0.0.1:{} 不可用：{err}", cfg.local_port),
            None,
        ),
        Err(_) => step(
            "本机监听",
            "warn",
            format!("127.0.0.1:{} 连接超时", cfg.local_port),
            None,
        ),
    });
    finish("frp", steps)
}

async fn diagnose_server(cfg: &md_core::settings::ServerSettings) -> UnderlayDiagDto {
    let mut steps = Vec::new();
    steps.push(if cfg.enabled {
        step(
            "配置",
            if cfg.url.trim().is_empty() {
                "warn"
            } else {
                "ok"
            },
            if cfg.url.trim().is_empty() {
                "尚未填写信令服务器地址"
            } else {
                "已配置信令服务器"
            },
            None,
        )
    } else {
        step("配置", "warn", "信令与中继当前未启用", None)
    });
    if cfg.url.trim().is_empty() {
        steps.push(step("信令 TCP", "fail", "未填写服务器 URL", None));
    } else {
        let scheme = cfg.url.split_once("://").map(|(s, _)| s).unwrap_or("wss");
        let default_port = match scheme {
            "ws" | "http" => 80,
            _ => 443,
        };
        if let Some((host, port)) = parse_host_port(&cfg.url, default_port) {
            steps.push(tcp_probe(host, port).await);
            steps.push(step(
                "WebSocket",
                "info",
                "TCP 可达；WebSocket 注册/查询需要客户端实际握手",
                None,
            ));
        } else {
            steps.push(step(
                "信令 TCP",
                "fail",
                format!("无法解析 {}", cfg.url),
                None,
            ));
        }
    }
    finish("server", steps)
}

fn finish(kind: &str, steps: Vec<DiagStepDto>) -> UnderlayDiagDto {
    let fail = steps.iter().filter(|s| s.status == "fail").count();
    let warn = steps.iter().filter(|s| s.status == "warn").count();
    let summary = if fail > 0 {
        if warn > 0 {
            format!("{fail} 项失败 · {warn} 项警告")
        } else {
            format!("{fail} 项失败")
        }
    } else if warn > 0 {
        format!("{warn} 项警告")
    } else {
        "全部检查通过".into()
    };
    UnderlayDiagDto {
        kind: kind.into(),
        ok: fail == 0,
        summary,
        steps,
        checked_at: md_core::util::now_ms(),
    }
}
