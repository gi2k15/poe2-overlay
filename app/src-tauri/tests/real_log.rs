//! Valida o parser e o núcleo com um trecho anonimizado do Client.txt real da 1.0.

use poe2_overlay_lib::config::Config;
use poe2_overlay_lib::core::AppCore;
use poe2_overlay_lib::log::parser::{parse_line, LogEvent};
use poe2_overlay_lib::route::load_embedded;
use poe2_overlay_lib::state::Progress;

const FIXTURE: &str = include_str!("fixtures/client-1.0-real.txt");

fn lines() -> impl Iterator<Item = &'static str> {
    FIXTURE.split('\n').map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty())
}

#[test]
fn every_generating_line_parses() {
    let mut n = 0;
    for line in lines().filter(|l| l.contains("Generating level")) {
        assert!(matches!(parse_line(line), Some(LogEvent::AreaGenerated { .. })), "não virou AreaGenerated: {line}");
        n += 1;
    }
    assert!(n > 0, "a fixture não tem linhas Generating level");
}

#[test]
fn every_level_line_parses() {
    let mut n = 0;
    for line in lines().filter(|l| l.contains("] : ") && l.contains("is now level")) {
        assert!(matches!(parse_line(line), Some(LogEvent::LevelUp { .. })), "não virou LevelUp: {line}");
        n += 1;
    }
    assert!(n > 0, "a fixture não tem linhas de nível");
}

#[test]
fn replay_through_core_does_not_panic() {
    let (route, areas) = load_embedded();
    let mut core = AppCore::new(route, areas, Progress::default(), Config::default(), true);
    let mut with_effects = 0;
    for line in lines() {
        if !core.on_log_line(line).is_empty() {
            with_effects += 1;
        }
    }
    // O núcleo precisa ter sido alimentado de fato, não só ter evitado o pânico.
    assert!(with_effects > 0, "nenhuma linha gerou efeitos");
    assert!(core.tracker.cursor().visit < core.route.visits().len());
}

#[test]
fn towns_seen_in_real_log() {
    let (_, areas) = load_embedded();
    let mut towns = 0;
    for line in lines() {
        if let Some(LogEvent::AreaGenerated { area_id, .. }) = parse_line(line) {
            if area_id.ends_with("_town") || area_id.starts_with("Hideout") {
                assert!(areas.is_town_or_hideout(&area_id), "não é cidade/hideout: {area_id}");
                towns += 1;
            }
        }
    }
    assert!(towns > 0, "a fixture não tem cidades");

    // Lado negativo: áreas de endgame não são cidade nem hideout.
    let mut others = 0;
    for line in lines() {
        if let Some(LogEvent::AreaGenerated { area_id, .. }) = parse_line(line) {
            if ["Abyss_", "Conquerors_", "Sanctum_"].iter().any(|p| area_id.starts_with(p)) {
                assert!(!areas.is_town_or_hideout(&area_id), "não deveria ser cidade/hideout: {area_id}");
                others += 1;
            }
        }
    }
    assert!(others > 0, "a fixture não tem ids Abyss_/Conquerors_/Sanctum_");
}

#[test]
fn noise_lines_do_not_parse() {
    let mut n = 0;
    for line in lines().filter(|l| l.contains("Items identified") || l.contains("has been slain")) {
        assert_eq!(parse_line(line), None, "ruído virou evento: {line}");
        n += 1;
    }
    assert!(n > 0, "a fixture não tem linhas de ruído");
}
