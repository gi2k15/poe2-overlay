//! Parser das linhas do Client.txt.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum LogEvent {
    /// A seed só é comparada, nunca calculada: como texto, um número enorme não perde a zona.
    AreaGenerated { level: u32, area_id: String, seed: String },
    Entered { area_name: String },
    LevelUp { character: String, class: String, level: u32 },
    /// Saiu do mundo: login, seleção de personagem, queda de conexão, jogo abrindo ou fechando.
    LeftWorld,
    /// Troca da cena (música e ambiente); ver `World` para o que ela diz sobre o menu principal.
    Scene(Scene),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// `(null)`
    Cleared,
    /// `(unknown)`: menu principal ou loja.
    Unknown,
    Named,
}

static AREA_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^[^\]]*\] Generating level (\d+) area "([^"]+)" with seed (\d+)$"#).unwrap());
static LEVEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\]]*\] : (\S+) \(([^)]+)\) is now level (\d+)$").unwrap());
/// Voltar à seleção de personagem reconecta ao servidor de login; trocar de zona, não.
static LEFT_WORLD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:[\d/]+ [\d:]+ \*+ LOG FILE OPENING \*+|[^\]]*\] (?:Async connecting to \S*login\S*|Abnormal disconnect: .*|Closing game gracefully))$",
    )
    .unwrap()
});
static SCENE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\]]*\] \[SCENE\] Set Source \[(.+)\]$").unwrap());
static ENTERED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\]]*\] : You have entered (.+)\.$").unwrap());

/// Interpreta uma linha do Client.txt. Os padrões são ancorados no `]` que
/// fecha o cabeçalho, então linhas de chat (`#Fulano: ...`) não geram eventos.
pub fn parse_line(line: &str) -> Option<LogEvent> {
    let line = line.trim_end_matches('\r');
    if let Some(c) = AREA_RE.captures(line) {
        return Some(LogEvent::AreaGenerated { level: c[1].parse().ok()?, area_id: c[2].to_string(), seed: c[3].to_string() });
    }
    if let Some(c) = LEVEL_RE.captures(line) {
        return Some(LogEvent::LevelUp {
            character: c[1].to_string(),
            class: c[2].to_string(),
            level: c[3].parse().ok()?,
        });
    }
    if LEFT_WORLD_RE.is_match(line) {
        return Some(LogEvent::LeftWorld);
    }
    if let Some(c) = SCENE_RE.captures(line) {
        return Some(LogEvent::Scene(match &c[1] {
            "(null)" => Scene::Cleared,
            "(unknown)" => Scene::Unknown,
            _ => Scene::Named,
        }));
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
            Some(LogEvent::AreaGenerated { level: 1, area_id: "G1_1".into(), seed: "2189550375".into() })
        );
    }

    #[test]
    fn huge_seed_is_still_an_area() {
        for seed in ["99999999999999999999999", "007"] {
            let line = format!(r#"{P} [DEBUG Client 316] Generating level 3 area "G1_2" with seed {seed}"#);
            assert_eq!(
                parse_line(&line),
                Some(LogEvent::AreaGenerated { level: 3, area_id: "G1_2".into(), seed: seed.into() })
            );
        }
    }

    #[test]
    fn level_up() {
        assert_eq!(
            parse_line("2026/12/11 18:33:00 4903274 3ef23181 [INFO Client 316] : Fixture_Char (Sorceress) is now level 2"),
            Some(LogEvent::LevelUp { character: "Fixture_Char".into(), class: "Sorceress".into(), level: 2 })
        );
    }

    #[test]
    fn leaving_the_world() {
        for line in [
            "2026/12/24 09:27:44 ***** LOG FILE OPENING *****".to_string(),
            format!("{P} [INFO Client 316] Async connecting to sao.login.pathofexile2.com:21271"),
            format!("{P} [INFO Client 316] Abnormal disconnect: An unexpected disconnection occurred."),
            format!("{P} [INFO Client 316] Closing game gracefully"),
        ] {
            assert_eq!(parse_line(&line), Some(LogEvent::LeftWorld), "{line}");
        }
    }

    #[test]
    fn scene_changes() {
        for (name, scene) in [("(null)", Scene::Cleared), ("(unknown)", Scene::Unknown), ("Act 3", Scene::Named)] {
            let line = format!("{P} [INFO Client 316] [SCENE] Set Source [{name}]");
            assert_eq!(parse_line(&line), Some(LogEvent::Scene(scene)));
        }
    }

    #[test]
    fn changing_zone_or_chatting_is_not_leaving_the_world() {
        for text in [
            "Connecting to instance server at 185.50.106.41:21360 ",
            "Got Instance Details from login server",
            "#Fulano: Closing game gracefully",
            "@From Fulano: Async connecting to x.login.y:1",
        ] {
            assert_eq!(parse_line(&format!("{P} [INFO Client 316] {text}")), None, "{text}");
        }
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
                LogEvent::LeftWorld | LogEvent::Scene(_) => panic!("a fixture não tem este evento"),
            }
        }
        assert_eq!((generated, level_ups, entered), (2, 1, 1));
    }
}
