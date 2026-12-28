pub mod config;
pub mod core;
pub mod data;
pub mod data_loader;
pub mod full_guide;
pub mod layouts;
#[cfg(target_os = "linux")]
pub mod focus;
mod drag;
mod full_window;
mod geometry;
mod hotkeys;
pub mod log;
pub mod map;
pub mod map_images;
mod map_window;
mod paths;
mod placement;
pub mod route;
pub mod state;
mod storage;
mod tray;
#[cfg(target_os = "linux")]
mod unmanaged;
mod watcher;

use crate::config::{load_config, save_config};
use crate::core::{AppCore, Effect, Snapshot};
use crate::full_guide::{FullGuide, GuideUpdate};
use crate::full_window::{create_full_guide_window, FULL_GUIDE};
use crate::hotkeys::{bindings, HotkeyAction, EXIT_EDIT_KEY};
use crate::data::load_data;
use crate::data_loader::{download_update, update_available, FETCH_TIMEOUT};
use crate::map_window::{create_map_window, emit_map, show_map, MAP};
use crate::paths::{config_path, data_cache_dir, progress_path};
use crate::storage::{load_progress, save_progress};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const GUIDE: &str = "guide";
pub(crate) const GUIDE_TITLE: &str = "poe2-overlay";

/// Atalho efetivo da ação `ToggleEdit` (já com o fallback de `bindings`), usado no flush do Esc.
struct EditShortcut(Option<Shortcut>);

/// Serializa a gravação de progresso e config (threads do watcher e principal).
struct SaveLock(Mutex<()>);

/// Fila das ações de atalho. O handler do `global-hotkey` roda na thread de eventos do X11, que
/// também atende `register`/`unregister` pedidos pela thread principal: bloquear nela espera a
/// thread principal (getters de janela) enquanto a principal espera por ela (unregister do Esc),
/// e o app inteiro congela (overlay cortado, cliques mortos, Esc preso). Por isso o handler só
/// enfileira, e uma thread própria executa as ações em ordem.
struct Dispatcher(Mutex<std::sync::mpsc::Sender<HotkeyAction>>);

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
                let (view, full) = {
                    let core = lock_core(app);
                    (core.view(), core.full_guide())
                };
                let _ = app.emit_to(GUIDE, "guide-view", view);
                let _ = app.emit_to(FULL_GUIDE, "full-guide", full);
            }
            Effect::SaveProgress => {
                let (progress, writable) = {
                    let core = lock_core(app);
                    (core.tracker.progress().clone(), core.progress_writable)
                };
                if !writable {
                    continue;
                }
                let save_lock = app.state::<SaveLock>();
                let _save = save_lock.0.lock().unwrap_or_else(|e| e.into_inner());
                if let Err(e) = save_progress(&progress_path(), &progress) {
                    eprintln!("não foi possível salvar o progresso: {e}");
                }
            }
            Effect::SaveConfig => {
                let config = lock_core(app).config.clone();
                let save_lock = app.state::<SaveLock>();
                let _save = save_lock.0.lock().unwrap_or_else(|e| e.into_inner());
                if let Err(e) = save_config(&config_path(), &config) {
                    eprintln!("não foi possível salvar o config: {e}");
                }
            }
            Effect::EmitAppearance => {
                let appearance = lock_core(app).appearance();
                let _ = app.emit_to(GUIDE, "appearance", appearance);
            }
            Effect::ToggleVisible => {
                let (visible, effective, edit) = {
                    let core = lock_core(app);
                    (core.visible, core.effective_visible(), core.edit_mode)
                };
                if let Some(w) = guide_window(app) {
                    let _ = w.set_ignore_cursor_events(!visible || !edit);
                }
                let _ = app.emit_to(GUIDE, "visible", effective);
                if let Some(w) = app.get_webview_window(MAP) {
                    let _ = w.set_ignore_cursor_events(!visible || !edit);
                }
                emit_map(app);
            }
            Effect::SetEditMode(on) => set_edit_mode(app, on),
            Effect::ToggleFullGuide { can_show } => full_window::toggle_full_guide(app, can_show),
            Effect::RaiseWindows => {
                placement::reposition(app, MAP);
                placement::reposition(app, GUIDE);
                if full_window::is_shown() {
                    placement::reposition(app, FULL_GUIDE);
                }
                #[cfg(target_os = "linux")]
                unmanaged::raise_windows(app);
            }
            Effect::OpenConfig => open_config(app),
            Effect::UpdateGuides => spawn_download(app),
            Effect::SyncTray => {
                // O lock é solto no fim do `let`, antes de mexer no menu.
                let update = lock_core(app).update;
                tray::set_update_item(app, matches!(update, GuideUpdate::Available | GuideUpdate::Failed));
            }
            Effect::ShowMap => show_map(app),
            Effect::EmitMap => emit_map(app),
            Effect::Quit => {
                full_window::save_on_quit(app);
                app.exit(0);
            }
        }
    }
}

/// Abre o `config.toml` no editor padrão, numa thread própria (o `xdg-open` pode demorar a voltar).
fn open_config(app: &AppHandle) {
    let path = config_path();
    if !path.exists() {
        run_effects(app, vec![Effect::SaveConfig]);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // Variáveis que o `main.rs` define só para o overlay; o editor não deve herdá-las.
        let result = std::process::Command::new("xdg-open")
            .arg(&path)
            .env_remove("GDK_BACKEND")
            .env_remove("WEBKIT_DISABLE_DMABUF_RENDERER")
            .status();
        let error = match result {
            Ok(status) if status.success() => return,
            Ok(status) => status.to_string(),
            Err(e) => e.to_string(),
        };
        let effects = lock_core(&app)
            .add_warning(format!("Não foi possível abrir {}: {error}", path.display()));
        run_effects(&app, effects);
    });
}

fn set_edit_mode(app: &AppHandle, on: bool) {
    let (visible, effective) = {
        let mut core = lock_core(app);
        core.edit_mode = on;
        (core.visible, core.effective_visible())
    };
    let Some(window) = guide_window(app) else { return };
    let _ = window.set_ignore_cursor_events(!(on && visible));
    let _ = app.emit_to(GUIDE, "edit-mode", on);
    // Entrar/sair da edição muda a visibilidade efetiva quando o jogo não está em foco.
    let _ = app.emit_to(GUIDE, "visible", effective);
    if let Some(map) = app.get_webview_window(MAP) {
        let _ = map.set_ignore_cursor_events(!(on && visible));
    }
    emit_map(app);
    sync_exit_key(app);
    if on {
        placement::reposition(app, MAP);
        placement::reposition(app, GUIDE);
    } else {
        // Sair no meio de um arraste (Esc, F10): encerra e grava a última posição.
        drag::finish_drag(app, MAP);
        drag::finish_drag(app, GUIDE);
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
        let edit = lock_core(&app).edit_mode;
        let edit_key = app.state::<EditShortcut>().0;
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
            if let Some(key) = edit_key {
                let _ = gs.register(key);
            }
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

/// Chamado pelos handlers de atalho e do menu da bandeja: só enfileira, nunca bloqueia (ver `Dispatcher`).
fn dispatch(app: &AppHandle, action: HotkeyAction) {
    let tx = app.state::<Dispatcher>();
    let tx = tx.0.lock().unwrap_or_else(|e| e.into_inner());
    if tx.send(action).is_err() {
        eprintln!("fila de atalhos fechada; ação {action:?} perdida");
    }
}

/// Thread que executa as ações de atalho em ordem. Pode bloquear à vontade (janela, registro do Esc).
fn spawn_action_worker(app: AppHandle, rx: std::sync::mpsc::Receiver<HotkeyAction>) {
    std::thread::spawn(move || {
        for action in rx {
            let run = std::panic::AssertUnwindSafe(|| {
                let effects = lock_core(&app).on_action(action);
                run_effects(&app, effects);
            });
            if std::panic::catch_unwind(run).is_err() {
                eprintln!("panic ao executar a ação de atalho {action:?}; continuando");
            }
        }
    });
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

#[tauri::command]
fn get_full_guide(core: tauri::State<Mutex<AppCore>>) -> FullGuide {
    core.lock().unwrap_or_else(|e| e.into_inner()).full_guide()
}

#[tauri::command]
fn hide_full_guide(app: AppHandle) {
    full_window::hide_full_guide(&app);
}

#[tauri::command]
fn update_guides(app: AppHandle) {
    dispatch(&app, HotkeyAction::UpdateGuides);
}

#[tauri::command]
fn click_step(app: AppHandle, visit: usize, step: usize, mode: state::ClickMode) -> Result<(), String> {
    let effects = lock_core(&app).click_step(visit, step, mode)?;
    run_effects(&app, effects);
    Ok(())
}

fn create_window(app: &AppHandle, g: &config::WindowGeometry) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, GUIDE, WebviewUrl::App("index.html".into()))
        .title(GUIDE_TITLE)
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(true)
        .min_inner_size(drag::GUIDE_MIN.0, drag::GUIDE_MIN.1)
        .focusable(false)
        .visible(false)
        .build()?;

    // A janela full-guide fica oculta e manteria o processo vivo; sem o overlay, encerra.
    // Não toma o lock do núcleo aqui.
    let handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            handle.exit(0);
        }
    });

    #[cfg(target_os = "linux")]
    unmanaged::make_unmanaged(&window)?;

    placement::place(&window, g)?;
    // No GTK, set_ignore_cursor_events precisa da janela já realizada (show antes).
    window.show()?;
    window.set_ignore_cursor_events(true)?;
    Ok(())
}

fn register_hotkeys(app: &AppHandle, list: Vec<(Shortcut, HotkeyAction)>, mut warnings: Vec<String>) {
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

/// Consulta, numa thread própria, se há rota nova; o lock do núcleo só é tomado para registrar
/// o resultado e é solto antes de `run_effects`.
fn spawn_update_check(app: AppHandle, base_url: String, loaded_hash: String) {
    std::thread::spawn(move || {
        match update_available(&data_cache_dir(), &base_url, &loaded_hash, FETCH_TIMEOUT) {
            Ok(true) => {
                let effects = lock_core(&app).on_update_available();
                run_effects(&app, effects);
            }
            Ok(false) => {}
            Err(e) => eprintln!("consulta de atualização dos dados: {e}"),
        }
    });
}

/// Baixa a rota publicada numa thread própria, sem segurar o lock do núcleo, e a aplica.
fn spawn_download(app: &AppHandle) {
    let app = app.clone();
    let (base_url, loaded_hash) = {
        let core = lock_core(&app);
        (core.config.data_url.clone(), core.data_hash.clone())
    };
    std::thread::spawn(move || {
        let result = download_update(&data_cache_dir(), &base_url, &loaded_hash, FETCH_TIMEOUT);
        if let Err(e) = &result {
            eprintln!("atualização dos dados: {e}");
        }
        let effects = lock_core(&app).on_update_result(result);
        run_effects(&app, effects);
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![get_snapshot, set_appearance, select_character,
            get_full_guide, hide_full_guide, update_guides,
            click_step, map_window::get_map, drag::drag_begin, drag::drag_update, drag::drag_end
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let (config, config_warning) = load_config(&config_path());
            let (progress, progress_warning, progress_writable) = load_progress(&progress_path());
            // Em build de desenvolvimento a rota local (ainda não enviada ao GitHub) vale mais
            // que o `main` remoto: sem POE2_DATA_UPDATE=1, não usa cache nem baixa.
            let auto_update = config.auto_update_data
                && (!cfg!(debug_assertions) || std::env::var_os("POE2_DATA_UPDATE").is_some());
            let data_url = config.data_url.clone();
            let loaded = load_data(&data_cache_dir(), auto_update);
            let data_hash = loaded.content_hash;
            let mut core = AppCore::new(loaded.route, loaded.areas, progress, config, config_warning.is_none());
            core.progress_writable = progress_writable;
            core.data_hash = data_hash.clone();
            let (list, hotkey_warnings) = bindings(&core.config.hotkeys);
            let edit_shortcut = list.iter().find(|(_, a)| *a == HotkeyAction::ToggleEdit).map(|(s, _)| *s);
            core.warnings.extend(hotkey_warnings.iter().cloned());
            core.warnings.extend(config_warning.into_iter().chain(progress_warning));
            let guide = core.config.guide.clone();
            let full = core.config.full_guide_window.clone();
            let map = core.config.map.clone();
            // Estado gerenciado antes da janela e dos atalhos: nada pode chamar state() cedo demais.
            let (action_tx, action_rx) = std::sync::mpsc::channel();
            app.manage(Dispatcher(Mutex::new(action_tx)));
            spawn_action_worker(handle.clone(), action_rx);
            app.manage(EditShortcut(edit_shortcut));
            app.manage(SaveLock(Mutex::new(())));
            app.manage(EscKey { lock: Mutex::new(()), registered: AtomicBool::new(false) });
            app.manage(Mutex::new(core));
            app.manage(drag::WindowDrag::default());
            map_window::manage(&handle);
            // Antes do overlay, para ficar por baixo dele. Sem o mapa, o guia abre assim mesmo.
            if let Err(e) = create_map_window(&handle, &map) {
                eprintln!("não foi possível criar a janela do mapa: {e}");
                lock_core(&handle).warnings.push(format!("Não foi possível criar a janela do mapa: {e}"));
                // Janela criada pela metade: sem realização no GTK, mexer no clique dela derruba o app.
                if let Some(w) = handle.get_webview_window(MAP) {
                    let _ = w.destroy();
                }
            }
            create_window(&handle, &guide)?;
            create_full_guide_window(&handle, &full)?;
            // Sem bandeja (biblioteca ausente, por exemplo) o app segue funcionando pelos atalhos.
            let hotkeys_config = lock_core(&handle).config.hotkeys.clone();
            let tray_warning = tray::create_tray(&handle, &hotkeys_config, &list).err();
            register_hotkeys(&handle, list, tray_warning.into_iter().collect());
            // Roda sempre: além da visibilidade (`only_when_game_focused`), o foco reergue as janelas.
            #[cfg(target_os = "linux")]
            {
                let h = handle.clone();
                focus::spawn_poller(move |active| dispatch(&h, HotkeyAction::GameActive(active)));
            }
            map_window::start(&handle);
            watcher::spawn_watcher(handle.clone());
            if auto_update {
                spawn_update_check(handle, data_url, data_hash);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
