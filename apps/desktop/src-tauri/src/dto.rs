use md_core::settings::{DeviceRecord, RecentEntry, Settings, TrustedDevice};
use md_underlay::LanPeer;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityDto {
    pub name: String,
    pub code: String,
    pub fingerprint: String,
    pub platform: String,
    pub public_key: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomingSessionDto {
    pub id: String,
    pub peer_name: String,
    pub peer_code: String,
    pub platform: String,
    pub view_only: bool,
    pub started_at: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HostDto {
    pub listening: bool,
    pub port: u16,
    pub password_set: bool,
    pub sessions: Vec<IncomingSessionDto>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PeerDto {
    pub code: String,
    pub name: String,
    pub platform: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sas: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteDto {
    pub kind: String,
    pub label: String,
    pub addr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateDto {
    pub kind: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub addr: Option<String>,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<u32>,
}

impl CandidateDto {
    pub fn new(kind: &str, label: &str, addr: impl Into<Option<String>>) -> Self {
        Self {
            kind: kind.to_string(),
            label: label.to_string(),
            addr: addr.into(),
            state: "pending".into(),
            rtt_ms: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StatsDto {
    pub fps: f64,
    pub kbps: f64,
    pub rtt_ms: u32,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub encoder: String,
    pub frames: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDto {
    pub id: String,
    pub phase: String,
    pub direction: String,
    pub peer: PeerDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<RouteDto>,
    pub candidates: Vec<CandidateDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<StatsDto>,
    pub view_only: bool,
    pub control_allowed: bool,
    pub clipboard: bool,
    pub displays: Vec<md_capture::DisplayInfo>,
    pub display_id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagStepDto {
    pub label: String,
    pub status: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnderlayDiagDto {
    pub kind: String,
    pub ok: bool,
    pub summary: String,
    pub steps: Vec<DiagStepDto>,
    pub checked_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshEventDto {
    pub id: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarStatusDto {
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnderlayRuntimeDto {
    pub easytier: SidecarStatusDto,
    pub n2n: SidecarStatusDto,
    pub frp: SidecarStatusDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodecCapsDto {
    pub h264_hardware: Option<String>,
    pub h265_encode: bool,
    pub local_refresh_hz: u32,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct McpAuditDto {
    pub id: String,
    pub at: u64,
    pub tool: String,
    pub target: String,
    pub ok: bool,
    pub duration_ms: u64,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpRemoteDto {
    pub code: String,
    pub name: String,
    pub view_only: bool,
    pub control_allowed: bool,
    pub route: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpRuntimeDto {
    pub running: bool,
    pub port: u16,
    pub url: String,
    pub token: String,
    pub bridge_path: String,
    pub tools: Vec<serde_json::Value>,
    pub audit: Vec<McpAuditDto>,
    pub remote: Option<McpRemoteDto>,
    pub error: Option<String>,
    pub workspace: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDto {
    pub identity: IdentityDto,
    pub settings: Settings,
    pub host: HostDto,
    pub session: Option<SessionDto>,
    pub devices: Vec<DeviceRecord>,
    pub history: Vec<RecentEntry>,
    pub lan_peers: Vec<LanPeer>,
    pub trusted: Vec<TrustedDevice>,
    pub mcp: McpRuntimeDto,
    pub ssh_sessions: usize,
    pub underlay_runtime: UnderlayRuntimeDto,
    pub version: String,
    pub first_run: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostAuthRequestDto {
    pub id: String,
    pub peer: PeerDto,
    pub sas: String,
    pub permission: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum AppEventDto {
    #[serde(rename = "host-auth", rename_all = "camelCase")]
    HostAuth { request: HostAuthRequestDto },
    #[serde(rename = "password-required", rename_all = "camelCase")]
    PasswordRequired {
        peer: PeerDto,
        sas: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        attempts_left: Option<u32>,
    },
    #[serde(rename = "ended", rename_all = "camelCase")]
    Ended { reason: String, kind: String },
    #[serde(rename = "toast", rename_all = "camelCase")]
    Toast { tone: String, message: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoBridgeDto {
    pub url: String,
    pub token: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareInfoDto {
    pub code: String,
    pub lan: Vec<String>,
    pub port: u16,
}
