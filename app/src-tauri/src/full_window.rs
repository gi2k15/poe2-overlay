//! Janela do guia completo (F8). Título próprio, para a regra do KWin do overlay não casar com ela.
//! Sem decoração e semitransparente, como o overlay; arrastar e redimensionar vêm da página.

use crate::config::WindowGeometry;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub const FULL_GUIDE: &str = "full-guide";
pub const FULL_GUIDE_TITLE: &str = "Guia completo — poe2-overlay";

/// Estado de visibilidade controlado por nós: `is_visible()` do tao devolve `true` para a janela
/// recém-criada e oculta, e o primeiro F8 ocultava em vez de mostrar.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// Estado atual (fonte da verdade) para o snapshot inicial da página.
pub fn is_shown() -> bool {
    SHOWN.load(Ordering::SeqCst)
}

/// Decide o que o F8 faz: visível e não minimizada oculta; qualquer outro caso mostra.
#[derive(Debug, PartialEq)]
enum ToggleAction {
    Hide,
    Show,
}

fn decide_toggle(shown: bool, minimized: bool) -> ToggleAction {
    if shown && !minimized { ToggleAction::Hide } else { ToggleAction::Show }
}

/// Cria a janela já mapeada e "oculta" (página transparente, cliques atravessam). Nunca chamamos
/// `hide()`/`show()` nativos depois: remapear a janela transparente fazia o WebKit perder o buffer.
pub fn create_full_guide_window(app: &AppHandle, g: &WindowGeometry) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, FULL_GUIDE, WebviewUrl::App("full.html".into()))
        .title(FULL_GUIDE_TITLE)
        .inner_size(g.width as f64, g.height as f64)
        .min_inner_size(420.0, 320.0)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(false)
        .visible(true)
        .focused(false)
        .skip_taskbar(true)
        .build()?;
    window.set_ignore_cursor_events(true)?;
    // Mesma regra do overlay: com x e y salvos, a geometria está em pixels físicos e vale como está;
    // sem eles, largura/altura são lógicas (já aplicadas pelo builder, que usa o scale do monitor).
    if let (Some(x), Some(y)) = (g.x, g.y) {
        window.set_size(tauri::PhysicalSize::new(g.width, g.height))?;
        window.set_position(tauri::PhysicalPosition::new(x, y))?;
    }
    let hidden = window.clone();
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            // Lê a geometria aqui (thread da janela) e grava em outra thread: não bloqueia o evento.
            let geometry = physical_geometry(&hidden);
            conceal(&hidden);
            if let Some(geometry) = geometry {
                let app = handle.clone();
                std::thread::spawn(move || save_geometry(&app, geometry));
            }
        }
    });
    Ok(())
}

fn physical_geometry(window: &WebviewWindow) -> Option<(i32, i32, u32, u32)> {
    let pos = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some((pos.x, pos.y, size.width, size.height))
}

/// Grava posição e tamanho (pixels físicos) pelo mesmo caminho do overlay. Não chamar de handler de atalho.
fn save_geometry(app: &AppHandle, (x, y, w, h): (i32, i32, u32, u32)) {
    let effects = crate::lock_core(app).set_full_guide_geometry(x, y, w, h);
    crate::run_effects(app, effects);
}

/// "Oculta" sem hide() nativo: cliques atravessam, some da barra e a página fica transparente.
fn conceal(window: &WebviewWindow) {
    SHOWN.store(false, Ordering::SeqCst);
    if let Err(e) = window.set_ignore_cursor_events(true) {
        eprintln!("guia completo: não foi possível ignorar o cursor: {e}");
    }
    if let Err(e) = window.set_skip_taskbar(true) {
        eprintln!("guia completo: não foi possível sair da barra: {e}");
    }
    let _ = window.emit_to(FULL_GUIDE, "full-guide-visible", false);
}

/// Oculta a janela e salva a geometria. Roda na thread de ações ou num comando, nunca no handler do atalho.
pub fn hide_full_guide(app: &AppHandle) {
    let Some(window) = app.get_webview_window(FULL_GUIDE) else { return };
    let geometry = physical_geometry(&window);
    conceal(&window);
    if let Some(geometry) = geometry {
        save_geometry(app, geometry);
    }
}

/// Roda na thread de ações (via `run_effects`), nunca no handler do atalho.
pub fn toggle_full_guide(app: &AppHandle) {
    let Some(window) = app.get_webview_window(FULL_GUIDE) else {
        eprintln!("guia completo: janela {FULL_GUIDE} não existe");
        return;
    };
    // A regra do KWin mantém a janela por cima do jogo; visível e não minimizada, F8 sempre oculta.
    if decide_toggle(SHOWN.load(Ordering::SeqCst), window.is_minimized().unwrap_or(false)) == ToggleAction::Hide {
        hide_full_guide(app);
        return;
    }
    SHOWN.store(true, Ordering::SeqCst);
    if let Err(e) = window.set_ignore_cursor_events(false) {
        eprintln!("guia completo: não foi possível aceitar o cursor: {e}");
    }
    if let Err(e) = window.set_skip_taskbar(false) {
        eprintln!("guia completo: não foi possível voltar à barra: {e}");
    }
    if let Err(e) = window.unminimize() {
        eprintln!("guia completo: não foi possível restaurar: {e}");
    }
    if let Err(e) = window.set_focus() {
        eprintln!("guia completo: não foi possível focar: {e}");
    }
    let _ = app.emit_to(FULL_GUIDE, "full-guide-visible", true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn toggle_decision() {
        assert_eq!(decide_toggle(false, false), ToggleAction::Show);
        assert_eq!(decide_toggle(true, false), ToggleAction::Hide);
        assert_eq!(decide_toggle(true, true), ToggleAction::Show);
        assert_eq!(decide_toggle(false, true), ToggleAction::Show);
    }

    #[test] fn kwin_rule_titles() {
        assert_eq!(crate::GUIDE_TITLE, "poe2-overlay");
        assert_ne!(FULL_GUIDE_TITLE, crate::GUIDE_TITLE);
        assert_eq!(FULL_GUIDE, "full-guide");
    }
}
