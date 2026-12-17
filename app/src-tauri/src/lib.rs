pub mod config;
pub mod core;
mod hotkeys;
pub mod log;
mod paths;
pub mod route;
pub mod state;
mod storage;
mod watcher;

use crate::config::{load_config, save_config};
use crate::core::{AppCore, Effect, Snapshot};
use crate::hotkeys::{bindings, HotkeyAction, EXIT_EDIT_KEY};
use crate::paths::{config_path, progress_path};
use crate::route::load_embedded;
use crate::storage::{load_progress, save_progress};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const MARGIN: f64 = 24.0;
const GUIDE: &str = "guide";

/// Se o conteúdo do guia está visível (F10). Não desmapeia a janela: no X11 isso deixa frame parcial.
struct Visible(AtomicBool);

/// Serializa o registro do Esc: `registered` só muda sob `lock`.
struct EscKey {
    lock: Mutex<()>,
    registered: AtomicBool,
}

fn lock_core(app: &AppHandle) -> std::sync::MutexGuard<'_, AppCore> {
    app.state::<Mutex<AppCore>>().inner().lock().unwrap_or_else(|e| e.into_inner())
}

fn guide_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    app.get_webview_window(GUIDE)
}

/// Executa os efeitos do núcleo. Nunca segura o lock do núcleo ao emitir ou chamar a janela.
pub fn run_effects(app: &AppHandle, effects: Vec<Effect>) {
    for effect in effects {
        match effect {
            Effect::EmitView => {
                let view = lock_core(app).view();
                let _ = app.emit_to(GUIDE, "guide-view", view);
            }
            Effect::SaveProgress => {
                let progress = lock_core(app).tracker.progress().clone();
                if let Err(e) = save_progress(&progress_path(), &progress) {
                    eprintln!("não foi possível salvar o progresso: {e}");
                }
            }
            Effect::SaveConfig => {
                let config = lock_core(app).config.clone();
                if let Err(e) = save_config(&config_path(), &config) {
                    eprintln!("não foi possível salvar o config: {e}");
                }
            }
            Effect::EmitAppearance => {
                let appearance = lock_core(app).appearance();
                let _ = app.emit_to(GUIDE, "appearance", appearance);
            }
            Effect::ToggleVisible => {
                let visible = !app.state::<Visible>().0.fetch_xor(true, Ordering::SeqCst);
                let edit = lock_core(app).edit_mode;
                if let Some(w) = guide_window(app) {
                    let _ = w.set_ignore_cursor_events(!visible || !edit);
                }
                let _ = app.emit_to(GUIDE, "visible", visible);
            }
            Effect::SetEditMode(on) => set_edit_mode(app, on),
        }
    }
}

fn set_edit_mode(app: &AppHandle, on: bool) {
    lock_core(app).edit_mode = on;
    let visible = app.state::<Visible>().0.load(Ordering::SeqCst);
    let Some(window) = guide_window(app) else { return };
    let _ = window.set_ignore_cursor_events(!(on && visible));
    let _ = app.emit_to(GUIDE, "edit-mode", on);
    sync_exit_key(app);
    if !on {
        if let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) {
            let effects = lock_core(app).set_guide_geometry(pos.x, pos.y, size.width, size.height);
            run_effects(app, effects);
        }
    }
}

/// Esc é atalho global só enquanto o modo edição está ativo. Roda fora da thread do handler
/// para não esperar a thread principal de dentro dela. As threads são serializadas por
/// `EscKey::lock` e decidem pelo estado ATUAL de `edit_mode`, de forma idempotente: F9 F9
/// rápido nunca deixa o Esc preso.
fn sync_exit_key(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let esc = app.state::<EscKey>();
        let _guard = esc.lock.lock().unwrap_or_else(|e| e.into_inner());
        let (edit, edit_key) = {
            let core = lock_core(&app);
            (core.edit_mode, core.config.hotkeys.edit_mode.clone())
        };
        let registered = esc.registered.load(Ordering::SeqCst);
        let gs = app.global_shortcut();
        let result = if edit && !registered {
            let r = gs.on_shortcut(EXIT_EDIT_KEY, |app, _, event| {
                if event.state() == ShortcutState::Pressed {
                    dispatch(app, HotkeyAction::ExitEdit);
                }
            });
            if r.is_ok() {
                esc.registered.store(true, Ordering::SeqCst);
            }
            r
        } else if !edit && registered {
            let r = gs.unregister(EXIT_EDIT_KEY);
            esc.registered.store(false, Ordering::SeqCst);
            // O global-hotkey 0.8 (X11) não dá flush depois do ungrab: sem isto o Esc ficaria
            // preso no servidor X. Registrar de novo um atalho já ativo faz grab + check(), que
            // esvazia o buffer; o erro AlreadyRegistered é esperado e ignorado.
            let _ = gs.register(edit_key.as_str());
            r
        } else {
            Ok(())
        };
        if let Err(e) = result {
            eprintln!("Esc (edição={edit}): {e}");
            lock_core(&app).warnings.push(format!("Falha ao ajustar o atalho {EXIT_EDIT_KEY}: {e}"));
            run_effects(&app, vec![Effect::EmitView]);
        }
    });
}

fn dispatch(app: &AppHandle, action: HotkeyAction) {
    let effects = lock_core(app).on_action(action);
    run_effects(app, effects);
}

#[tauri::command]
fn get_snapshot(core: tauri::State<Mutex<AppCore>>) -> Snapshot {
    core.lock().unwrap_or_else(|e| e.into_inner()).snapshot()
}

#[tauri::command]
fn set_appearance(app: AppHandle, opacity: f64, font_size: u32) {
    let effects = lock_core(&app).set_appearance(opacity, font_size);
    run_effects(&app, effects);
}

#[tauri::command]
fn select_character(app: AppHandle, name: String) {
    let effects = lock_core(&app).select_character(&name);
    run_effects(&app, effects);
}

fn create_window(app: &AppHandle, g: &config::WindowGeometry) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, GUIDE, WebviewUrl::App("index.html".into()))
        .title("poe2-overlay")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(true)
        .focusable(false)
        .visible(false)
        .build()?;

    // Regra: com posição salva (x e y), a geometria foi gravada em pixels físicos (ver
    // set_edit_mode) e é usada como está. Sem posição salva, largura/altura são o padrão
    // em pixels lógicos e são convertidas pelo scale do monitor atual.
    let monitor = window.current_monitor()?;
    let scale = monitor.as_ref().map_or(1.0, |m| m.scale_factor());
    match (g.x, g.y) {
        (Some(x), Some(y)) => {
            window.set_size(tauri::PhysicalSize::new(g.width, g.height))?;
            window.set_position(tauri::PhysicalPosition::new(x, y))?;
        }
        _ => {
            let w = (g.width as f64 * scale).round();
            let h = (g.height as f64 * scale).round();
            window.set_size(tauri::PhysicalSize::new(w as u32, h as u32))?;
            if let Some(monitor) = monitor {
                let pos = monitor.position();
                let size = monitor.size();
                let x = pos.x as f64 + size.width as f64 - w - MARGIN * scale;
                let y = pos.y as f64 + MARGIN * scale;
                window.set_position(tauri::PhysicalPosition::new(x as i32, y as i32))?;
            }
        }
    }
    // No GTK, set_ignore_cursor_events precisa da janela já realizada (show antes).
    window.show()?;
    window.set_ignore_cursor_events(true)?;
    Ok(())
}

fn register_hotkeys(app: &AppHandle) {
    let (list, mut warnings) = bindings(&lock_core(app).config.hotkeys);
    for (shortcut, action) in list {
        let result = app.global_shortcut().on_shortcut(shortcut, move |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                dispatch(app, action);
            }
        });
        if let Err(e) = result {
            warnings.push(format!("Não foi possível registrar o atalho de {action:?}: {e}"));
        }
    }
    lock_core(app).warnings.extend(warnings);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![get_snapshot, set_appearance, select_character])
        .setup(|app| {
            let handle = app.handle().clone();
            let (config, config_warning) = load_config(&config_path());
            let (progress, progress_warning) = load_progress(&progress_path());
            let (route, areas) = load_embedded();
            let mut core = AppCore::new(route, areas, progress, config, config_warning.is_none());
            core.warnings.extend(config_warning.into_iter().chain(progress_warning));
            let guide = core.config.guide.clone();
            // Estado gerenciado antes da janela e dos atalhos: nada pode chamar state() cedo demais.
            app.manage(Visible(AtomicBool::new(true)));
            app.manage(EscKey { lock: Mutex::new(()), registered: AtomicBool::new(false) });
            app.manage(Mutex::new(core));
            create_window(&handle, &guide)?;
            register_hotkeys(&handle);
            watcher::spawn_watcher(handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
