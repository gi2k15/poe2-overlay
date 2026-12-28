//! Geometria das janelas não gerenciadas: mover, redimensionar e manter alcançável. Tudo em pixels físicos.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct Limits {
    /// Tamanho mínimo da janela.
    pub min: (u32, u32),
    /// Altura do topo da janela (por onde ela é arrastada) que fica sempre dentro de um monitor.
    pub header: u32,
    /// Largura mínima da janela que fica sempre dentro desse monitor.
    pub visible: u32,
    pub monitors: Vec<Rect>,
}

fn to_i32(v: i64) -> i32 {
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

fn add_size(size: u32, delta: i32, min: u32) -> u32 {
    size.saturating_add_signed(delta).max(min)
}

/// Menor deslocamento que deixa o topo da janela alcançável em algum monitor. Sem monitores, não mexe.
pub fn keep_reachable(r: Rect, l: &Limits) -> Rect {
    let (x, y, width) = (r.x as i64, r.y as i64, r.width as i64);
    let visible = (l.visible as i64).min(width);
    let nearest = l
        .monitors
        .iter()
        .map(|m| {
            let (left, top) = (m.x as i64, m.y as i64);
            let (right, bottom) = (left + m.width as i64, top + m.height as i64);
            // min/max em vez de clamp: num monitor minúsculo os limites se cruzam, e o clamp daria panic.
            let nx = x.min(right - visible).max(left - width + visible);
            let ny = y.min(bottom - l.header as i64).max(top);
            (nx, ny)
        })
        .min_by_key(|(nx, ny)| (nx - x).abs() + (ny - y).abs());
    match nearest {
        Some((nx, ny)) => Rect { x: to_i32(nx), y: to_i32(ny), ..r },
        None => r,
    }
}

pub fn moved(start: Rect, dx: i32, dy: i32, l: &Limits) -> Rect {
    keep_reachable(Rect { x: start.x.saturating_add(dx), y: start.y.saturating_add(dy), ..start }, l)
}

/// Redimensiona pelo canto inferior direito.
pub fn resized(start: Rect, dw: i32, dh: i32, l: &Limits) -> Rect {
    let width = add_size(start.width, dw, l.min.0);
    let height = add_size(start.height, dh, l.min.1);
    keep_reachable(Rect { width, height, ..start }, l)
}

/// Geometria salva, corrigida para abrir: tamanho mínimo, altura que cabe num monitor (senão a alça
/// ficaria fora da tela para sempre) e topo alcançável.
pub fn for_opening(saved: Rect, l: &Limits) -> Rect {
    let tallest = l.monitors.iter().map(|m| m.height).max().unwrap_or(u32::MAX);
    let width = saved.width.max(l.min.0);
    let height = saved.height.min(tallest).max(l.min.1);
    keep_reachable(Rect { width, height, ..saved }, l)
}

/// Centro do monitor, com o tamanho limitado ao dele.
pub fn centered(width: u32, height: u32, monitor: Rect) -> Rect {
    let (width, height) = (width.min(monitor.width), height.min(monitor.height));
    let x = monitor.x as i64 + (monitor.width - width) as i64 / 2;
    let y = monitor.y as i64 + (monitor.height - height) as i64 / 2;
    Rect { x: to_i32(x), y: to_i32(y), width, height }
}

/// Canto superior direito do monitor.
pub fn top_right(width: u32, height: u32, monitor: Rect, margin: u32) -> Rect {
    let x = monitor.x as i64 + monitor.width as i64 - width as i64 - margin as i64;
    Rect { x: to_i32(x), y: to_i32(monitor.y as i64 + margin as i64), width, height }
}

/// Ao lado de `anchor`, no monitor que contém o centro dele (senão, no primeiro): à esquerda, senão à
/// direita, senão na borda esquerda do monitor. Na altura do `anchor`, limitada para a janela caber.
pub fn beside(width: u32, height: u32, anchor: Rect, monitors: &[Rect], margin: u32) -> Rect {
    let (x, y) = (anchor.x as i64, anchor.y as i64);
    let (w, h, gap) = (width as i64, height as i64, margin as i64);
    let (on_left, on_right) = (x - gap - w, x + anchor.width as i64 + gap);
    let (cx, cy) = (x + anchor.width as i64 / 2, y + anchor.height as i64 / 2);
    let monitor = monitors
        .iter()
        .find(|m| {
            let (left, top) = (m.x as i64, m.y as i64);
            (left..left + m.width as i64).contains(&cx) && (top..top + m.height as i64).contains(&cy)
        })
        .or_else(|| monitors.first());
    let Some(m) = monitor else { return Rect { x: to_i32(on_left), y: anchor.y, width, height } };
    let (left, top) = (m.x as i64, m.y as i64);
    let (right, bottom) = (left + m.width as i64, top + m.height as i64);
    let nx = [on_left, on_right].into_iter().find(|&nx| nx >= left && nx + w <= right).unwrap_or(left);
    // min/max em vez de clamp, como em `keep_reachable`.
    let ny = y.min(bottom - h).max(top);
    Rect { x: to_i32(nx), y: to_i32(ny), width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: i32, y: i32, width: u32, height: u32) -> Rect { Rect { x, y, width, height } }
    fn l() -> Limits {
        Limits { min: (280, 200), header: 40, visible: 120, monitors: vec![r(0, 0, 1920, 1080), r(1920, 0, 2560, 1440)] }
    }
    fn only_a() -> Limits { Limits { monitors: vec![r(0, 0, 1920, 1080)], ..l() } }

    #[test] fn free_move_and_between_monitors() {
        assert_eq!(moved(r(100, 100, 380, 520), 50, -20, &l()), r(150, 80, 380, 520));
        assert_eq!(moved(r(1700, 100, 380, 520), 100, 0, &l()), r(1800, 100, 380, 520));
    }
    #[test] fn header_stays_reachable() {
        assert_eq!(moved(r(100, 100, 380, 520), 0, -500, &l()).y, 0);
        assert_eq!(moved(r(100, 100, 380, 520), -5000, 0, &l()).x, 120 - 380);
        assert_eq!(moved(r(2000, 100, 380, 520), 9000, 0, &l()).x, 4480 - 120);
        assert_eq!(moved(r(2000, 100, 380, 520), 0, 9000, &l()).y, 1440 - 40);
    }
    #[test] fn resize_respects_min_and_origin() {
        assert_eq!(resized(r(100, 100, 380, 520), 50, 30, &l()), r(100, 100, 430, 550));
        assert_eq!(resized(r(100, 100, 380, 520), -900, -900, &l()), r(100, 100, 280, 200));
        // Com parte fora à esquerda, encolher não pode esconder o cabeçalho.
        assert_eq!(resized(r(-250, 100, 380, 520), -100, 0, &l()), r(-160, 100, 280, 520));
    }
    #[test] fn opening() {
        assert_eq!(for_opening(r(2000, 50, 380, 520), &l()), r(2000, 50, 380, 520));
        assert_eq!(for_opening(r(2000, 50, 380, 520), &only_a()), r(1800, 50, 380, 520));
        assert_eq!(for_opening(r(10, 10, 5, 5), &l()), r(10, 10, 280, 200));
        assert_eq!(for_opening(r(10, 10, 380, 3000), &l()).height, 1440);
    }
    #[test] fn extremes_do_not_panic() {
        let none = Limits { monitors: vec![], ..l() };
        assert_eq!(keep_reachable(r(5, 5, 380, 520), &none), r(5, 5, 380, 520));
        keep_reachable(r(i32::MAX, i32::MIN, u32::MAX, 1), &l());
        moved(r(i32::MAX, 0, 380, 520), i32::MAX, i32::MIN, &l());
    }
    #[test] fn top_right_corner() {
        assert_eq!(top_right(380, 520, r(1920, 0, 2560, 1440), 24), r(4076, 24, 380, 520));
    }
    #[test] fn beside_the_guide() {
        let a = [r(0, 0, 1920, 1080)];
        let at = |guide, monitors: &[Rect]| beside(420, 380, guide, monitors, 24);
        assert_eq!(at(r(1516, 24, 380, 520), &a), r(1072, 24, 420, 380));
        // Não cabe à esquerda: vai à direita.
        assert_eq!(at(r(0, 24, 380, 520), &a), r(404, 24, 420, 380));
        // Não cabe de nenhum lado: borda esquerda do monitor.
        assert_eq!(at(r(396, 24, 380, 520), &[r(0, 0, 800, 600)]), r(0, 24, 420, 380));
        assert_eq!(at(r(1516, 900, 380, 520), &a).y, 700);
        // Fica no monitor do guia.
        let two = [r(0, 0, 1920, 1080), r(1920, 0, 2560, 1440)];
        assert_eq!(at(r(1930, 24, 380, 520), &two).x, 2334);
    }
    #[test] fn beside_without_monitors_does_not_panic() {
        beside(420, 380, r(1516, 24, 380, 520), &[], 24);
        beside(u32::MAX, u32::MAX, r(i32::MIN, i32::MAX, u32::MAX, u32::MAX), &[], u32::MAX);
    }
    #[test] fn centered_fits() {
        assert_eq!(centered(760, 860, r(1920, 0, 2560, 1440)), r(2820, 290, 760, 860));
        assert_eq!(centered(760, 860, r(0, 0, 1366, 768)), r(303, 0, 760, 768));
    }
}
