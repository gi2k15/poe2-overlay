//! Se o jogador está dentro do mundo ou nas telas iniciais (menu, login, seleção de personagem).

use super::parser::{LogEvent, Scene};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct World {
    inside: bool,
    /// A última cena registrada foi `(null)`.
    scene_cleared: bool,
}

impl World {
    pub fn inside(&self) -> bool {
        self.inside
    }

    /// Entrar é gerar uma área. Sair é reconectar ao login (seleção de personagem) ou, no menu
    /// principal, ir da cena `(null)` direto para `(unknown)`. A loja também mostra `(unknown)`, mas
    /// vinda de uma cena com nome (medido no log real: 3 saídas ao menu e 19 aberturas da loja).
    pub fn observe(&mut self, ev: &LogEvent) {
        match ev {
            LogEvent::AreaGenerated { .. } => self.inside = true,
            LogEvent::LeftWorld => self.inside = false,
            LogEvent::Scene(scene) => {
                if *scene == Scene::Unknown && self.scene_cleared {
                    self.inside = false;
                }
                self.scene_cleared = *scene == Scene::Cleared;
            }
            LogEvent::LevelUp { .. } | LogEvent::Entered { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::parse_line;

    /// Linhas reais: cada caso é a ordem em que o jogo as escreveu.
    fn inside(texts: &[&str]) -> bool {
        let mut w = World::default();
        for t in texts {
            if let Some(ev) = parse_line(&format!("2026/12/24 09:42:54 1 775ae813 [INFO Client 320] {t}")) {
                w.observe(&ev);
            }
        }
        w.inside()
    }
    const GEN: &str = "Generating level 33 area \"G3_1\" with seed 265832755";
    const NULL: &str = "[SCENE] Set Source [(null)]";
    const UNKNOWN: &str = "[SCENE] Set Source [(unknown)]";
    const NAMED: &str = "[SCENE] Set Source [Sandswept Marsh]";
    const SITE: &str = "[EShop Request] Attempting to request site settings";

    #[test] fn starts_outside() { assert!(!inside(&[])); assert!(!inside(&[UNKNOWN])); }
    #[test] fn entering_and_changing_zone() {
        assert!(inside(&[GEN, NULL, NAMED]));
        assert!(inside(&[GEN, NULL, NAMED, GEN, NULL, NAMED]));
    }
    #[test] fn exit_to_main_menu() { assert!(!inside(&[GEN, NULL, NAMED, NULL, SITE, UNKNOWN])); }
    #[test] fn in_game_shop_is_not_the_menu() {
        assert!(inside(&[GEN, NULL, NAMED, SITE, UNKNOWN]));
        assert!(inside(&[GEN, NULL, NAMED, SITE, UNKNOWN, NAMED, NULL, NAMED]));
    }
    #[test] fn character_selection_reconnects_to_login() {
        assert!(!inside(&[GEN, NULL, NAMED, "Async connecting to sao.login.pathofexile2.com:21271"]));
    }
    #[test] fn coming_back_from_the_menu() {
        assert!(inside(&[GEN, NULL, NAMED, NULL, SITE, UNKNOWN, NULL, GEN, NAMED]));
    }
}
