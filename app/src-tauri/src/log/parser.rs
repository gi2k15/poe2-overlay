//! Parser das linhas do Client.txt.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum LogEvent {
    AreaGenerated { level: u32, area_id: String },
    Entered { area_name: String },
    LevelUp { character: String, class: String, level: u32 },
}

static AREA_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^[^\]]*\] Generating level (\d+) area "([^"]+)" with seed \d+$"#).unwrap());
static LEVEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\]]*\] : (\S+) \(([^)]+)\) is now level (\d+)$").unwrap());
static ENTERED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\]]*\] : You have entered (.+)\.$").unwrap());

/// Interpreta uma linha do Client.txt. Os padrões são ancorados no `]` que
/// fecha o cabeçalho, então linhas de chat (`#Fulano: ...`) não geram eventos.
pub fn parse_line(line: &str) -> Option<LogEvent> {
    let line = line.trim_end_matches('\r');
    if let Some(c) = AREA_RE.captures(line) {
        return Some(LogEvent::AreaGenerated { level: c[1].parse().ok()?, area_id: c[2].to_string() });
    }
    if let Some(c) = LEVEL_RE.captures(line) {
        return Some(LogEvent::LevelUp {
            character: c[1].to_string(),
            class: c[2].to_string(),
            level: c[3].parse().ok()?,
        });
    }
    // `Entered` não aparece no log da 1.0 desta máquina; o estado não depende dele.
    if let Some(c) = ENTERED_RE.captures(line) {
        return Some(LogEvent::Entered { area_name: c[1].to_string() });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = "2026/12/11 18:27:37 4580049 2caa05ff";

    #[test]
    fn area_generated() {
        assert_eq!(
            parse_line(r#"2026/12/11 18:27:37 4580049 2caa05ff [DEBUG Client 316] Generating level 1 area "G1_1" with seed 2189550375"#),
            Some(LogEvent::AreaGenerated { level: 1, area_id: "G1_1".into() })
        );
    }

    #[test]
    fn level_up() {
        assert_eq!(
            parse_line("2026/12/11 18:33:00 4903274 3ef23181 [INFO Client 316] : Fixture_Char (Sorceress) is now level 2"),
            Some(LogEvent::LevelUp { character: "Fixture_Char".into(), class: "Sorceress".into(), level: 2 })
        );
    }

    #[test]
    fn entered() {
        assert_eq!(
            parse_line(&format!("{P} [INFO Client 316] : You have entered Clearfell.")),
            Some(LogEvent::Entered { area_name: "Clearfell".into() })
        );
    }

    #[test]
    fn chat_cannot_spoof_events() {
        assert_eq!(parse_line(&format!("{P} [INFO Client 316] #Someone: Foo (Bar) is now level 5")), None);
        assert_eq!(
            parse_line(&format!(r#"{P} [INFO Client 316] #Someone: Generating level 9 area "G1_9" with seed 1"#)),
            None
        );
    }

    #[test]
    fn chat_with_bracket_cannot_spoof_events() {
        assert_eq!(parse_line(&format!("{P} [INFO Client 316] #Someone: ] : Foo (Bar) is now level 5")), None);
        assert_eq!(
            parse_line(&format!(r#"{P} [INFO Client 316] #Someone: ] Generating level 9 area "G1_9" with seed 1"#)),
            None
        );
        assert_eq!(parse_line(&format!("{P} [INFO Client 316] #Someone: ] : You have entered Foo.")), None);
    }

    #[test]
    fn trailing_cr_is_tolerated() {
        assert!(parse_line(&format!("{P} [DEBUG Client 316] Generating level 2 area \"G1_2\" with seed 7\r")).is_some());
    }

    #[test]
    fn synthetic_fixture_counts() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/client-synthetic.txt");
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("\r\n"));
        let (mut generated, mut level_ups, mut entered) = (0, 0, 0);
        for ev in text.split('\n').filter_map(parse_line) {
            match ev {
                LogEvent::AreaGenerated { .. } => generated += 1,
                LogEvent::LevelUp { .. } => level_ups += 1,
                LogEvent::Entered { .. } => entered += 1,
            }
        }
        assert_eq!((generated, level_ups, entered), (2, 1, 1));
    }
}
