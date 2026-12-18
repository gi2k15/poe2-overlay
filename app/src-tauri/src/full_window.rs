//! Janela do guia completo (F8). Título próprio, para a regra do KWin do overlay não casar com ela.

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const FULL_GUIDE: &str = "full-guide";
pub const FULL_GUIDE_TITLE: &str = "Guia completo — poe2-overlay";

/// Cria a janela oculta. Fechar só oculta, para reabrir rápido com F8.
pub fn create_full_guide_window(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, FULL_GUIDE, WebviewUrl::App("full.html".into()))
        .title(FULL_GUIDE_TITLE)
        .inner_size(760.0, 860.0)
        .min_inner_size(420.0, 320.0)
        .resizable(true)
        .decorations(true)
        .always_on_top(false)
        .visible(false)
        .build()?;
    let hidden = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = hidden.hide();
        }
    });
    Ok(())
}

/// Roda na thread de ações (via `run_effects`), nunca no handler do atalho.
pub fn toggle_full_guide(app: &AppHandle) {
    let Some(window) = app.get_webview_window(FULL_GUIDE) else {
        eprintln!("guia completo: janela {FULL_GUIDE} não existe");
        return;
    };
    if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
        if let Err(e) = window.hide() {
            eprintln!("guia completo: não foi possível ocultar: {e}");
        }
        return;
    }
    if let Err(e) = window.show() {
        eprintln!("guia completo: não foi possível mostrar: {e}");
    }
    if let Err(e) = window.unminimize() {
        eprintln!("guia completo: não foi possível restaurar: {e}");
    }
    if let Err(e) = window.set_focus() {
        eprintln!("guia completo: não foi possível focar: {e}");
    }
    let _ = app.emit_to(FULL_GUIDE, "full-guide-shown", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn kwin_rule_titles() {
        assert_eq!(crate::GUIDE_TITLE, "poe2-overlay");
        assert_ne!(FULL_GUIDE_TITLE, crate::GUIDE_TITLE);
        assert_eq!(FULL_GUIDE, "full-guide");
    }
}
