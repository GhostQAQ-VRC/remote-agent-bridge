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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Tray availability decides whether closing the window may hide it. Without a
/// tray there is no way back, so the close button must exit instead.
static TRAY_AVAILABLE: AtomicBool = AtomicBool::new(false);
/// `--minimized` is a process-wide flag but page loads happen on every
/// reload; only the first load should hide the window.
static HIDE_ON_FIRST_LOAD: Once = Once::new();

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
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .on_page_load(|webview, _payload| {
            HIDE_ON_FIRST_LOAD.call_once(|| {
                if std::env::args().any(|arg| arg == "--minimized") {
                    let _ = webview.window().hide();
                }
            });
        })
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
            match setup_tray(app) {
                Ok(()) => TRAY_AVAILABLE.store(true, Ordering::SeqCst),
                Err(err) => {
                    TRAY_AVAILABLE.store(false, Ordering::SeqCst);
                    tracing::warn!(%err, "tray icon setup failed; minimize-to-tray disabled");
                }
            }
            // Only re-register when the user enabled autostart. Calling
            // disable() on every launch would silently remove a startup entry
            // the user created through other tools.
            if runtime.settings().start_with_windows {
                if let Err(err) = sync_autostart(app, true) {
                    tracing::warn!(%err, "autostart sync failed");
                }
            }
            let start_minimized = std::env::args().any(|arg| arg == "--minimized");
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                if let Some(window) = handle.get_webview_window("main") {
                    if start_minimized {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                if start_minimized {
                    tokio::time::sleep(std::time::Duration::from_millis(1600)).await;
                    if let Some(window) = handle.get_webview_window("main") {
                        let _ = window.hide();
                    }
                }
            });
            tauri::async_runtime::spawn(async move {
                runtime.start_sidecar_monitor();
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
                if runtime.settings().underlays.n2n.enabled {
                    if let Err(err) = runtime.sync_n2n() {
                        tracing::warn!(%err, "auto-start N2N failed");
                        runtime.toast("error", format!("N2N 启动失败：{err}"));
                    }
                }
                if runtime.settings().underlays.frp.enabled {
                    if let Err(err) = runtime.sync_frp() {
                        tracing::warn!(%err, "auto-start FRP failed");
                        runtime.toast("error", format!("FRP 启动失败：{err}"));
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
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let runtime = window.app_handle().state::<Runtime>();
                let can_hide =
                    runtime.settings().minimize_to_tray && TRAY_AVAILABLE.load(Ordering::SeqCst);
                if can_hide {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    runtime.shutdown();
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_easytier_toml,
            commands::get_frp_toml,
            commands::get_codec_caps,
            commands::ssh_connect,
            commands::ssh_write,
            commands::ssh_disconnect,
            commands::start_easytier_elevated,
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

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示 MeshDesk", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 MeshDesk", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default tray icon".into()))?;
    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("MeshDesk")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn quit_app(app: &tauri::AppHandle) {
    if let Some(runtime) = app.try_state::<Runtime>() {
        runtime.shutdown();
    }
    app.exit(0);
}

fn sync_autostart(app: &tauri::App, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if enabled {
        manager.enable().map_err(|err| err.to_string())?;
    } else {
        manager.disable().map_err(|err| err.to_string())?;
    }
    Ok(())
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
