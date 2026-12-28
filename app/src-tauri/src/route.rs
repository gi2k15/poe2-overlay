use crate::layouts::{LayoutImage, Layouts};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub game_version: String,
    pub generated_at: String,
    pub sources: Vec<Source>,
    pub acts: Vec<Act>,
    #[serde(default, deserialize_with = "crate::layouts::lenient")]
    pub layouts: Option<Layouts>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub name: String,
    pub url: String,
    pub license: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Act {
    pub act: u8,
    pub zones: Vec<Visit>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub area_id: String,
    pub skippable: bool,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub tips: Vec<Tip>,
    #[serde(default)]
    pub alt_area_ids: Vec<String>,
}

impl Visit {
    /// Verdadeiro se o id é a área principal da visita ou uma de suas variantes.
    pub fn matches(&self, id: &str) -> bool {
        self.area_id == id || self.alt_area_ids.iter().any(|a| a == id)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub text: String,
    pub kind: String,
    pub optional: bool,
    #[serde(default)]
    pub reward: Option<String>,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tip {
    pub text: String,
    pub kind: String,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaInfo {
    pub id: String,
    pub name: String,
    pub act: u8,
    pub level: u32,
    pub is_town: bool,
    pub has_waypoint: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Areas(HashMap<String, AreaInfo>);

impl Areas {
    pub fn get(&self, id: &str) -> Option<&AreaInfo> {
        self.0.get(id)
    }

    /// Nome da área, ou o próprio id quando ela não consta no `areas.json`.
    pub fn name_or_id(&self, id: &str) -> String {
        self.get(id).map_or_else(|| id.to_string(), |a| a.name.clone())
    }

    pub fn is_town_or_hideout(&self, id: &str) -> bool {
        self.get(id).is_some_and(|a| a.is_town) || id.ends_with("_town") || id.starts_with("Hideout")
    }
}

impl Route {
    /// Todas as visitas em ordem, junto com o ato.
    pub fn visits(&self) -> Vec<(u8, &Visit)> {
        self.acts
            .iter()
            .flat_map(|a| a.zones.iter().map(move |v| (a.act, v)))
            .collect()
    }

    /// Imagens de layout da área; vazio = sem mapa.
    pub fn layout_images(&self, area_id: &str) -> Vec<LayoutImage> {
        let Some(layouts) = &self.layouts else { return Vec::new() };
        layouts
            .images(area_id)
            .or_else(|| {
                let (_, visit) = self.visits().into_iter().find(|(_, v)| v.matches(area_id))?;
                std::iter::once(&visit.area_id).chain(&visit.alt_area_ids).find_map(|id| layouts.images(id))
            })
            .unwrap_or_default()
    }
}

pub fn parse_route(json: &str) -> Result<Route, serde_json::Error> {
    serde_json::from_str(json)
}

pub fn parse_areas(json: &str) -> Result<Areas, serde_json::Error> {
    let list: Vec<AreaInfo> = serde_json::from_str(json)?;
    Ok(Areas(list.into_iter().map(|a| (a.id.clone(), a)).collect()))
}

pub const EMBEDDED_ROUTE_JSON: &str = include_str!("../../../data/route.json");
pub const EMBEDDED_AREAS_JSON: &str = include_str!("../../../data/areas.json");

pub fn load_embedded() -> (Route, Areas) {
    let route = parse_route(EMBEDDED_ROUTE_JSON).expect("data/route.json inválido");
    let areas = parse_areas(EMBEDDED_AREAS_JSON).expect("data/areas.json inválido");
    (route, areas)
}

#[cfg(test)]
pub(crate) fn load_sample() -> (Route, Areas) {
    let route = parse_route(include_str!("../tests/fixtures/route-sample.json")).expect("route-sample.json inválido");
    let areas = parse_areas(include_str!("../tests/fixtures/areas-sample.json")).expect("areas-sample.json inválido");
    (route, areas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn sample_data_parses() { let (r, a) = load_sample(); assert_eq!(r.visits().len(), 5); assert!(a.get("G1_2").is_some()); }
    #[test] fn sample_every_route_area_exists_in_areas() { let (r, a) = load_sample(); for (_, v) in r.visits() { assert!(a.get(&v.area_id).is_some(), "{}", v.area_id); } }
    #[test] fn sample_repeated_area_is_allowed() { let (r, _) = load_sample(); assert_eq!(r.visits().iter().filter(|(_, v)| v.area_id == "G1_2").count(), 2); }
    #[test] fn sample_towns_and_hideouts() { let (_, a) = load_sample(); assert!(a.is_town_or_hideout("G1_town")); assert!(a.is_town_or_hideout("G2_town")); assert!(a.is_town_or_hideout("HideoutShoreline")); assert!(!a.is_town_or_hideout("G1_2")); assert!(!a.is_town_or_hideout("Abyss_Hub")); }
    #[test] fn contract_min_example_parses() { let r = parse_route(include_str!("../../../contract/examples/route-min.json")).unwrap(); assert_eq!(r.visits().len(), 1); assert!(r.visits()[0].1.tips.is_empty()); }
    #[test] fn contract_full_example_parses_alt_ids() { let r = parse_route(include_str!("../../../contract/examples/route-full.json")).unwrap(); let v = r.visits().into_iter().find(|(_, v)| v.area_id == "G2_3").unwrap().1; assert!(v.matches("G2_3s")); assert!(!v.matches("G2_4_1")); }
    #[test] fn step_reward_is_optional() {
        let full = parse_route(include_str!("../../../contract/examples/route-full.json")).unwrap();
        let v = full.visits().into_iter().find(|(_, v)| v.area_id == "G2_3").unwrap().1;
        assert_eq!(v.steps[0].reward.as_deref(), Some("{buff:+2 pontos de passiva do conjunto de armas}"));
        let min = parse_route(include_str!("../../../contract/examples/route-min.json")).unwrap();
        assert_eq!(min.visits()[0].1.steps[0].reward, None);
    }
    #[test] fn embedded_data_is_consistent() { let (r, a) = load_embedded(); assert!(!r.acts.is_empty()); for act in &r.acts { assert!(!act.zones.is_empty(), "ato {} vazio", act.act); } for (act, v) in r.visits() { let info = a.get(&v.area_id).unwrap_or_else(|| panic!("{} sem área", v.area_id)); assert_eq!(info.act, act, "{}", v.area_id); for alt in &v.alt_area_ids { assert!(a.get(alt).is_some(), "{alt}"); } } }
}
