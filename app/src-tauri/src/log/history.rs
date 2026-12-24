//! O que o log já escrito diz sobre o presente, para quem abre o app com o jogo em andamento.

use super::parser::{parse_line, LogEvent};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogHistory {
    /// O jogador está dentro do mundo, e não nas telas iniciais.
    pub in_world: bool,
    /// Último personagem que subiu de nível: é a única linha que traz o nome.
    pub last_level_up: Option<(String, u32)>,
}

impl LogHistory {
    pub fn observe(&mut self, line: &str) {
        match parse_line(line) {
            Some(LogEvent::AreaGenerated { .. }) => self.in_world = true,
            Some(LogEvent::LeftWorld) => self.in_world = false,
            Some(LogEvent::LevelUp { character, level, .. }) => self.last_level_up = Some((character, level)),
            Some(LogEvent::Entered { .. }) | None => {}
        }
    }
}
