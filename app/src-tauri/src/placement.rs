//! Onde cada janela deve estar, a partir do config e dos monitores atuais. O gerenciador de janelas não
//! traz de volta uma janela não gerenciada quando um monitor some, então o app confere ao mostrá-la.
//! Nada aqui grava o config: religado o monitor, a janela volta à posição salva.

use crate::config::WindowGeometry;
use crate::drag::{is_dragging, limits};
use crate::full_window::FULL_GUIDE;
use crate::geometry::{centered, for_opening, top_right, Rect};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

const MARGIN: f64 = 24.0;

/// Com x e y salvos, a geometria está em pixels físicos (ver drag.rs) e só é corrigida para ficar
/// alcançável. Sem eles, largura/altura são lógicas e a posição é a padrão no monitor principal: guia
/// completo no centro, overlay no canto superior direito. `None` se não houver monitor.
fn target(window: &WebviewWindow, g: &WindowGeometry) -> tauri::Result<Option<Rect>> {
    if let (Some(x), Some(y)) = (g.x, g.y) {
        let saved = Rect { x, y, width: g.width, height: g.height };
        return Ok(Some(for_opening(saved, &limits(window)?)));
    }
    let monitor = match window.primary_monitor()? {
        Some(m) => Some(m),
        None => window.available_monitors()?.into_iter().next(),
    };
    Ok(monitor.map(|m| {
        let px = |v: f64| (v * m.scale_factor()).round() as u32;
        let (pos, size) = (m.position(), m.size());
        let area = Rect { x: pos.x, y: pos.y, width: size.width, height: size.height };
        let (w, h) = (px(g.width as f64), px(g.height as f64));
        if window.label() == FULL_GUIDE { centered(w, h, area) } else { top_right(w, h, area, px(MARGIN)) }
    }))
}

pub fn place(window: &WebviewWindow, g: &WindowGeometry) -> tauri::Result<()> {
    let Some(r) = target(window, g)? else { return Ok(()) };
    window.set_size(PhysicalSize::new(r.width, r.height))?;
    window.set_position(PhysicalPosition::new(r.x, r.y))
}

/// Confere a posição de uma janela já criada, salvo no meio de um arraste. Não chamar de handler de atalho.
pub fn reposition(app: &AppHandle, label: &str) {
    if is_dragging(app, label) {
        return;
    }
    let Some(window) = app.get_webview_window(label) else { return };
    let geometry = {
        let core = crate::lock_core(app);
        if label == FULL_GUIDE { core.config.full_guide_window.clone() } else { core.config.guide.clone() }
    };
    if let Err(e) = place(&window, &geometry) {
        eprintln!("não foi possível conferir a posição da janela {label}: {e}");
    }
}
