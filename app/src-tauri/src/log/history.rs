//! O que o log já escrito diz sobre o presente, para quem abre o app com o jogo em andamento.

use super::parser::{parse_line, LogEvent};
use super::world::World;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogHistory {
    pub world: World,
    /// Último personagem que subiu de nível: é a única linha que traz o nome.
    pub last_level_up: Option<(String, u32)>,
    /// Id e seed da última área gerada, inclusive cidade.
    pub last_area: Option<(String, String)>,
}

impl LogHistory {
    pub fn observe(&mut self, line: &str) {
        let Some(ev) = parse_line(line) else { return };
        self.world.observe(&ev);
        match ev {
            LogEvent::LevelUp { character, level, .. } => self.last_level_up = Some((character, level)),
            LogEvent::AreaGenerated { area_id, seed, .. } => {
                // The Riverbank só é gerada em jogo novo: o último level up é de outro personagem.
                if area_id == "G1_1" {
                    self.last_level_up = None;
                }
                self.last_area = Some((area_id, seed));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_game_forgets_the_previous_level_up() {
        let mut h = LogHistory::default();
        h.observe("2026/12/24 09:42:54 1 775ae813 [INFO Client 320] : Velho (Ranger) is now level 37");
        h.observe("2026/12/24 10:34:42 2 775ae813 [DEBUG Client 320] Generating level 1 area \"G1_1\" with seed 7");
        assert_eq!(h.last_level_up, None);
    }

    #[test]
    fn remembers_the_last_area() {
        let mut h = LogHistory::default();
        assert_eq!(h.last_area, None);
        h.observe("2026/12/24 10:00:00 1 775ae813 [DEBUG Client 320] Generating level 2 area \"G1_2\" with seed 1");
        h.observe("2026/12/24 10:05:00 2 775ae813 [DEBUG Client 320] Generating level 15 area \"G1_town\" with seed 5");
        let town = Some(("G1_town".to_string(), "5".to_string()));
        assert_eq!(h.last_area, town);
        h.observe("2026/12/24 10:06:00 3 775ae813 [INFO Client 320] Async connecting to x.login.y:1");
        assert_eq!(h.last_area, town);
    }
}
