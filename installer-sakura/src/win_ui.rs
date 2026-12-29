#![cfg(target_os = "windows")]

use crate::assets;
use crate::core::{
    build_nsis_dir_arg, candidate_launcher_paths, escape_json_for_script, render_installer_html,
    verify_payload_sha256, InstallerConfig, UiCommand,
};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

const HTML_TEMPLATE: &str = include_str!("../ui/index.html");

#[derive(Debug)]
enum AppEvent {
    Ui(UiCommand),
    Js(String),
    InstallFinished { ok: bool },
}

fn default_install_dir() -> String {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        format!("{local}\\EternalLauncher")
    } else {
        "C:\\Program Files\\EternalLauncher".to_string()
    }
}

fn extract_verified_payload() -> Result<(PathBuf, PathBuf), String> {
    if !assets::HAS_PAYLOAD || assets::PAYLOAD_BYTES.is_empty() {
        return Err("Esta compilación de prueba no incluye el paquete NSIS embebido.".to_string());
    }
    verify_payload_sha256(assets::PAYLOAD_BYTES, assets::PAYLOAD_SHA256)?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!(
        "eternal-sakura-setup-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("No se pudo crear carpeta temporal: {e}"))?;
    let exe_path = temp_dir.join("EternalLauncher-nsis-payload.exe");
    fs::write(&exe_path, assets::PAYLOAD_BYTES)
        .map_err(|e| format!("No se pudo extraer el paquete de instalación: {e}"))?;
    Ok((temp_dir, exe_path))
}

fn cleanup_temp_dir(dir: &PathBuf) {
    let _ = fs::remove_dir_all(dir);
}

fn run_classic_fallback() -> Result<(), String> {
    let (temp_dir, exe_path) = extract_verified_payload()?;
    let status = Command::new(&exe_path)
        .status()
        .map_err(|e| format!("No se pudo abrir el instalador clásico: {e}"))?;
    cleanup_temp_dir(&temp_dir);
    if status.success() {
        Ok(())
    } else {
        Err("El instalador clásico se cerró antes de completar la instalación.".to_string())
    }
}

fn emit_js(proxy: &EventLoopProxy<AppEvent>, fn_name: &str, payload: serde_json::Value) {
    let json = escape_json_for_script(&payload.to_string());
    let script = format!("window.{fn_name} && window.{fn_name}({json});");
    let _ = proxy.send_event(AppEvent::Js(script));
}

pub fn run() {
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let default_dir = default_install_dir();
    let size_mb = if assets::PAYLOAD_SIZE > 0 {
        format!("{:.1} MiB", assets::PAYLOAD_SIZE as f64 / (1024.0 * 1024.0))
    } else {
        "Modo vista previa".to_string()
    };

    let config = InstallerConfig {
        version: assets::ETERNAL_VERSION,
        upstream_tag: assets::UPSTREAM_TAG,
        logo_data_uri: format!("data:image/png;base64,{}", assets::LOGO_PNG_B64),
        notice_text: assets::NOTICE_TEXT,
        default_install_dir: default_dir.clone(),
        payload_size_mb: size_mb,
        has_payload: assets::HAS_PAYLOAD,
    };
    let html = render_installer_html(HTML_TEMPLATE, &config);

    let window = match WindowBuilder::new()
        .with_title("EternalLauncher — Instalador Sakura")
        .with_inner_size(LogicalSize::new(780.0, 530.0))
        .with_resizable(false)
        .with_decorations(false)
        .build(&event_loop)
    {
        Ok(win) => win,
        Err(_) => {
            let _ = run_classic_fallback();
            return;
        }
    };

    let ipc_proxy = proxy.clone();
    let webview = match WebViewBuilder::new()
        .with_background_color((28, 16, 31, 255))
        .with_devtools(false)
        .with_html(html)
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<UiCommand>(req.body()) {
                let _ = ipc_proxy.send_event(AppEvent::Ui(cmd));
            }
        })
        .build(&window)
    {
        Ok(wv) => wv,
        Err(_) => {
            // If WebView2 is unavailable on this machine, fall back seamlessly to classic NSIS.
            drop(window);
            let _ = run_classic_fallback();
            return;
        }
    };

    let installing = Arc::new(AtomicBool::new(false));
    let _keep_webview_alive = webview;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if !installing.load(Ordering::SeqCst) {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(AppEvent::Js(script)) => {
                let _ = _keep_webview_alive.evaluate_script(&script);
            }
            Event::UserEvent(AppEvent::InstallFinished { .. }) => {
                installing.store(false, Ordering::SeqCst);
            }
            Event::UserEvent(AppEvent::Ui(cmd)) => match cmd {
                UiCommand::Drag => {
                    let _ = window.drag_window();
                }
                UiCommand::Minimize => {
                    window.set_minimized(true);
                }
                UiCommand::Close => {
                    if !installing.load(Ordering::SeqCst) {
                        *control_flow = ControlFlow::Exit;
                    }
                }
                UiCommand::Browse => {
                    if installing.load(Ordering::SeqCst) {
                        return;
                    }
                    let browse_proxy = proxy.clone();
                    std::thread::spawn(move || {
                        if let Some(folder) = rfd::FileDialog::new()
                            .set_title("Selecciona la carpeta de instalación de EternalLauncher")
                            .pick_folder()
                        {
                            emit_js(
                                &browse_proxy,
                                "__eternalOnFolderSelected",
                                serde_json::json!({ "path": folder.to_string_lossy() }),
                            );
                        }
                    });
                }
                UiCommand::Install { custom_dir } => {
                    if installing.swap(true, Ordering::SeqCst) {
                        return;
                    }
                    let effective_custom = custom_dir.filter(|d| {
                        let t = d.trim();
                        !t.is_empty() && !t.eq_ignore_ascii_case(&default_dir)
                    });
                    let dir_arg = match build_nsis_dir_arg(effective_custom.as_deref()) {
                        Ok(arg) => arg,
                        Err(msg) => {
                            installing.store(false, Ordering::SeqCst);
                            emit_js(
                                &proxy,
                                "__eternalOnInstallError",
                                serde_json::json!({ "message": msg }),
                            );
                            return;
                        }
                    };

                    let worker_proxy = proxy.clone();
                    std::thread::spawn(move || {
                        emit_js(
                            &worker_proxy,
                            "__eternalOnProgress",
                            serde_json::json!({
                                "percent": 18,
                                "label": "Verificando integridad SHA-256 del paquete..."
                            }),
                        );

                        let (temp_dir, exe_path) = match extract_verified_payload() {
                            Ok(pair) => pair,
                            Err(msg) => {
                                emit_js(
                                    &worker_proxy,
                                    "__eternalOnInstallError",
                                    serde_json::json!({ "message": msg }),
                                );
                                let _ = worker_proxy.send_event(AppEvent::InstallFinished { ok: false });
                                return;
                            }
                        };

                        emit_js(
                            &worker_proxy,
                            "__eternalOnProgress",
                            serde_json::json!({
                                "percent": 52,
                                "label": "Instalando EternalLauncher Sakura Edition..."
                            }),
                        );

                        let mut command = Command::new(&exe_path);
                        command.arg("/S");
                        if let Some(d_arg) = dir_arg {
                            // NSIS requires /D=<path> unquoted as the final argument.
                            command.raw_arg(d_arg);
                        }

                        let outcome = command.status();
                        cleanup_temp_dir(&temp_dir);

                        match outcome {
                            Ok(status) if status.success() => {
                                emit_js(
                                    &worker_proxy,
                                    "__eternalOnProgress",
                                    serde_json::json!({
                                        "percent": 100,
                                        "label": "¡Instalación completada!"
                                    }),
                                );
                                emit_js(
                                    &worker_proxy,
                                    "__eternalOnInstallDone",
                                    serde_json::json!({}),
                                );
                                let _ = worker_proxy.send_event(AppEvent::InstallFinished { ok: true });
                            }
                            Ok(status) => {
                                let code = status
                                    .code()
                                    .map(|c| c.to_string())
                                    .unwrap_or_else(|| "desconocido".to_string());
                                emit_js(
                                    &worker_proxy,
                                    "__eternalOnInstallError",
                                    serde_json::json!({
                                        "message": format!(
                                            "El instalador terminó con código {code}. Cierra EternalLauncher si está abierto o prueba el instalador clásico."
                                        )
                                    }),
                                );
                                let _ = worker_proxy.send_event(AppEvent::InstallFinished { ok: false });
                            }
                            Err(err) => {
                                emit_js(
                                    &worker_proxy,
                                    "__eternalOnInstallError",
                                    serde_json::json!({
                                        "message": format!("No se pudo ejecutar el instalador: {err}")
                                    }),
                                );
                                let _ = worker_proxy.send_event(AppEvent::InstallFinished { ok: false });
                            }
                        }
                    });
                }
                UiCommand::OpenClassic => {
                    if installing.swap(true, Ordering::SeqCst) {
                        return;
                    }
                    let worker_proxy = proxy.clone();
                    std::thread::spawn(move || {
                        let res = run_classic_fallback();
                        let _ = worker_proxy.send_event(AppEvent::InstallFinished { ok: res.is_ok() });
                        match res {
                            Ok(()) => emit_js(
                                &worker_proxy,
                                "__eternalOnInstallDone",
                                serde_json::json!({}),
                            ),
                            Err(msg) => emit_js(
                                &worker_proxy,
                                "__eternalOnInstallError",
                                serde_json::json!({ "message": msg }),
                            ),
                        }
                    });
                }
                UiCommand::Launch { custom_dir } => {
                    let local = std::env::var("LOCALAPPDATA").ok();
                    let pf = std::env::var("ProgramFiles").ok();
                    let candidates = candidate_launcher_paths(
                        custom_dir.as_deref(),
                        local.as_deref(),
                        pf.as_deref(),
                    );
                    if let Some(exe) = candidates.into_iter().find(|p| p.is_file()) {
                        let _ = Command::new(exe).spawn();
                    }
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}
