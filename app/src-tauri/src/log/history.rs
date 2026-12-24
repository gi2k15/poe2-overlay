//! O que o log já escrito diz sobre o presente, para quem abre o app com o jogo em andamento.

use super::parser::{parse_line, LogEvent};
use super::world::World;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogHistory {
    pub world: World,
    /// Último personagem que subiu de nível: é a única linha que traz o nome.
    pub last_level_up: Option<(String, u32)>,
}

impl LogHistory {
    pub fn observe(&mut self, line: &str) {
        let Some(ev) = parse_line(line) else { return };
        self.world.observe(&ev);
        if let LogEvent::LevelUp { character, level, .. } = ev {
            self.last_level_up = Some((character, level));
        }
    }
}
