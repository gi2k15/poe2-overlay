use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

const MARGIN: f64 = 24.0;
const WIDTH: f64 = 380.0;
const HEIGHT: f64 = 300.0;

#[derive(Clone, Serialize)]
struct KeyPayload {
    name: String,
    count: u32,
}

struct SpikeState {
    click_through: AtomicBool,
    visible: AtomicBool,
    count: AtomicU32,
}

/// Lógica comum aos dois mecanismos de atalho (plugin e portal).
fn handle_shortcut(app: &AppHandle, name: &str) {
    let state = app.state::<SpikeState>();
    let count = state.count.fetch_add(1, Ordering::SeqCst) + 1;
    eprintln!("[spike] atalho: {name} ({count})");
    let _ = app.emit(
        "spike-key",
        KeyPayload {
            name: name.to_string(),
            count,
        },
    );
    let Some(window) = app.get_webview_window("spike") else {
        return;
    };
    match name {
        "exit-edit" if state.click_through.load(Ordering::SeqCst) => {}
        "edit-mode" | "exit-edit" => {
            let enabled = !state.click_through.fetch_xor(true, Ordering::SeqCst);
            let _ = window.set_ignore_cursor_events(enabled);
            let _ = app.emit("spike-clickthrough", enabled);
            if !use_portal() {
                toggle_escape(app, !enabled);
            }
        }
        "toggle-visible" if std::env::var("SPIKE_HIDE").as_deref() != Ok("unmap") => {
            // Esconde só o conteúdo (CSS) sem desmapear a janela: no X11, hide()/show()
            // perde o conteúdo e o WebKit só repinta o que mudou (frame parcial).
            let visible = !state.visible.fetch_xor(true, Ordering::SeqCst);
            let ignore = !visible || state.click_through.load(Ordering::SeqCst);
            let _ = window.set_ignore_cursor_events(ignore);
            let _ = app.emit("spike-visible", visible);
        }
        "toggle-visible" => {
            if window.is_visible().unwrap_or(true) {
                let _ = window.hide();
            } else {
                let _ = window.show();
            }
        }
        _ => {}
    }
}

/// Item 7 do checklist: Esc é atalho global só enquanto o click-through está desligado.
/// Registra fora da thread do handler para não esperar a thread principal de dentro dela.
fn toggle_escape(app: &AppHandle, register: bool) {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let app = app.clone();
    std::thread::spawn(move || {
        let gs = app.global_shortcut();
        let result = if register {
            gs.register("Escape")
        } else {
            let r = gs.unregister("Escape");
            // global-hotkey 0.8 (x11) não dá flush depois do ungrab: o Esc continuaria
            // capturado no servidor X. Registrar de novo um atalho já ativo faz o grab
            // + check(), o que esvazia o buffer; o erro AlreadyRegistered é esperado.
            let _ = gs.register("F9");
            r
        };
        eprintln!("[spike] Esc registrar={register} -> {result:?} registrado_agora={}", gs.is_registered("Escape"));
        if let Err(e) = result {
            eprintln!("[spike] Esc (registrar={register}): erro: {e}");
        }
    });
}

fn use_portal() -> bool {
    cfg!(feature = "portal") && std::env::var("SPIKE_SHORTCUTS").as_deref() == Ok("portal")
}

#[cfg(feature = "portal")]
async fn run_portal(app: AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
    use futures_util::StreamExt;

    ashpd::register_host_app("io.github.gi2k15.poe2overlay.spike".try_into()?).await?;
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(Default::default()).await?;
    let shortcuts = [
        NewShortcut::new("step-next", "Próximo passo").preferred_trigger("ALT+Down"),
        NewShortcut::new("step-prev", "Passo anterior").preferred_trigger("ALT+Up"),
        NewShortcut::new("next-layout", "Próximo layout").preferred_trigger("ALT+Right"),
        NewShortcut::new("edit-mode", "Modo de edição").preferred_trigger("F9"),
        NewShortcut::new("toggle-visible", "Mostrar/ocultar").preferred_trigger("F10"),
    ];
    // Recebe o stream antes do bind para não perder ativações.
    let mut activated = portal.receive_activated().await?;
    let request = portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await?;
    match request.response() {
        Ok(bound) => eprintln!("[spike] portal: atalhos vinculados: {:?}", bound.shortcuts()),
        Err(e) => eprintln!("[spike] portal: bind recusado: {e}"),
    }
    while let Some(ev) = activated.next().await {
        handle_shortcut(&app, ev.shortcut_id());
    }
    Ok(())
}

fn create_window(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, "spike", WebviewUrl::App("index.html".into()))
        .title("spike")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(true)
        .inner_size(WIDTH, HEIGHT)
        .focusable(false)
        .visible(false)
        .build()?;

    if let Some(monitor) = window.current_monitor()? {
        let scale = monitor.scale_factor();
        let pos = monitor.position();
        let size = monitor.size();
        let x = pos.x as f64 + size.width as f64 - (WIDTH + MARGIN) * scale;
        let y = pos.y as f64 + MARGIN * scale;
        window.set_position(tauri::PhysicalPosition::new(x as i32, y as i32))?;
    }
    // No GTK, set_ignore_cursor_events precisa da janela já realizada (show antes).
    window.show()?;
    window.set_ignore_cursor_events(true)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

    let mut builder = tauri::Builder::default().manage(SpikeState {
        click_through: AtomicBool::new(true),
        visible: AtomicBool::new(true),
        count: AtomicU32::new(0),
    });

    if !use_portal() {
        let table: Vec<(Shortcut, &'static str)> = vec![
            (Shortcut::new(Some(Modifiers::ALT), Code::ArrowDown), "step-next"),
            (Shortcut::new(Some(Modifiers::ALT), Code::ArrowUp), "step-prev"),
            (Shortcut::new(Some(Modifiers::ALT), Code::ArrowRight), "next-layout"),
            (Shortcut::new(None, Code::F9), "edit-mode"),
            (Shortcut::new(None, Code::F10), "toggle-visible"),
            (Shortcut::new(None, Code::Escape), "exit-edit"),
        ];
        let plugin = tauri_plugin_global_shortcut::Builder::new()
            .with_shortcuts(["Alt+ArrowDown", "Alt+ArrowUp", "Alt+ArrowRight", "F9", "F10"])
            .expect("atalhos inválidos")
            .with_handler(move |app, shortcut, event| {
                if event.state() != ShortcutState::Pressed {
                    return;
                }
                if let Some((_, name)) = table.iter().find(|(s, _)| s == shortcut) {
                    handle_shortcut(app, name);
                }
            })
            .build();
        builder = builder.plugin(plugin);
    }

    builder
        .setup(|app| {
            create_window(app.handle())?;
            #[cfg(feature = "portal")]
            if use_portal() {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = run_portal(handle).await {
                        eprintln!("[spike] portal: erro: {e}");
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
