//! Janela do mapa de layouts: não gerenciada (ver unmanaged.rs), transparente, por baixo do overlay.
//! Depois de criada nunca é ocultada: a página se esconde por CSS.
//!
//! Ordem dos locks: `MapDisplay` antes do núcleo, nunca o contrário. Nenhum dos dois é mantido ao
//! emitir o evento ou chamar a janela.

use crate::config::WindowGeometry;
use crate::data_loader::FETCH_TIMEOUT;
use crate::drag::MAP_MIN;
use crate::map::MapRequest;
use crate::map_images::{run_queue, MapDisplay, MapPayload};
use crate::paths::layouts_cache_dir;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAP: &str = "map";
pub const MAP_TITLE: &str = "Mapa — poe2-overlay";

/// Ponta de leitura da fila de imagens, guardada até o `start`.
struct PendingQueue(Mutex<Option<Receiver<MapRequest>>>);

/// Estado gerenciado da janela. Chamar no `setup` antes de criar qualquer janela.
pub fn manage(app: &AppHandle) {
    let (tx, rx) = channel();
    app.manage(Mutex::new(MapDisplay::new(tx)));
    app.manage(PendingQueue(Mutex::new(Some(rx))));
}

fn lock_display(app: &AppHandle) -> MutexGuard<'_, MapDisplay> {
    app.state::<Mutex<MapDisplay>>().inner().lock().unwrap_or_else(|e| e.into_inner())
}

/// Libera a pasta do cache no protocolo asset e sobe a thread que baixa as imagens.
pub fn start(app: &AppHandle) {
    let pending = app.state::<PendingQueue>();
    let Some(rx) = pending.0.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    let dir = layouts_cache_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("não foi possível criar {}: {e}", dir.display());
    }
    if let Err(e) = app.asset_protocol_scope().allow_directory(&dir, false) {
        eprintln!("não foi possível liberar {} para a janela do mapa: {e}", dir.display());
    }
    let app = app.clone();
    std::thread::spawn(move || {
        run_queue(rx, &dir, FETCH_TIMEOUT, |url, state| {
            // O lock é solto no fim do `let`, antes de emitir.
            let changed = lock_display(&app).set(url, state);
            if changed {
                emit_map(&app);
            }
        });
    });
}

/// Estado atual da janela. Com `request`, também pede as imagens: ler e enfileirar sob o mesmo lock
/// impede que duas threads invertam os pedidos.
fn payload(app: &AppHandle, request: bool) -> MapPayload {
    let mut display = lock_display(app);
    let (wanted, view) = {
        let core = crate::lock_core(app);
        (request.then(|| core.map_request()), core.map_view())
    };
    if let Some(wanted) = wanted {
        display.request(wanted);
    }
    display.payload(view)
}

fn emit(app: &AppHandle, payload: MapPayload) {
    if let Err(e) = app.emit_to(MAP, "map-view", payload) {
        eprintln!("não foi possível atualizar a janela do mapa: {e}");
    }
}

/// Pede as imagens do mapa e reenvia o estado à janela.
pub fn show_map(app: &AppHandle) {
    let payload = payload(app, true);
    emit(app, payload);
}

/// Só reenvia o estado à janela.
pub fn emit_map(app: &AppHandle) {
    let payload = payload(app, false);
    emit(app, payload);
}

#[tauri::command]
pub fn get_map(app: AppHandle) -> MapPayload {
    payload(&app, false)
}

pub fn create_map_window(app: &AppHandle, g: &WindowGeometry) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, MAP, WebviewUrl::App("map.html".into()))
        .title(MAP_TITLE)
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(true)
        .min_inner_size(MAP_MIN.0, MAP_MIN.1)
        .focusable(false)
        .visible(false)
        .build()?;

    #[cfg(target_os = "linux")]
    crate::unmanaged::make_unmanaged(&window)?;

    crate::placement::place(&window, g)?;
    // No GTK, set_ignore_cursor_events precisa da janela já realizada (show antes).
    window.show()?;
    window.set_ignore_cursor_events(true)?;
    Ok(())
}
