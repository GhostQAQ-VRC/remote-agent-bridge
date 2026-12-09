mod commands;
mod controller;
mod diagnose;
mod dto;
pub(crate) mod easytier_config;
mod host;
mod mcp_server;
mod media;
mod runtime;
mod sidecar;
mod ssh;
mod update;

use md_core::identity::Identity;
use md_core::settings::{data_dir, Persisted};
use runtime::Runtime;
use std::sync::Arc;
use tauri::Manager;

pub fn run() {
    let data_dir = std::env::var_os("MESHDESK_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(data_dir);
    let _ = std::fs::create_dir_all(&data_dir);
    init_logging(&data_dir);
    tracing::info!(dir = %data_dir.display(), "starting MeshDesk");

    let identity = match Identity::load_or_create(&data_dir) {
        Ok(identity) => Arc::new(identity),
        Err(err) => {
            tracing::error!(%err, "identity load failed; using an ephemeral identity");
            Arc::new(Identity::from_seed(md_core::util::random_bytes::<32>()))
        }
    };
    let persisted = Persisted::load(&data_dir);

    let run_result = tauri::Builder::default()
        .setup(move |app| {
            let media = tauri::async_runtime::block_on(media::MediaHub::start())?;
            let runtime = Runtime::new(
                app.handle().clone(),
                data_dir.clone(),
                identity.clone(),
                persisted.clone(),
                media,
            );
            app.manage(runtime.clone());
            tauri::async_runtime::spawn(async move {
                runtime.start_discovery();
                if runtime.settings().host_enabled && runtime.password_set() {
                    if let Err(err) = runtime.start_host().await {
                        tracing::warn!(%err, "auto-start host failed");
                        runtime.toast("error", format!("无法启动监听：{err}"));
                    }
                }
                if runtime.settings().underlays.easytier.enabled {
                    if let Err(err) = runtime.sync_easytier() {
                        tracing::warn!(%err, "auto-start EasyTier failed");
                        runtime.toast("error", format!("EasyTier 启动失败：{err}"));
                    }
                }
                if runtime.settings().mcp_enabled {
                    if let Err(err) = runtime.start_mcp().await {
                        tracing::warn!(%err, "auto-start MCP failed");
                        *runtime.inner.mcp_error.lock() = Some(format!("{err}"));
                        runtime.toast("error", format!("无法启动 MCP 服务：{err}"));
                    }
                }
                runtime.emit_state();
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let runtime = window.app_handle().state::<Runtime>();
                runtime.shutdown();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_easytier_toml,
            commands::get_codec_caps,
            commands::ssh_connect,
            commands::ssh_write,
            commands::ssh_disconnect,
            commands::start_easytier_elevated,
            diagnose::diagnose_underlay,
            diagnose::diagnose_underlay,
            update::check_update,
            update::open_release,
            commands::set_settings,
            commands::set_device_name,
            commands::set_password,
            commands::clear_password,
            commands::finish_setup,
            commands::start_host,
            commands::stop_host,
            commands::connect,
            commands::cancel_connect,
            commands::disconnect,
            commands::submit_password,
            commands::respond_host_auth,
            commands::read_clipboard,
            commands::send_pointer,
            commands::send_key,
            commands::set_view_only,
            commands::request_control,
            commands::set_clipboard_sync,
            commands::select_display,
            commands::set_quality,
            commands::get_video_bridge,
            commands::add_trusted,
            commands::remove_trusted,
            commands::share_info,
            commands::open_logs,
            commands::set_fullscreen,
            commands::window_control
        ])
        .run(tauri::generate_context!());
    if let Err(err) = run_result {
        tracing::error!("{err:?}");
    }
}

fn init_logging(dir: &std::path::Path) {
    let logs = dir.join("logs");
    let _ = std::fs::create_dir_all(&logs);
    let file_appender = tracing_appender::rolling::daily(&logs, "meshdesk.log");
    let (writer, guard) = tracing_appender::non_blocking(file_appender);
    // Keep the background writer alive for the process lifetime.
    Box::leak(Box::new(guard));
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        "meshdesk=debug,md_core=info,md_transport=info,md_capture=info,md_codec=info,md_input=info,md_underlay=info,warn"
            .into()
    });
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .try_init();
}
