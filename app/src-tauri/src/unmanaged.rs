//! Janelas X11 `override-redirect`: o gerenciador de janelas não as controla, então ficam por cima do
//! jogo em tela cheia sem regra nenhuma no desktop. Em troca, mover, redimensionar (drag.rs) e reerguer
//! são responsabilidade do app, e elas não recebem foco de teclado.

use crate::full_window::{is_shown, FULL_GUIDE};
use crate::map_window::MAP;
use crate::GUIDE;
use gtk::prelude::*;
use tauri::{AppHandle, Manager, WebviewWindow};

/// Chamar na thread principal, antes do primeiro `show`: o servidor X só considera o atributo ao mapear.
pub fn make_unmanaged(window: &WebviewWindow) -> tauri::Result<()> {
    let gtk_window = window.gtk_window()?;
    gtk_window.realize();
    let gdk_window = gtk_window
        .window()
        .ok_or_else(|| std::io::Error::other(format!("janela {} sem GdkWindow", window.label())))?;
    gdk_window.set_override_redirect(true);
    // Só desliga o redimensionamento pelas bordas do tao/Tauri, que vale para janelas sem decoração:
    // ele engole o clique a 5 px da borda (inclusive na alça) e pede o arraste ao gerenciador, que
    // ignora esta janela. Nenhuma decoração aparece, porque quem a desenharia é o gerenciador.
    gtk_window.set_decorated(true);
    Ok(())
}

/// Ordem de reerguer, de baixo para cima.
const STACK: [&str; 3] = [MAP, GUIDE, FULL_GUIDE];

/// Traz as janelas visíveis para a frente; o mapa primeiro, para ficar sob o overlay, e o guia completo
/// por último, para ficar sobre ele.
/// Não bloqueia: só agenda na thread principal.
pub fn raise_windows(app: &AppHandle) {
    let handle = app.clone();
    let result = app.run_on_main_thread(move || {
        for label in STACK {
            if label == FULL_GUIDE && !is_shown() {
                continue;
            }
            let window = handle.get_webview_window(label).and_then(|w| w.gtk_window().ok());
            if let Some(w) = window.and_then(|w| w.window()) {
                w.raise();
            }
        }
    });
    if let Err(e) = result {
        eprintln!("não foi possível reerguer as janelas: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_stays_below_the_guides() {
        assert_eq!(STACK, ["map", "guide", "full-guide"]);
    }
}
