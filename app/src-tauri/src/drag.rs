//! Mover e redimensionar as janelas pelo próprio app: sem gerenciador de janelas, `startDragging` não funciona.
//! O front envia o deslocamento desde o início do arraste; aqui se calcula, aplica e grava a geometria.

use crate::full_window::FULL_GUIDE;
use crate::geometry::{moved, resized, Limits, Rect};
use crate::map_window::MAP;
use crate::GUIDE;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// Tamanhos mínimos lógicos.
pub const GUIDE_MIN: (f64, f64) = (280.0, 200.0);
pub const FULL_GUIDE_MIN: (f64, f64) = (420.0, 320.0);
pub const MAP_MIN: (f64, f64) = (240.0, 220.0);
/// Parte do topo da janela (lógica) que nunca sai de vista.
const HEADER: f64 = 40.0;
const VISIBLE: f64 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DragKind {
    Move,
    Resize,
}

#[derive(Debug)]
struct ActiveDrag {
    label: String,
    kind: DragKind,
    start: Rect,
    scale: f64,
    limits: Limits,
    /// Última geometria aplicada; é a que se grava.
    last: Option<Rect>,
}

impl ActiveDrag {
    /// `dx` e `dy` em pixels CSS, desde o início do arraste.
    fn apply(&mut self, dx: f64, dy: f64) -> Rect {
        let (dx, dy) = ((dx * self.scale).round() as i32, (dy * self.scale).round() as i32);
        let rect = match self.kind {
            DragKind::Move => moved(self.start, dx, dy, &self.limits),
            DragKind::Resize => resized(self.start, dx, dy, &self.limits),
        };
        // Um clique sem movimento não conta: gravaria a posição corrigida ao abrir por cima da salva.
        if self.last.is_some() || (dx, dy) != (0, 0) {
            self.last = Some(rect);
        }
        rect
    }
}

/// Encerra o arraste, se for o da janela `label`.
fn take(slot: &mut Option<ActiveDrag>, label: &str) -> Option<ActiveDrag> {
    slot.take_if(|d| d.label == label)
}

/// Arraste em andamento. O lock nunca é mantido ao chamar a janela ou `run_effects`.
#[derive(Default)]
pub struct WindowDrag(Mutex<Option<ActiveDrag>>);

fn lock(app: &AppHandle) -> MutexGuard<'_, Option<ActiveDrag>> {
    app.state::<WindowDrag>().inner().0.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_dragging(app: &AppHandle, label: &str) -> bool {
    lock(app).as_ref().is_some_and(|d| d.label == label)
}

pub fn min_size(label: &str) -> (f64, f64) {
    match label {
        FULL_GUIDE => FULL_GUIDE_MIN,
        MAP => MAP_MIN,
        _ => GUIDE_MIN,
    }
}

pub fn limits(window: &WebviewWindow) -> tauri::Result<Limits> {
    let scale = window.scale_factor()?;
    let px = |v: f64| (v * scale).round() as u32;
    let min = min_size(window.label());
    let monitors = window
        .available_monitors()?
        .iter()
        .map(|m| Rect { x: m.position().x, y: m.position().y, width: m.size().width, height: m.size().height })
        .collect();
    Ok(Limits { min: (px(min.0), px(min.1)), header: px(HEADER), visible: px(VISIBLE), monitors })
}

fn begin(window: &WebviewWindow, kind: DragKind) -> tauri::Result<()> {
    let app = window.app_handle();
    // O Esc pode ter saído da edição entre o clique e este comando.
    if matches!(window.label(), GUIDE | MAP) && !crate::lock_core(app).edit_mode {
        return Ok(());
    }
    let (pos, size) = (window.outer_position()?, window.inner_size()?);
    let drag = ActiveDrag {
        label: window.label().to_string(),
        kind,
        start: Rect { x: pos.x, y: pos.y, width: size.width, height: size.height },
        scale: window.scale_factor()?,
        limits: limits(window)?,
        last: None,
    };
    *lock(app) = Some(drag);
    Ok(())
}

/// Sem arraste em andamento nesta janela (Esc ou F11 no meio), não faz nada.
fn update(window: &WebviewWindow, dx: f64, dy: f64) -> tauri::Result<()> {
    let next = {
        let mut slot = lock(window.app_handle());
        slot.as_mut().filter(|d| d.label == window.label()).map(|d| (d.kind, d.apply(dx, dy)))
    };
    let Some((kind, r)) = next else { return Ok(()) };
    if kind == DragKind::Resize {
        window.set_size(PhysicalSize::new(r.width, r.height))?;
    }
    window.set_position(PhysicalPosition::new(r.x, r.y))
}

/// Encerra o arraste da janela `label` e grava a geometria. É o único caminho de gravação: sem arraste,
/// a posição corrigida ao abrir (monitor desligado, por exemplo) não substitui a salva.
/// Não chamar de handler de atalho.
pub fn finish_drag(app: &AppHandle, label: &str) {
    let Some(r) = take(&mut lock(app), label).and_then(|d| d.last) else { return };
    let effects = {
        let mut core = crate::lock_core(app);
        match label {
            FULL_GUIDE => core.set_full_guide_geometry(r.x, r.y, r.width, r.height),
            MAP => core.set_map_geometry(r.x, r.y, r.width, r.height),
            _ => core.set_guide_geometry(r.x, r.y, r.width, r.height),
        }
    };
    crate::run_effects(app, effects);
}

#[tauri::command]
pub fn drag_begin(window: WebviewWindow, kind: DragKind) -> Result<(), String> {
    begin(&window, kind).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn drag_update(window: WebviewWindow, dx: f64, dy: f64) -> Result<(), String> {
    update(&window, dx, dy).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn drag_end(window: WebviewWindow, dx: f64, dy: f64) -> Result<(), String> {
    let result = update(&window, dx, dy).map_err(|e| e.to_string());
    finish_drag(window.app_handle(), window.label());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Rect = Rect { x: 100, y: 100, width: 380, height: 520 };

    fn drag(kind: DragKind, scale: f64) -> ActiveDrag {
        let monitors = vec![Rect { x: 0, y: 0, width: 1920, height: 1080 }];
        let limits = Limits { min: (280, 200), header: 40, visible: 120, monitors };
        ActiveDrag { label: "guide".into(), kind, start: START, scale, limits, last: None }
    }

    #[test] fn css_delta_uses_scale() {
        let mut d = drag(DragKind::Move, 2.0);
        let want = Rect { x: 120, y: 110, ..START };
        assert_eq!(d.apply(10.0, 5.0), want);
        assert_eq!(d.last, Some(want));
    }
    #[test] fn delta_is_from_start() {
        let mut d = drag(DragKind::Move, 1.0);
        d.apply(10.0, 0.0);
        assert_eq!(d.apply(20.0, 0.0).x, 120);
    }
    #[test] fn resize_changes_size_only() {
        let mut d = drag(DragKind::Resize, 1.0);
        assert_eq!(d.apply(20.0, -20.0), Rect { width: 400, height: 500, ..START });
    }
    #[test] fn take_only_same_window() {
        let mut slot = Some(drag(DragKind::Move, 1.0));
        let want = slot.as_mut().unwrap().apply(10.0, 0.0);
        assert!(take(&mut slot, "full-guide").is_none());
        assert!(slot.is_some());
        assert_eq!(take(&mut slot, "guide").unwrap().last, Some(want));
        assert!(slot.is_none());
    }
    #[test] fn min_size_by_window() {
        assert_eq!(min_size("guide"), (280.0, 200.0));
        assert_eq!(min_size("full-guide"), (420.0, 320.0));
        assert_eq!(min_size("map"), (240.0, 220.0));
    }
    #[test] fn take_ignores_other_window_during_map_drag() {
        let mut slot = Some(ActiveDrag { label: "map".into(), ..drag(DragKind::Move, 1.0) });
        assert!(take(&mut slot, "guide").is_none());
        assert!(take(&mut slot, "map").is_some());
    }
    /// O clique simples manda `end(0, 0)`: não pode gravar a posição corrigida ao abrir por cima da salva.
    #[test] fn click_without_movement_saves_nothing() {
        let mut slot = Some(drag(DragKind::Move, 1.0));
        assert_eq!(slot.as_mut().unwrap().apply(0.0, 0.0), START);
        assert_eq!(take(&mut slot, "guide").unwrap().last, None);
    }
    #[test] fn returning_to_start_after_moving_is_saved() {
        let mut d = drag(DragKind::Move, 1.0);
        d.apply(10.0, 0.0);
        d.apply(0.0, 0.0);
        assert_eq!(d.last, Some(START));
    }
}
