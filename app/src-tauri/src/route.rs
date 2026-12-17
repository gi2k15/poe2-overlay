use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub game_version: String,
    pub generated_at: String,
    pub sources: Vec<Source>,
    pub acts: Vec<Act>,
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
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub text: String,
    pub kind: String,
    pub optional: bool,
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
}

pub fn parse_route(json: &str) -> Result<Route, serde_json::Error> {
    serde_json::from_str(json)
}

pub fn parse_areas(json: &str) -> Result<Areas, serde_json::Error> {
    let list: Vec<AreaInfo> = serde_json::from_str(json)?;
    Ok(Areas(list.into_iter().map(|a| (a.id.clone(), a)).collect()))
}

pub fn load_embedded() -> (Route, Areas) {
    let route = parse_route(include_str!("../../../data/route.json")).expect("data/route.json inválido");
    let areas = parse_areas(include_str!("../../../data/areas.json")).expect("data/areas.json inválido");
    (route, areas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn embedded_data_parses() { let (r, a) = load_embedded(); assert_eq!(r.visits().len(), 5); assert!(a.get("G1_2").is_some()); }
    #[test] fn every_route_area_exists_in_areas() { let (r, a) = load_embedded(); for (_, v) in r.visits() { assert!(a.get(&v.area_id).is_some(), "{}", v.area_id); } }
    #[test] fn repeated_area_is_allowed() { let (r, _) = load_embedded(); assert_eq!(r.visits().iter().filter(|(_, v)| v.area_id == "G1_2").count(), 2); }
    #[test] fn towns_and_hideouts() { let (_, a) = load_embedded(); assert!(a.is_town_or_hideout("G1_town")); assert!(a.is_town_or_hideout("G2_town")); assert!(a.is_town_or_hideout("HideoutShoreline")); assert!(!a.is_town_or_hideout("G1_2")); assert!(!a.is_town_or_hideout("Abyss_Hub")); }
}
