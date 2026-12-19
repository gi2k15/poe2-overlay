use crate::log::parser::LogEvent;
use crate::route::{Areas, Route, Step, Visit};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Posição global na rota: índice da visita e do passo dentro dela.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cursor {
    pub visit: usize,
    pub step: usize,
}

/// Zona onde o personagem está, independente do índice na rota.
/// `occurrence` (0-based) conta as visitas anteriores com o mesmo `area_id` principal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub area_id: String,
    pub occurrence: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CharProgress {
    pub cursor: Cursor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    pub level: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    pub version: u32,
    pub last_character: Option<String>,
    pub characters: BTreeMap<String, CharProgress>,
}

impl Default for Progress {
    fn default() -> Self {
        Progress { version: 1, last_character: None, characters: BTreeMap::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    pub text: String,
    pub optional: bool,
    pub reward: Option<String>,
}

impl From<&Step> for StepView {
    fn from(s: &Step) -> Self {
        StepView { text: s.text.clone(), optional: s.optional, reward: s.reward.clone() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideView {
    pub zone_name: String,
    pub act: u8,
    pub step_index: usize,
    pub step_count: usize,
    pub area_level: Option<u32>,
    pub char_level: Option<u32>,
    pub character: Option<String>,
    pub characters: Vec<String>,
    pub off_route: Option<String>,
    pub steps: Vec<StepView>,
    pub tips: Vec<String>,
    pub sources_label: String,
    pub hotkey_hint: String,
    pub notice: Option<String>,
}

pub struct Tracker {
    progress: Progress,
    /// Nome do personagem atual; "" é o personagem anônimo.
    current: String,
    area_level: Option<u32>,
    off_route: Option<String>,
}

impl Tracker {
    pub fn new(mut progress: Progress, route: &Route) -> Tracker {
        let current = progress.last_character.clone().unwrap_or_default();
        progress.characters.entry(current.clone()).or_default();
        // Rota pode ter mudado: com âncora, segue a zona; sem, só ajusta ao tamanho.
        let visits = route.visits();
        for ch in progress.characters.values_mut() {
            match &ch.anchor {
                Some(anchor) => {
                    ch.cursor = reanchor(ch.cursor, anchor, &visits);
                    ch.anchor = anchor_at(&visits, ch.cursor.visit);
                }
                None => ch.cursor = clamp_cursor(ch.cursor, &visits),
            }
        }
        Tracker { progress, current, area_level: None, off_route: None }
    }

    fn cur(&self) -> &CharProgress {
        &self.progress.characters[&self.current]
    }

    /// Grava o cursor e a âncora correspondente no personagem atual.
    fn move_cursor(&mut self, cursor: Cursor, visits: &[(u8, &Visit)]) {
        let anchor = anchor_at(visits, cursor.visit);
        let ch = self.cur_mut();
        ch.cursor = cursor;
        ch.anchor = anchor;
    }

    fn cur_mut(&mut self) -> &mut CharProgress {
        self.progress.characters.entry(self.current.clone()).or_default()
    }

    pub fn apply(&mut self, ev: &LogEvent, route: &Route, areas: &Areas) -> bool {
        match ev {
            LogEvent::AreaGenerated { level, area_id } => {
                if areas.is_town_or_hideout(area_id) {
                    return self.off_route.take().is_some();
                }
                let before = (self.cursor(), self.off_route.clone(), self.area_level);
                let from = self.cursor().visit;
                let visits = route.visits();
                let found = visits
                    .iter()
                    .enumerate()
                    .skip(from)
                    .find(|(_, (_, v))| v.matches(area_id))
                    .map(|(i, _)| i);
                match found {
                    Some(i) => {
                        if i > from {
                            self.move_cursor(Cursor { visit: i, step: 0 }, &visits);
                        }
                        self.off_route = None;
                    }
                    None => {
                        let name = areas.get(area_id).map_or(area_id.clone(), |a| a.name.clone());
                        self.off_route = Some(name);
                    }
                }
                self.area_level = Some(*level);
                before != (self.cursor(), self.off_route.clone(), self.area_level)
            }
            LogEvent::LevelUp { character, level, .. } => {
                if *character == self.current {
                    let ch = self.cur_mut();
                    let changed = ch.level != Some(*level);
                    ch.level = Some(*level);
                    return changed;
                }
                // Primeiro uso: o progresso anônimo passa a pertencer ao personagem.
                let anon = if self.current.is_empty() { self.progress.characters.remove("") } else { None };
                if let Some(anon) = anon {
                    self.progress.characters.entry(character.clone()).or_insert(anon);
                }
                self.current = character.clone();
                self.cur_mut().level = Some(*level);
                self.progress.last_character = Some(character.clone());
                true
            }
            LogEvent::Entered { .. } => false,
        }
    }

    pub fn step_next(&mut self, route: &Route) -> bool {
        let visits = route.visits();
        let cursor = self.cursor();
        let Some((_, v)) = visits.get(cursor.visit) else { return false };
        if cursor.step + 1 < v.steps.len() {
            self.move_cursor(Cursor { visit: cursor.visit, step: cursor.step + 1 }, &visits);
            true
        } else {
            false
        }
    }

    pub fn step_prev(&mut self, route: &Route) -> bool {
        let cursor = self.cursor();
        if cursor.step > 0 {
            self.move_cursor(Cursor { visit: cursor.visit, step: cursor.step - 1 }, &route.visits());
            true
        } else {
            false
        }
    }

    /// Move a posição para uma visita/passo declarados pelo usuário.
    /// `Ok(true)` se mudou, `Ok(false)` se já estava lá.
    pub fn set_cursor(&mut self, cursor: Cursor, route: &Route) -> Result<bool, String> {
        let visits = route.visits();
        let valid = visits.get(cursor.visit).is_some_and(|(_, v)| cursor.step < v.steps.len());
        if !valid {
            return Err(format!("posição fora da rota: visita {}, passo {}", cursor.visit, cursor.step));
        }
        let before = self.cursor();
        if before == cursor {
            return Ok(false);
        }
        if before.visit != cursor.visit {
            self.off_route = None;
            self.area_level = None;
        }
        self.move_cursor(cursor, &visits);
        Ok(true)
    }

    pub fn character(&self) -> Option<String> {
        if self.current.is_empty() { None } else { Some(self.current.clone()) }
    }

    pub fn select_character(&mut self, name: &str) -> bool {
        if name == self.current || !self.progress.characters.contains_key(name) {
            return false;
        }
        // Descarta o anônimo vazio ao trocar para um personagem nomeado.
        if self.current.is_empty() {
            self.progress.characters.remove("");
        }
        self.current = name.to_string();
        self.progress.last_character = Some(name.to_string());
        true
    }

    pub fn cursor(&self) -> Cursor {
        self.cur().cursor
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    pub fn view(&self, route: &Route, areas: &Areas) -> GuideView {
        let visits = route.visits();
        let cursor = self.cursor();
        let (act, zone_name, steps, tips) = match visits.get(cursor.visit) {
            Some((act, v)) => (
                *act,
                areas.name_or_id(&v.area_id),
                v.steps.iter().map(StepView::from).collect(),
                v.tips.iter().map(|t| t.text.clone()).collect(),
            ),
            None => (0, String::new(), Vec::new(), Vec::new()),
        };
        let names: Vec<&str> = route.sources.iter().map(|s| s.name.as_str()).collect();
        GuideView {
            zone_name,
            act,
            step_index: cursor.step,
            step_count: steps.len(),
            area_level: self.area_level,
            char_level: self.cur().level,
            character: self.character(),
            characters: self.progress.characters.keys().filter(|k| !k.is_empty()).cloned().collect(),
            off_route: self.off_route.clone(),
            steps,
            tips,
            sources_label: format!("dados: {}", names.join(" + ")),
            hotkey_hint: String::new(),
            notice: None,
        }
    }
}

/// Mantém o cursor dentro da rota: visita além do fim vira a última; passo inválido vira 0.
fn clamp_cursor(c: Cursor, visits: &[(u8, &Visit)]) -> Cursor {
    let Some(last) = visits.len().checked_sub(1) else { return Cursor::default() };
    if c.visit > last {
        return Cursor { visit: last, step: 0 };
    }
    let step = if c.step < visits[c.visit].1.steps.len() { c.step } else { 0 };
    Cursor { visit: c.visit, step }
}

/// Âncora da visita `index`: zona principal e quantas visitas anteriores a repetem.
pub fn anchor_at(visits: &[(u8, &Visit)], index: usize) -> Option<Anchor> {
    let (_, v) = visits.get(index)?;
    let occurrence = visits[..index].iter().filter(|(_, p)| p.area_id == v.area_id).count();
    Some(Anchor { area_id: v.area_id.clone(), occurrence })
}

/// Reposiciona o cursor salvo numa rota possivelmente diferente, seguindo a zona.
fn reanchor(saved: Cursor, anchor: &Anchor, visits: &[(u8, &Visit)]) -> Cursor {
    if visits.is_empty() {
        return Cursor::default();
    }
    let found = if anchor_at(visits, saved.visit).as_ref() == Some(anchor) {
        Some(saved.visit)
    } else {
        let same: Vec<usize> = (0..visits.len()).filter(|&i| visits[i].1.area_id == anchor.area_id).collect();
        same.iter()
            .copied()
            .find(|&i| anchor_at(visits, i).as_ref() == Some(anchor))
            // min_by_key devolve o primeiro mínimo: empate → menor índice.
            .or_else(|| same.iter().copied().min_by_key(|&i| i.abs_diff(saved.visit)))
    };
    match found {
        Some(i) => Cursor { visit: i, step: saved.step.min(visits[i].1.steps.len().saturating_sub(1)) },
        None => clamp_cursor(saved, visits),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::{parse_areas, parse_route};
    use serde_json::{json, Value};

    fn visit(area: &str, steps: usize) -> Value {
        let steps: Vec<Value> = (0..steps)
            .map(|i| {
                let mut s = json!({"text": format!("{area} passo {i}"), "kind": "do", "optional": i == 1, "sources": []});
                if i == 0 { s["reward"] = json!("{buff:+1}"); }
                s
            })
            .collect();
        json!({"areaId": area, "skippable": false, "steps": steps, "tips": [{"text": format!("dica {area}"), "kind": "tip", "sources": []}]})
    }

    fn fixture() -> (Route, Areas) {
        let route = json!({
            "gameVersion": "0.4", "generatedAt": "2026-01-01",
            "sources": [{"id": "x", "name": "Fonte X", "url": "http://x", "license": "MIT"}],
            "acts": [{"act": 1, "zones": [visit("G1_1", 3), visit("G1_2", 2), visit("G1_3", 1), visit("G1_2", 2)]}]
        });
        let area = |id: &str, name: &str, town: bool| json!({"id": id, "name": name, "act": 1, "level": 1, "isTown": town, "hasWaypoint": false});
        let areas = json!([
            area("G1_1", "The Riverbank", false), area("G1_2", "Clearfell", false),
            area("G1_3", "Mud Burrow", false), area("G1_town", "Clearfell Encampment", true)
        ]);
        (parse_route(&route.to_string()).unwrap(), parse_areas(&areas.to_string()).unwrap())
    }

    fn area_ev_lvl(level: u32, id: &str) -> LogEvent { LogEvent::AreaGenerated { level, area_id: id.into() } }
    fn area_ev(id: &str) -> LogEvent { area_ev_lvl(1, id) }
    fn lvl(name: &str, n: u32) -> LogEvent { LogEvent::LevelUp { character: name.into(), class: "Warrior".into(), level: n } }

    /// Tracker com personagem anônimo na posição dada.
    fn at(visit: usize, step: usize, route: &Route) -> Tracker {
        let mut p = Progress::default();
        p.characters.insert(String::new(), CharProgress { cursor: Cursor { visit, step }, ..Default::default() });
        Tracker::new(p, route)
    }
    fn route_of(zones: &[(&str, usize)]) -> Route {
        let zones: Vec<Value> = zones.iter().map(|(a, n)| visit(a, *n)).collect();
        let route = json!({
            "gameVersion": "0.4", "generatedAt": "2026-01-01",
            "sources": [{"id": "x", "name": "Fonte X", "url": "http://x", "license": "MIT"}],
            "acts": [{"act": 1, "zones": zones}]
        });
        parse_route(&route.to_string()).unwrap()
    }
    /// Tracker com personagem anônimo, posição e âncora dadas (já remapeado para `route`).
    fn anchored(visit: usize, step: usize, area: &str, occ: usize, route: &Route) -> Tracker {
        let mut p = Progress::default();
        p.characters.insert(String::new(), CharProgress {
            cursor: Cursor { visit, step },
            anchor: Some(Anchor { area_id: area.into(), occurrence: occ }),
            ..Default::default()
        });
        Tracker::new(p, route)
    }
    fn c(visit: usize, step: usize) -> Cursor { Cursor { visit, step } }
    fn anc(area: &str, occ: usize) -> Option<Anchor> { Some(Anchor { area_id: area.into(), occurrence: occ }) }

    #[test] fn moving_records_anchor() {
        let (r, a) = fixture(); let mut t = at(2, 0, &r);
        t.apply(&area_ev("G1_2"), &r, &a);
        assert_eq!(t.progress().characters[""].anchor, anc("G1_2", 1));
    }
    #[test] fn step_and_set_cursor_record_anchor_for_old_progress() {
        let (r, _) = fixture(); let mut t = at(1, 0, &r);
        assert!(t.step_next(&r));
        assert_eq!(t.progress().characters[""].anchor, anc("G1_2", 0));
        t.set_cursor(c(2, 0), &r).unwrap();
        assert_eq!(t.progress().characters[""].anchor, anc("G1_3", 0));
        assert!(!t.step_prev(&r));
        assert_eq!(t.cursor(), c(2, 0));
        assert_eq!(t.progress().characters[""].anchor, anc("G1_3", 0));
    }
    #[test] fn step_prev_within_visit_records_anchor() {
        let (r, _) = fixture(); let mut t = at(1, 1, &r);
        assert!(t.step_prev(&r));
        assert_eq!(t.cursor(), c(1, 0));
        assert_eq!(t.progress().characters[""].anchor, anc("G1_2", 0));
    }
    #[test] fn old_progress_without_anchor_keeps_index() {
        let r = route_of(&[("G1_1", 3), ("G1_4", 1), ("G1_2", 2), ("G1_3", 1), ("G1_2", 2)]);
        let t = at(3, 0, &r);
        assert_eq!(t.cursor(), c(3, 0));
        assert_eq!(t.progress().characters[""].anchor, None);
    }
    #[test] fn anchor_matching_saved_index_keeps_cursor() {
        let (r, _) = fixture(); let t = anchored(3, 1, "G1_2", 1, &r);
        assert_eq!(t.cursor(), c(3, 1));
    }
    #[test] fn route_grows_before_cursor_follows_zone() {
        let r = route_of(&[("G1_1", 3), ("G1_4", 1), ("G1_2", 2), ("G1_3", 1), ("G1_2", 2)]);
        assert_eq!(anchored(2, 0, "G1_3", 0, &r).cursor(), c(3, 0));
    }
    #[test] fn route_shrinks_before_cursor_follows_zone() {
        let r = route_of(&[("G1_2", 2), ("G1_3", 1), ("G1_2", 2)]);
        assert_eq!(anchored(3, 1, "G1_2", 1, &r).cursor(), c(2, 1));
    }
    #[test] fn reordered_route_follows_zone() {
        let r = route_of(&[("G1_3", 1), ("G1_1", 3), ("G1_2", 2)]);
        assert_eq!(anchored(2, 0, "G1_3", 0, &r).cursor(), c(0, 0));
    }
    #[test] fn repeated_zone_keeps_occurrence() {
        let r = route_of(&[("G1_1", 3), ("G1_2", 2), ("G1_3", 1), ("G1_5", 1), ("G1_2", 2)]);
        assert_eq!(anchored(3, 1, "G1_2", 1, &r).cursor(), c(4, 1));
    }
    #[test] fn missing_occurrence_falls_back_to_nearest_same_zone() {
        let r = route_of(&[("G1_1", 3), ("G1_2", 2), ("G1_3", 1)]);
        assert_eq!(anchored(3, 0, "G1_2", 1, &r).cursor(), c(1, 0));
    }
    #[test] fn nearest_tie_prefers_earlier() {
        let (r, _) = fixture();
        assert_eq!(anchored(2, 0, "G1_2", 5, &r).cursor(), c(1, 0));
    }
    #[test] fn step_is_limited_to_found_visit() {
        let r = route_of(&[("G1_4", 1), ("G1_1", 2)]);
        assert_eq!(anchored(0, 2, "G1_1", 0, &r).cursor(), c(1, 1));
    }
    #[test] fn zone_removed_falls_back_to_clamp() {
        let r = route_of(&[("G1_1", 3), ("G1_2", 2)]);
        let t = anchored(2, 0, "G1_3", 0, &r);
        assert_eq!(t.cursor(), c(1, 0));
        assert_eq!(t.progress().characters[""].anchor, anc("G1_2", 0));
    }
    #[test] fn empty_route_with_anchor_does_not_panic() {
        let r = parse_route(&json!({"gameVersion": "0", "generatedAt": "0", "sources": [], "acts": []}).to_string()).unwrap();
        assert_eq!(anchored(2, 0, "G1_3", 0, &r).cursor(), c(0, 0));
    }
    #[test] fn anchor_is_optional_in_json() {
        let p: CharProgress = serde_json::from_str(r#"{"cursor":{"visit":1,"step":0}}"#).unwrap();
        assert_eq!(p.anchor, None);
        assert!(!serde_json::to_string(&p).unwrap().contains("anchor"));
        let p = CharProgress { anchor: anc("G1_2", 1), ..Default::default() };
        assert!(serde_json::to_string(&p).unwrap().contains(r#""anchor":{"areaId":"G1_2","occurrence":1}"#));
    }
    #[test] fn anchor_at_counts_previous_occurrences() {
        let (r, _) = fixture(); let v = r.visits();
        assert_eq!(anchor_at(&v, 3), anc("G1_2", 1));
        assert_eq!(anchor_at(&v, 4), None);
    }

    #[test] fn entering_area_ahead_moves_cursor() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        assert!(t.apply(&area_ev("G1_2"), &r, &a)); assert_eq!(t.cursor(), c(1, 0));
    }
    #[test] fn reentering_current_visit_keeps_step() {
        let (r, a) = fixture(); let mut t = at(1, 1, &r);
        t.apply(&area_ev("G1_2"), &r, &a); assert_eq!(t.cursor(), c(1, 1));
    }
    #[test] fn repeated_area_goes_to_next_visit_ahead() {
        let (r, a) = fixture(); let mut t = at(2, 0, &r);
        t.apply(&area_ev("G1_2"), &r, &a); assert_eq!(t.cursor(), c(3, 0));
    }
    #[test] fn town_and_hideout_do_not_move_cursor() {
        let (r, a) = fixture(); let mut t = at(1, 1, &r);
        t.apply(&area_ev("G1_town"), &r, &a); t.apply(&area_ev("HideoutShoreline"), &r, &a);
        assert_eq!(t.cursor(), c(1, 1));
        let v = t.view(&r, &a); assert_eq!(v.zone_name, "Clearfell"); assert_eq!(v.off_route, None);
    }
    #[test] fn area_behind_is_off_route() {
        let (r, a) = fixture(); let mut t = at(3, 0, &r);
        t.apply(&area_ev("G1_1"), &r, &a); assert_eq!(t.cursor(), c(3, 0));
        assert_eq!(t.view(&r, &a).off_route, Some("The Riverbank".into()));
    }
    #[test] fn alt_area_id_moves_cursor_to_visit() {
        let route = json!({
            "gameVersion": "0.4", "generatedAt": "2026-01-01",
            "sources": [{"id": "x", "name": "Fonte X", "url": "http://x", "license": "MIT"}],
            "acts": [{"act": 2, "zones": [visit("G1_1", 1), {"areaId": "G2_3", "altAreaIds": ["G2_3a"], "skippable": false, "steps": [{"text": "p", "kind": "move", "optional": false, "sources": []}]}]}]
        });
        let area = |id: &str, name: &str| json!({"id": id, "name": name, "act": 2, "level": 1, "isTown": false, "hasWaypoint": false});
        let areas = json!([area("G1_1", "A"), area("G2_3", "B"), area("G2_3a", "B alt")]);
        let (r, a) = (parse_route(&route.to_string()).unwrap(), parse_areas(&areas.to_string()).unwrap());
        let mut t = at(0, 0, &r);
        t.apply(&area_ev("G2_3a"), &r, &a); assert_eq!(t.cursor(), c(1, 0));
        assert_eq!(t.view(&r, &a).off_route, None);
    }
    #[test] fn unknown_area_is_off_route_by_id() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev("Abyss_Hub"), &r, &a); assert_eq!(t.view(&r, &a).off_route, Some("Abyss_Hub".into()));
    }
    #[test] fn back_on_route_clears_off_route() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev("Abyss_Hub"), &r, &a); t.apply(&area_ev("G1_2"), &r, &a);
        assert_eq!(t.view(&r, &a).off_route, None);
    }
    #[test] fn steps_clamp() {
        let (r, _) = fixture(); let mut t = at(0, 0, &r);
        assert!(!t.step_prev(&r));
        assert!(t.step_next(&r)); assert!(t.step_next(&r)); assert!(!t.step_next(&r));
        assert_eq!(t.cursor(), c(0, 2));
    }
    #[test] fn area_level_ignores_towns() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev_lvl(2, "G1_2"), &r, &a); t.apply(&area_ev_lvl(15, "G1_town"), &r, &a);
        assert_eq!(t.view(&r, &a).area_level, Some(2));
    }
    #[test] fn first_character_adopts_anonymous_progress() {
        let (r, a) = fixture(); let mut t = at(1, 0, &r);
        t.apply(&lvl("A", 2), &r, &a);
        assert_eq!(t.progress().characters["A"].cursor, c(1, 0));
        assert!(!t.progress().characters.contains_key(""));
    }
    #[test] fn new_character_starts_at_route_start() {
        let (r, a) = fixture(); let mut t = at(2, 0, &r);
        t.apply(&lvl("A", 2), &r, &a); t.apply(&lvl("B", 2), &r, &a);
        assert_eq!(t.cursor(), c(0, 0));
    }
    #[test] fn returning_character_restores_cursor() {
        let (r, a) = fixture(); let mut t = at(2, 0, &r);
        t.apply(&lvl("A", 2), &r, &a); t.apply(&lvl("B", 2), &r, &a); t.apply(&lvl("A", 5), &r, &a);
        assert_eq!(t.cursor(), c(2, 0)); assert_eq!(t.view(&r, &a).char_level, Some(5));
    }
    #[test] fn select_character_switches() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&lvl("A", 2), &r, &a); t.apply(&lvl("B", 2), &r, &a);
        assert_eq!(t.view(&r, &a).characters, vec!["A".to_string(), "B".to_string()]);
        assert!(t.select_character("A")); assert_eq!(t.view(&r, &a).character, Some("A".into()));
        assert!(t.select_character("B"));
    }
    #[test] fn cursor_is_clamped_when_route_shrinks() {
        let (r, _) = fixture(); let t = at(99, 0, &r); assert_eq!(t.cursor(), c(3, 0));
    }
    #[test] fn view_carries_reward() {
        let (r, a) = fixture();
        let v = at(0, 0, &r).view(&r, &a);
        assert_eq!(v.steps[0].reward.as_deref(), Some("{buff:+1}"));
        assert_eq!(v.steps[1].reward, None);
    }
    #[test] fn view_header() {
        let (r, a) = fixture(); let t = at(1, 1, &r); let v = t.view(&r, &a);
        assert_eq!((v.act, v.step_index, v.step_count), (1, 1, 2));
        assert_eq!(v.sources_label, "dados: Fonte X");
    }
    #[test] fn empty_route_does_not_panic() {
        let (_, a) = fixture();
        let r = parse_route(&json!({"gameVersion": "0", "generatedAt": "0", "sources": [], "acts": []}).to_string()).unwrap();
        let mut t = at(5, 2, &r);
        assert_eq!(t.cursor(), c(0, 0));
        assert!(!t.step_next(&r));
        t.apply(&area_ev("G1_2"), &r, &a);
        let v = t.view(&r, &a);
        assert_eq!((v.zone_name.as_str(), v.step_count), ("", 0));
    }

    #[test] fn set_cursor_moves_to_valid_position() {
        let (r, _) = fixture(); let mut t = at(0, 0, &r);
        assert_eq!(t.set_cursor(c(2, 0), &r), Ok(true)); assert_eq!(t.cursor(), c(2, 0));
        assert_eq!(t.set_cursor(c(2, 0), &r), Ok(false));
    }
    #[test] fn set_cursor_rejects_out_of_range() {
        let (r, _) = fixture(); let mut t = at(1, 1, &r);
        assert_eq!(t.set_cursor(c(4, 0), &r), Err("posição fora da rota: visita 4, passo 0".into()));
        assert!(t.set_cursor(c(2, 1), &r).is_err());
        assert_eq!(t.cursor(), c(1, 1));
    }
    #[test] fn set_cursor_on_empty_route_is_error() {
        let r = parse_route(&json!({"gameVersion": "0", "generatedAt": "0", "sources": [], "acts": []}).to_string()).unwrap();
        let mut t = at(0, 0, &r);
        assert!(t.set_cursor(c(0, 0), &r).is_err());
    }
    #[test] fn set_cursor_to_other_visit_clears_off_route_and_area_level() {
        let (r, a) = fixture(); let mut t = at(3, 0, &r);
        t.apply(&area_ev_lvl(7, "G1_1"), &r, &a);
        assert_eq!(t.view(&r, &a).off_route, Some("The Riverbank".into()));
        assert_eq!(t.set_cursor(c(1, 0), &r), Ok(true));
        let v = t.view(&r, &a);
        assert_eq!((v.off_route, v.area_level), (None, None));
    }
    #[test] fn set_cursor_same_visit_keeps_area_level() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev_lvl(3, "G1_1"), &r, &a);
        assert_eq!(t.set_cursor(c(0, 2), &r), Ok(true));
        assert_eq!(t.view(&r, &a).area_level, Some(3));
    }
    #[test] fn log_moves_forward_from_cursor_set_back() {
        let (r, a) = fixture(); let mut t = at(3, 0, &r);
        t.set_cursor(c(0, 1), &r).unwrap();
        t.apply(&area_ev("G1_2"), &r, &a);
        assert_eq!(t.cursor(), c(1, 0));
    }
    #[test] fn set_cursor_is_saved_for_current_character() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&lvl("A", 2), &r, &a);
        t.set_cursor(c(2, 0), &r).unwrap();
        assert_eq!(t.progress().characters["A"].cursor, c(2, 0));
        assert_eq!(t.character(), Some("A".into()));
    }
    #[test] fn anonymous_character_is_none() {
        let (r, _) = fixture(); assert_eq!(at(0, 0, &r).character(), None);
    }
}
