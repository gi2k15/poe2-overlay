//! Estado da janela de mapa: a zona atual e o layout escolhido.

use crate::layouts::LayoutImage;
use crate::route::Areas;

#[derive(Default)]
pub struct MapState {
    /// `None` na cidade, no hideout ou antes da primeira zona.
    current: Option<String>,
    /// Área e seed da última instância; a escolha do layout vale para ela, mesmo passando pela cidade.
    instance: Option<(String, String)>,
    index: usize,
}

impl MapState {
    pub fn enter(&mut self, area_id: &str, seed: &str, areas: &Areas) {
        if areas.is_town_or_hideout(area_id) {
            self.clear();
            return;
        }
        let instance = Some((area_id.to_string(), seed.to_string()));
        if self.instance != instance {
            self.instance = instance;
            self.reset();
        }
        self.current = Some(area_id.to_string());
    }

    /// Esquece só a área atual.
    pub fn clear(&mut self) {
        self.current = None;
    }

    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// Área da última instância.
    pub fn remembered(&self) -> Option<&str> {
        self.instance.as_ref().map(|(area, _)| area.as_str())
    }

    /// Sempre menor que `count`; 0 quando não há imagens.
    pub fn index(&self, count: usize) -> usize {
        self.index.checked_rem(count).unwrap_or(0)
    }

    pub fn advance(&mut self, count: usize) {
        if count > 0 {
            self.index = (self.index(count) + 1) % count;
        }
    }

    pub fn reset(&mut self) {
        self.index = 0;
    }
}

/// Imagens a carregar: a exibida e a pré-busca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRequest {
    /// Se houver, é `urls[0]`.
    pub show: Option<String>,
    pub urls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapView {
    pub visible: bool,
    pub edit_mode: bool,
    pub opacity: f64,
    pub index: usize,
    pub count: usize,
    pub hotkey: String,
    pub image: Option<LayoutImage>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_never_overflows() {
        let mut m = MapState::default();
        m.advance(2);
        assert_eq!(m.index(2), 1);
        assert_eq!(m.index(1), 0);
        assert_eq!(m.index(0), 0);
        m.advance(0);
        assert_eq!(m.index(2), 1);
    }
}
