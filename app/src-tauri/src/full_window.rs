//! Janela do guia completo (F11). Não gerenciada (ver unmanaged.rs), sem decoração e opaca (a janela grande transparente piscava no WebKitGTK); usa hide()/show() nativos; arrastar e redimensionar vêm da página.

use crate::config::WindowGeometry;
use crate::drag::{finish_drag, limits, FULL_GUIDE_MIN};
use crate::geometry::{centered, for_opening, Rect};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub const FULL_GUIDE: &str = "full-guide";
pub const FULL_GUIDE_TITLE: &str = "Guia completo — poe2-overlay";

/// Estado de visibilidade controlado por nós: `is_visible()` do tao devolve `true` para a janela
/// recém-criada e oculta, e o primeiro F11 ocultava em vez de mostrar.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// Decide o que o F11 faz: visível, oculta (com qualquer foco); oculta, mostra só com o jogo ativo
/// (`can_show`); senão ignora.
#[derive(Debug, PartialEq)]
enum ToggleAction {
    Hide,
    Show,
    Ignore,
}

pub fn is_shown() -> bool {
    SHOWN.load(Ordering::SeqCst)
}

fn decide_toggle(shown: bool, can_show: bool) -> ToggleAction {
    if shown { ToggleAction::Hide } else if can_show { ToggleAction::Show } else { ToggleAction::Ignore }
}

/// Cria a janela oculta e opaca; o F11 a mostra.
pub fn create_full_guide_window(app: &AppHandle, g: &WindowGeometry) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, FULL_GUIDE, WebviewUrl::App("full.html".into()))
        .title(FULL_GUIDE_TITLE)
        .inner_size(g.width as f64, g.height as f64)
        .min_inner_size(FULL_GUIDE_MIN.0, FULL_GUIDE_MIN.1)
        .resizable(true)
        .decorations(false)
        .transparent(false)
        .shadow(false)
        .always_on_top(false)
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .build()?;
    #[cfg(target_os = "linux")]
    crate::unmanaged::make_unmanaged(&window)?;
    // Mesma regra do overlay: com x e y salvos, a geometria está em pixels físicos; sem eles,
    // largura/altura são lógicas. Sem gerenciador de janelas, quem centraliza é o app.
    let rect = match (g.x, g.y, window.primary_monitor()?) {
        (Some(x), Some(y), _) => {
            Some(for_opening(Rect { x, y, width: g.width, height: g.height }, &limits(&window)?))
        }
        (_, _, Some(m)) => {
            let px = |v: u32| (v as f64 * m.scale_factor()).round() as u32;
            let (pos, size) = (m.position(), m.size());
            let area = Rect { x: pos.x, y: pos.y, width: size.width, height: size.height };
            Some(centered(px(g.width), px(g.height), area))
        }
        _ => None,
    };
    if let Some(r) = rect {
        window.set_size(tauri::PhysicalSize::new(r.width, r.height))?;
        window.set_position(tauri::PhysicalPosition::new(r.x, r.y))?;
    }
    let hidden = window.clone();
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            conceal(&hidden);
            // Grava em outra thread: não bloqueia o evento.
            let app = handle.clone();
            std::thread::spawn(move || finish_drag(&app, FULL_GUIDE));
        }
    });
    Ok(())
}

fn conceal(window: &WebviewWindow) {
    SHOWN.store(false, Ordering::SeqCst);
    if let Err(e) = window.hide() {
        eprintln!("guia completo: não foi possível ocultar: {e}");
    }
}

/// Oculta a janela, encerrando um arraste em andamento. Roda na thread de ações ou num comando, nunca no handler do atalho.
pub fn hide_full_guide(app: &AppHandle) {
    let Some(window) = app.get_webview_window(FULL_GUIDE) else { return };
    conceal(&window);
    finish_drag(app, FULL_GUIDE);
}

/// Ao encerrar o app: grava a geometria de um arraste em andamento.
pub fn save_on_quit(app: &AppHandle) {
    finish_drag(app, FULL_GUIDE);
}

/// Roda na thread de ações (via `run_effects`), nunca no handler do atalho.
pub fn toggle_full_guide(app: &AppHandle, can_show: bool) {
    let Some(window) = app.get_webview_window(FULL_GUIDE) else {
        eprintln!("guia completo: janela {FULL_GUIDE} não existe");
        return;
    };
    match decide_toggle(is_shown(), can_show) {
        ToggleAction::Hide => {
            hide_full_guide(app);
            return;
        }
        ToggleAction::Ignore => return,
        ToggleAction::Show => {}
    }
    SHOWN.store(true, Ordering::SeqCst);
    if let Err(e) = window.show() {
        eprintln!("guia completo: não foi possível mostrar: {e}");
    }
    let _ = app.emit_to(FULL_GUIDE, "full-guide-shown", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn toggle_decision() {
        // visível: oculta com qualquer foco
        assert_eq!(decide_toggle(true, true), ToggleAction::Hide);
        assert_eq!(decide_toggle(true, false), ToggleAction::Hide);
        // oculta: mostra só com o jogo ativo
        assert_eq!(decide_toggle(false, true), ToggleAction::Show);
        assert_eq!(decide_toggle(false, false), ToggleAction::Ignore);
    }

    #[test] fn window_titles() {
        assert_eq!(crate::GUIDE_TITLE, "poe2-overlay");
        assert_ne!(FULL_GUIDE_TITLE, crate::GUIDE_TITLE);
        assert_eq!(FULL_GUIDE, "full-guide");
    }
}
