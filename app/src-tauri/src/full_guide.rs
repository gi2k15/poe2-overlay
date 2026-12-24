//! Payload do guia completo (janela F11): a rota inteira agrupada por ato.

use crate::route::{Areas, Route};
use crate::state::{step_keys, Cursor, StepKey, StepView};
use std::collections::BTreeSet;
use serde::Serialize;

/// Situação da atualização dos guias, para os avisos e o botão.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideUpdate {
    #[default]
    None,
    Available,
    Applying,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullGuide {
    pub acts: Vec<FullAct>,
    pub cursor: Cursor,
    pub character: Option<String>,
    pub hotkey_hint: String,
    pub update: GuideUpdate,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullAct {
    pub act: u8,
    pub visits: Vec<FullVisit>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullVisit {
    /// Índice global da visita (o mesmo de `Cursor.visit`).
    pub index: usize,
    pub zone_name: String,
    pub area_level: Option<u32>,
    pub steps: Vec<StepView>,
    pub tips: Vec<String>,
}

pub fn build_full_guide(route: &Route, areas: &Areas, cursor: Cursor, character: Option<String>, done: &BTreeSet<StepKey>) -> FullGuide {
    let keys = step_keys(&route.visits());
    let mut index = 0;
    let acts = route
        .acts
        .iter()
        .map(|a| FullAct {
            act: a.act,
            visits: a
                .zones
                .iter()
                .map(|v| {
                    let visit = FullVisit {
                        index,
                        zone_name: areas.name_or_id(&v.area_id),
                        area_level: areas.get(&v.area_id).map(|i| i.level),
                        steps: v
                            .steps
                            .iter()
                            .zip(&keys[index])
                            .map(|(st, key)| StepView { done: done.contains(key), ..StepView::from(st) })
                            .collect(),
                        tips: v.tips.iter().map(|t| t.text.clone()).collect(),
                    };
                    index += 1;
                    visit
                })
                .collect(),
        })
        .collect();
    FullGuide { acts, cursor, character, hotkey_hint: String::new(), update: GuideUpdate::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ClickMode, Progress, Tracker};
    use crate::route::{parse_areas, parse_route};
    use serde_json::{json, Value};

    fn visit(area: &str, steps: usize, tips: &[&str]) -> Value {
        let steps: Vec<Value> = (0..steps)
            .map(|i| {
                let mut s = json!({"text": format!("{area} passo {i}"), "kind": "do", "optional": i == 1, "sources": []});
                if i == 0 { s["reward"] = json!("{buff:+1}"); }
                s
            })
            .collect();
        let tips: Vec<Value> = tips.iter().map(|t| json!({"text": t, "kind": "tip", "sources": []})).collect();
        json!({"areaId": area, "skippable": false, "steps": steps, "tips": tips})
    }

    fn fixture() -> (Route, Areas) {
        let route = json!({
            "gameVersion": "0.4", "generatedAt": "2026-01-01",
            "sources": [{"id": "x", "name": "Fonte X", "url": "http://x", "license": "MIT"}],
            "acts": [
                {"act": 1, "zones": [visit("G1_1", 3, &["dica A", "dica B"]), visit("G1_2", 1, &[])]},
                {"act": 2, "zones": [visit("G2_9", 1, &[])]}
            ]
        });
        let area = |id: &str, name: &str, level: u32| json!({"id": id, "name": name, "act": 1, "level": level, "isTown": false, "hasWaypoint": false});
        let areas = json!([area("G1_1", "The Riverbank", 1), area("G1_2", "Clearfell", 2)]);
        (parse_route(&route.to_string()).unwrap(), parse_areas(&areas.to_string()).unwrap())
    }

    #[test] fn groups_visits_by_act_with_global_index() {
        let (r, a) = fixture(); let g = build_full_guide(&r, &a, Cursor { visit: 1, step: 0 }, Some("A".into()), &BTreeSet::new());
        assert_eq!(g.acts.iter().map(|x| x.act).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(g.acts[0].visits.iter().map(|v| v.index).collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(g.acts[1].visits[0].index, 2);
        assert_eq!((g.cursor, g.character.as_deref()), (Cursor { visit: 1, step: 0 }, Some("A")));
    }
    #[test] fn visit_has_name_level_steps_and_all_tips() {
        let (r, a) = fixture(); let v = &build_full_guide(&r, &a, Cursor::default(), None, &BTreeSet::new()).acts[0].visits[0];
        assert_eq!((v.zone_name.as_str(), v.area_level), ("The Riverbank", Some(1)));
        assert_eq!(v.steps.len(), 3); assert!(v.steps[1].optional); assert!(!v.steps[0].optional);
        assert_eq!(v.tips, vec!["dica A".to_string(), "dica B".to_string()]);
    }
    #[test] fn missing_area_uses_id_and_no_level() {
        let (r, a) = fixture(); let v = &build_full_guide(&r, &a, Cursor::default(), None, &BTreeSet::new()).acts[1].visits[0];
        assert_eq!((v.zone_name.as_str(), v.area_level), ("G2_9", None));
    }
    #[test] fn empty_route_has_no_acts() {
        let (_, a) = fixture();
        let r = parse_route(&json!({"gameVersion": "0", "generatedAt": "0", "sources": [], "acts": []}).to_string()).unwrap();
        let g = build_full_guide(&r, &a, Cursor::default(), None, &BTreeSet::new());
        assert!(g.acts.is_empty());
    }
    #[test] fn steps_carry_done_by_key() {
        let (r, a) = fixture();
        let done = [StepKey { area_id: "G1_1".into(), occurrence: 0, step: 1 }].into_iter().collect();
        let g = build_full_guide(&r, &a, Cursor::default(), None, &done);
        assert_eq!(g.acts[0].visits[0].steps.iter().map(|s| s.done).collect::<Vec<_>>(), [false, true, false]);
    }
    #[test] fn range_crosses_acts() {
        let (r, a) = fixture();
        let mut t = Tracker::new(Progress::default(), &r);
        assert_eq!(t.click_step(2, 0, ClickMode::DoneUpTo, &r), Ok(true));
        let g = build_full_guide(&r, &a, t.cursor(), None, t.done());
        let all: Vec<bool> = g.acts.iter().flat_map(|x| &x.visits).flat_map(|v| &v.steps).map(|s| s.done).collect();
        assert_eq!(all, [true; 5]);
        assert_eq!(g.cursor, Cursor { visit: 2, step: 0 });
    }
    #[test] fn json_shape_matches_front() {
        let (r, a) = fixture(); let j = serde_json::to_value(build_full_guide(&r, &a, Cursor::default(), None, &BTreeSet::new())).unwrap();
        let v = &j["acts"][0]["visits"][0];
        assert!(v["steps"][0]["done"].is_boolean());
        assert!(v["zoneName"].is_string() && v["areaLevel"].is_number() && v["steps"][0]["optional"].is_boolean());
        assert_eq!(v["steps"][0]["reward"], json!("{buff:+1}")); assert!(v["steps"][1]["reward"].is_null());
        assert_eq!(j["cursor"], json!({"visit": 0, "step": 0}));
        assert!(j["character"].is_null());
    }
}
