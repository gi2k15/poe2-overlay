use crate::log::parser::LogEvent;
use crate::route::{Areas, Route, Step, Visit};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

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

/// Passo concluído, identificado por zona, ocorrência da zona na rota e índice do passo.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StepKey {
    pub area_id: String,
    pub occurrence: usize,
    pub step: usize,
}

impl StepKey {
    /// `{area_id}#{occurrence}:{step}`, p.ex. `G1_2#1:0`.
    pub fn encode(&self) -> String {
        format!("{}#{}:{}", self.area_id, self.occurrence, self.step)
    }

    pub fn decode(s: &str) -> Option<StepKey> {
        let (area_id, rest) = s.rsplit_once('#')?;
        let (occurrence, step) = rest.split_once(':')?;
        Some(StepKey { area_id: area_id.to_string(), occurrence: occurrence.parse().ok()?, step: step.parse().ok()? })
    }
}

/// O que o clique num passo do guia completo pede.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClickMode {
    /// Põe o guia no passo: ele e os seguintes voltam a pendentes.
    Go,
    /// Conclui o passo.
    Done,
    /// Conclui o passo e todos os anteriores.
    DoneUpTo,
}

/// `done` no JSON: lista de strings (`null` = progresso antigo, a migrar); string inválida é descartada.
mod done_serde {
    use super::StepKey;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeSet;

    pub fn serialize<S: Serializer>(v: &Option<BTreeSet<StepKey>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|set| set.iter().map(StepKey::encode).collect::<Vec<_>>()).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<BTreeSet<StepKey>>, D::Error> {
        let raw: Option<Vec<String>> = Option::deserialize(d)?;
        Ok(raw.map(|v| v.iter().filter_map(|k| StepKey::decode(k)).collect()))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CharProgress {
    pub cursor: Cursor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    pub level: Option<u32>,
    #[serde(with = "done_serde")]
    pub done: Option<BTreeSet<StepKey>>,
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
    pub done: bool,
}

impl From<&Step> for StepView {
    fn from(s: &Step) -> Self {
        StepView { text: s.text.clone(), optional: s.optional, reward: s.reward.clone(), done: false }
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
    off_route: Option<String>,
}

impl Tracker {
    pub fn new(mut progress: Progress, route: &Route) -> Tracker {
        let current = progress.last_character.clone().unwrap_or_default();
        progress.characters.entry(current.clone()).or_default();
        reposition(&mut progress, route);
        Tracker { progress, current, off_route: None }
    }

    /// Troca a rota com o app aberto: mesmo resultado de reabri-lo, sem perder o personagem atual
    /// nem o aviso "fora da rota".
    pub fn change_route(&mut self, route: &Route) {
        reposition(&mut self.progress, route);
    }

    fn cur(&self) -> &CharProgress {
        &self.progress.characters[&self.current]
    }

    fn cur_mut(&mut self) -> &mut CharProgress {
        self.progress.characters.entry(self.current.clone()).or_default()
    }

    pub fn apply(&mut self, ev: &LogEvent, route: &Route, areas: &Areas) -> bool {
        match ev {
            LogEvent::AreaGenerated { area_id, .. } => {
                if areas.is_town_or_hideout(area_id) {
                    return self.off_route.take().is_some();
                }
                let visits = route.visits();
                let new_character = self.cursor().visit > 0
                    && visits.first().is_some_and(|(_, v)| v.matches(area_id));
                if new_character {
                    self.start_new_character();
                }
                let before = (self.cursor(), self.off_route.clone());
                let from = self.cursor().visit;
                let keys = step_keys(&visits);
                let found = visits
                    .iter()
                    .enumerate()
                    .skip(from)
                    .find(|(_, (_, v))| v.matches(area_id))
                    .map(|(i, _)| i);
                match found {
                    Some(i) => {
                        if i > from {
                            let ch = self.cur_mut();
                            let done = ch.done.get_or_insert_with(BTreeSet::new);
                            done.extend(keys[from..i].iter().flatten().cloned());
                            ch.cursor = Cursor { visit: i, step: 0 };
                            ch.anchor = anchor_at(&visits, i);
                            normalize(ch, &visits, &keys);
                        }
                        self.off_route = None;
                    }
                    None => {
                        let name = areas.get(area_id).map_or(area_id.clone(), |a| a.name.clone());
                        self.off_route = Some(name);
                    }
                }
                new_character || before != (self.cursor(), self.off_route.clone())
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
                    // Nome repetido com nível menor: o personagem antigo foi apagado e recriado.
                    let recreated = self.progress.characters.get(character).is_none_or(|old| old.level > Some(*level));
                    if recreated {
                        self.progress.characters.insert(character.clone(), anon);
                    }
                }
                self.current = character.clone();
                self.cur_mut().level = Some(*level);
                self.progress.last_character = Some(character.clone());
                true
            }
            LogEvent::Entered { .. } | LogEvent::LeftWorld | LogEvent::Scene(_) => false,
        }
    }

    /// Ao trocar de visita, o aviso "fora da rota" deixa de valer.
    fn clear_if_visit_changed(&mut self, before: Cursor) {
        if self.cursor().visit != before.visit {
            self.off_route = None;
        }
    }

    /// Conclui o passo atual e normaliza. `false` com a rota toda concluída.
    pub fn step_next(&mut self, route: &Route) -> bool {
        let visits = route.visits();
        let keys = step_keys(&visits);
        let cursor = self.cursor();
        let Some(key) = keys.get(cursor.visit).and_then(|k| k.get(cursor.step)).cloned() else { return false };
        if self.done().contains(&key) {
            return false;
        }
        let ch = self.cur_mut();
        ch.done.get_or_insert_with(BTreeSet::new).insert(key);
        normalize(ch, &visits, &keys);
        self.clear_if_visit_changed(cursor);
        true
    }

    /// Desmarca o passo atual (se a rota toda estiver concluída) ou o anterior da visita.
    pub fn step_prev(&mut self, route: &Route) -> bool {
        let visits = route.visits();
        let keys = step_keys(&visits);
        let cursor = self.cursor();
        let Some(current) = keys.get(cursor.visit).and_then(|k| k.get(cursor.step)) else { return false };
        let key = if self.done().contains(current) {
            current.clone()
        } else if cursor.step > 0 {
            keys[cursor.visit][cursor.step - 1].clone()
        } else {
            return false;
        };
        let ch = self.cur_mut();
        ch.done.get_or_insert_with(BTreeSet::new).remove(&key);
        ch.cursor.step = key.step;
        ch.anchor = anchor_at(&visits, cursor.visit);
        normalize(ch, &visits, &keys);
        self.clear_if_visit_changed(cursor);
        true
    }

    /// Clique num passo do guia completo.
    pub fn click_step(&mut self, visit: usize, step: usize, mode: ClickMode, route: &Route) -> Result<bool, String> {
        let visits = route.visits();
        let keys = step_keys(&visits);
        let Some(target) = keys.get(visit).and_then(|k| k.get(step)).cloned() else {
            return Err(format!("passo fora da rota: visita {visit}, passo {step}"));
        };
        let before = self.cur().clone();
        let ch = self.cur_mut();
        let done = ch.done.get_or_insert_with(BTreeSet::new);
        match mode {
            ClickMode::Go => {
                for key in keys[visit][step..].iter().chain(keys[visit + 1..].iter().flatten()) {
                    done.remove(key);
                }
                ch.cursor = Cursor { visit, step };
                ch.anchor = anchor_at(&visits, visit);
            }
            ClickMode::Done => {
                done.insert(target);
                normalize(ch, &visits, &keys);
            }
            ClickMode::DoneUpTo => {
                done.extend(keys[..visit].iter().flatten().chain(&keys[visit][..=step]).cloned());
                normalize(ch, &visits, &keys);
            }
        }
        let changed = *ch != before;
        self.clear_if_visit_changed(before.cursor);
        Ok(changed)
    }

    /// Entrar na primeira área do jogo com o personagem atual já adiante na rota: é um personagem
    /// novo, ainda sem nome (o log só o traz no primeiro level up). Guia zerado até lá.
    fn start_new_character(&mut self) {
        self.current = String::new();
        let fresh = CharProgress { done: Some(BTreeSet::new()), ..CharProgress::default() };
        self.progress.characters.insert(String::new(), fresh);
        self.progress.last_character = None;
        self.off_route = None;
    }

    /// Passos concluídos do personagem atual.
    pub fn done(&self) -> &BTreeSet<StepKey> {
        static EMPTY: BTreeSet<StepKey> = BTreeSet::new();
        self.cur().done.as_ref().unwrap_or(&EMPTY)
    }

    pub fn character(&self) -> Option<String> {
        if self.current.is_empty() { None } else { Some(self.current.clone()) }
    }

    /// Personagem descoberto no log já escrito. Assume o progresso anônimo, mas não troca o personagem
    /// em uso: o jogador pode ter escolhido outro depois daquela linha.
    pub fn learn_character(&mut self, name: &str, level: u32) -> bool {
        if self.current.is_empty() {
            if let Some(anon) = self.progress.characters.remove("") {
                self.progress.characters.entry(name.to_string()).or_insert(anon);
            }
            self.current = name.to_string();
            self.progress.last_character = Some(name.to_string());
        } else if self.progress.characters.get(name).is_some_and(|ch| ch.level == Some(level)) {
            return false;
        }
        self.progress.characters.entry(name.to_string()).or_default().level = Some(level);
        true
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
        let keys = step_keys(&visits);
        let done = self.done();
        let (act, zone_name, steps, tips) = match visits.get(cursor.visit) {
            Some((act, v)) => (
                *act,
                areas.name_or_id(&v.area_id),
                v.steps
                    .iter()
                    .zip(&keys[cursor.visit])
                    .map(|(st, key)| StepView { done: done.contains(key), ..StepView::from(st) })
                    .collect(),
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
            area_level: visits.get(cursor.visit).and_then(|(_, v)| areas.get(&v.area_id)).map(|a| a.level),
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

/// Ajusta todos os personagens à rota, que pode ter mudado desde a gravação do progresso.
fn reposition(progress: &mut Progress, route: &Route) {
    // Com âncora, segue a zona; sem, ajusta ao tamanho.
    let visits = route.visits();
    let keys = step_keys(&visits);
    for ch in progress.characters.values_mut() {
        match &ch.anchor {
            Some(anchor) => {
                ch.cursor = reanchor(ch.cursor, anchor, &visits);
                ch.anchor = anchor_at(&visits, ch.cursor.visit);
            }
            None => {
                ch.cursor = clamp_cursor(ch.cursor, &visits);
                // Já adiante na rota: ancora para acompanhar a zona numa troca de rota. No início
                // fica sem âncora e começa pelas zonas que entrarem antes.
                if ch.cursor != Cursor::default() {
                    ch.anchor = anchor_at(&visits, ch.cursor.visit);
                }
            }
        }
        // Progresso antigo (sem `done`): tudo antes do cursor conta como concluído.
        if ch.done.is_none() {
            ch.done = Some(keys_before(&keys, ch.cursor));
        }
        normalize(ch, &visits, &keys);
    }
}

/// Chaves de todos os passos, `[visita][passo]`; a ocorrência conta visitas anteriores da mesma zona.
pub fn step_keys(visits: &[(u8, &Visit)]) -> Vec<Vec<StepKey>> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    visits
        .iter()
        .map(|(_, v)| {
            let n = seen.entry(v.area_id.as_str()).or_insert(0);
            let occurrence = *n;
            *n += 1;
            (0..v.steps.len()).map(|step| StepKey { area_id: v.area_id.clone(), occurrence, step }).collect()
        })
        .collect()
}

/// Passos estritamente antes de `cursor` em ordem global.
fn keys_before(keys: &[Vec<StepKey>], cursor: Cursor) -> BTreeSet<StepKey> {
    let upto = cursor.visit.min(keys.len());
    let mut out: BTreeSet<StepKey> = keys[..upto].iter().flatten().cloned().collect();
    if let Some(k) = keys.get(cursor.visit) {
        out.extend(k.iter().take(cursor.step).cloned());
    }
    out
}

/// Cursor = primeiro passo pendente a partir do próprio cursor; sem pendente, o último passo da rota.
/// Nunca diminui `cursor.visit`. Atualiza a âncora quando o cursor muda.
fn normalize(ch: &mut CharProgress, visits: &[(u8, &Visit)], keys: &[Vec<StepKey>]) {
    let empty = BTreeSet::new();
    let done = ch.done.as_ref().unwrap_or(&empty);
    let start = ch.cursor.visit;
    let pending = keys
        .iter()
        .enumerate()
        .skip(start)
        .flat_map(|(v, ks)| ks.iter().enumerate().map(move |(s, k)| (v, s, k)))
        .find(|&(v, s, k)| (v > start || s >= ch.cursor.step) && !done.contains(k))
        .map(|(v, s, _)| Cursor { visit: v, step: s });
    let target = pending
        .or_else(|| {
            keys.iter()
                .enumerate()
                .rev()
                .find(|(_, ks)| !ks.is_empty())
                .map(|(v, ks)| Cursor { visit: v, step: ks.len() - 1 })
        })
        .filter(|t| t.visit >= start)
        .unwrap_or(ch.cursor);
    if target != ch.cursor {
        ch.cursor = target;
        ch.anchor = anchor_at(visits, target.visit);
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

    fn area_ev_lvl(level: u32, id: &str) -> LogEvent { LogEvent::AreaGenerated { level, area_id: id.into(), seed: "1".into() } }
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
    #[test] fn step_and_toggle_record_anchor_for_old_progress() {
        let (r, _) = fixture(); let mut t = at(1, 0, &r);
        assert!(t.step_next(&r));
        assert_eq!(t.progress().characters[""].anchor, anc("G1_2", 0));
        assert_eq!(t.click_step(1, 1, ClickMode::DoneUpTo, &r), Ok(true));
        assert_eq!(t.cursor(), c(2, 0));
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
        assert_eq!(t.progress().characters[""].anchor, anc("G1_3", 0));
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

    #[test] fn change_route_equals_reopening_and_keeps_area_level() {
        let (old, a) = fixture();
        let mut t = at(0, 0, &old);
        // "A" para em G1_3; "B", o atual, em G1_2; os dois com passos feitos.
        t.apply(&lvl("A", 2), &old, &a);
        t.apply(&area_ev("G1_3"), &old, &a);
        t.apply(&lvl("B", 2), &old, &a);
        t.apply(&area_ev("G1_2"), &old, &a);
        assert!(t.step_next(&old));
        t.apply(&area_ev("Abyss_Hub"), &old, &a);
        let old_visit = t.cursor().visit;
        assert_eq!(t.progress().characters["A"].cursor, c(2, 0));
        let new = route_of(&[("G1_4", 1), ("G1_1", 3), ("G1_2", 2), ("G1_3", 1), ("G1_2", 2)]);

        let reopened = Tracker::new(t.progress().clone(), &new);
        t.change_route(&new);

        assert_eq!(t.progress(), reopened.progress());
        assert_eq!(t.cursor(), c(old_visit + 1, 1));
        assert_eq!(t.progress().characters["A"].cursor, c(3, 0));
        assert_eq!(t.character().as_deref(), Some("B"));
        let view = t.view(&new, &a);
        assert_eq!(view.area_level, Some(1));
        assert_eq!(view.off_route.as_deref(), Some("Abyss_Hub"));
        assert_eq!(view.steps.iter().map(|s| s.done).collect::<Vec<_>>(), [true, false]);
    }

    #[test] fn change_route_follows_zone_of_progress_saved_without_anchor() {
        let (old, _) = fixture();
        let mut p = Progress::default();
        p.characters.insert("A".into(), CharProgress { cursor: c(2, 0), ..Default::default() });
        p.characters.insert("B".into(), CharProgress::default());
        let mut t = Tracker::new(p, &old);
        let done = t.progress().characters["A"].done.clone();
        let new = route_of(&[("G1_4", 1), ("G1_1", 3), ("G1_5", 1), ("G1_2", 2), ("G1_3", 1), ("G1_2", 2)]);
        t.change_route(&new);
        let a = &t.progress().characters["A"];
        assert_eq!((a.cursor, &a.anchor, &a.done), (c(4, 0), &anc("G1_3", 0), &done));
        // Quem ainda está no início começa pelas zonas novas.
        let b = &t.progress().characters["B"];
        assert_eq!((b.cursor, &b.anchor), (c(0, 0), &None));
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
        t.apply(&area_ev("G1_3"), &r, &a); assert_eq!(t.cursor(), c(3, 0));
        assert_eq!(t.view(&r, &a).off_route, Some("Mud Burrow".into()));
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
        assert!(t.step_next(&r)); assert!(t.step_next(&r)); assert!(t.step_next(&r));
        assert_eq!(t.cursor(), c(1, 0));
    }
    #[test] fn area_level_ignores_towns() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev_lvl(2, "G1_2"), &r, &a); t.apply(&area_ev_lvl(15, "G1_town"), &r, &a);
        assert_eq!(t.view(&r, &a).area_level, Some(1));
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
    #[test] fn learned_character_takes_anonymous_progress() {
        let mut p = Progress::default();
        p.characters.insert(String::new(), CharProgress { cursor: c(2, 0), ..Default::default() });
        let (r, a) = fixture(); let mut t = Tracker::new(p, &r);
        assert!(t.learn_character("A", 37));
        assert_eq!((t.character(), t.cursor()), (Some("A".into()), c(2, 0)));
        assert_eq!(t.view(&r, &a).char_level, Some(37));
        assert!(!t.learn_character("A", 37));
    }
    #[test] fn learned_character_does_not_override_the_chosen_one() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&lvl("A", 2), &r, &a);
        assert!(t.learn_character("B", 9));
        assert_eq!(t.character(), Some("A".into()));
        assert_eq!(t.view(&r, &a).characters, vec!["A".to_string(), "B".to_string()]);
        assert!(t.select_character("B")); assert_eq!(t.view(&r, &a).char_level, Some(9));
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
        assert!(t.click_step(0, 0, ClickMode::Done, &r).is_err());
        t.apply(&area_ev("G1_2"), &r, &a);
        let v = t.view(&r, &a);
        assert_eq!((v.zone_name.as_str(), v.step_count), ("", 0));
    }

    fn k(area: &str, occ: usize, step: usize) -> StepKey { StepKey { area_id: area.into(), occurrence: occ, step } }
    fn done_of(t: &Tracker) -> Vec<String> { t.done().iter().map(StepKey::encode).collect() }

    #[test] fn step_key_roundtrip() {
        let key = StepKey { area_id: "G1_2".into(), occurrence: 1, step: 0 };
        assert_eq!(key.encode(), "G1_2#1:0");
        assert_eq!(StepKey::decode("G1_2#1:0"), Some(key));
        assert_eq!(StepKey::decode("lixo"), None); assert_eq!(StepKey::decode("A#x:1"), None);
    }
    #[test] fn old_progress_migrates_done_before_cursor() {
        let (r, _) = fixture(); let t = at(1, 1, &r);
        assert_eq!(t.cursor(), c(1, 1));
        assert_eq!(done_of(&t), ["G1_1#0:0", "G1_1#0:1", "G1_1#0:2", "G1_2#0:0"]);
    }
    #[test] fn saved_empty_done_is_not_remigrated() {
        let (r, _) = fixture();
        let ch: CharProgress = serde_json::from_str(r#"{"cursor":{"visit":1,"step":1},"done":[]}"#).unwrap();
        let mut p = Progress::default(); p.characters.insert(String::new(), ch);
        let t = Tracker::new(p, &r);
        assert!(t.done().is_empty()); assert_eq!(t.cursor(), c(1, 1));
    }
    #[test] fn done_json_is_string_list_and_skips_invalid() {
        let ch: CharProgress = serde_json::from_str(r#"{"done":["G1_1#0:0","lixo"]}"#).unwrap();
        assert_eq!(ch.done.as_ref().unwrap().len(), 1);
        assert!(serde_json::to_string(&ch).unwrap().contains(r#""done":["G1_1#0:0"]"#));
        let none: CharProgress = serde_json::from_str("{}").unwrap();
        assert_eq!(none.done, None);
        assert!(serde_json::to_string(&none).unwrap().contains(r#""done":null"#));
    }
    #[test] fn step_keys_count_occurrences() {
        let (r, _) = fixture(); let keys = step_keys(&r.visits());
        assert_eq!(keys.len(), 4);
        assert_eq!(keys[3], vec![k("G1_2", 1, 0), k("G1_2", 1, 1)]);
    }
    #[test] fn step_next_marks_current() {
        let (r, _) = fixture(); let mut t = at(0, 0, &r);
        assert!(t.step_next(&r)); assert_eq!(t.cursor(), c(0, 1)); assert_eq!(done_of(&t), ["G1_1#0:0"]);
    }
    #[test] fn step_next_on_last_step_goes_to_next_visit() {
        let (r, _) = fixture(); let mut t = at(0, 2, &r);
        assert!(t.step_next(&r)); assert_eq!(t.cursor(), c(1, 0));
    }
    #[test] fn step_next_across_visit_clears_off_route() {
        let (r, a) = fixture(); let mut t = at(0, 2, &r);
        t.apply(&area_ev_lvl(7, "Abyss_Hub"), &r, &a);
        let v = t.view(&r, &a); assert!(v.off_route.is_some());
        assert!(t.step_next(&r)); assert_eq!(t.cursor(), c(1, 0));
        let v = t.view(&r, &a); assert_eq!(v.off_route, None);
    }
    #[test] fn step_next_in_same_visit_keeps_off_route() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev_lvl(7, "Abyss_Hub"), &r, &a);
        assert!(t.step_next(&r)); assert_eq!(t.cursor(), c(0, 1));
        let v = t.view(&r, &a); assert!(v.off_route.is_some());
    }
    #[test] fn step_prev_unmarks_previous_in_visit() {
        let (r, _) = fixture(); let mut t = at(1, 1, &r);
        assert!(t.step_prev(&r)); assert_eq!(t.cursor(), c(1, 0));
        assert!(!t.done().contains(&k("G1_2", 0, 0)));
        assert!(!t.step_prev(&r));
    }
    #[test] fn apply_marks_skipped_steps_done() {
        let (r, a) = fixture(); let mut t = at(0, 1, &r);
        t.apply(&area_ev("G1_3"), &r, &a);
        assert_eq!(t.cursor(), c(2, 0));
        assert_eq!(done_of(&t), ["G1_1#0:0", "G1_1#0:1", "G1_1#0:2", "G1_2#0:0", "G1_2#0:1"]);
    }
    #[test] fn apply_keeps_unmarks_before_old_cursor() {
        let (r, a) = fixture(); let mut t = at(2, 0, &r);
        t.click_step(0, 0, ClickMode::Go, &r).unwrap();
        t.click_step(2, 0, ClickMode::Go, &r).unwrap();
        t.apply(&area_ev("G1_2"), &r, &a);
        assert_eq!(t.cursor(), c(3, 0));
        assert!(!t.done().contains(&k("G1_1", 0, 0)));
    }
    #[test] fn toggle_ahead_marks_without_moving_current() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.click_step(2, 0, ClickMode::Done, &r).unwrap();
        assert_eq!(t.cursor(), c(0, 0)); assert!(t.done().contains(&k("G1_3", 0, 0)));
        assert!(!t.view(&r, &a).steps[0].done);
    }
    #[test] fn completing_current_visit_by_click_advances() {
        let (r, _) = fixture(); let mut t = at(1, 0, &r);
        t.click_step(1, 1, ClickMode::DoneUpTo, &r).unwrap(); assert_eq!(t.cursor(), c(2, 0));
    }
    #[test] fn log_still_searches_forward_after_unmark() {
        let (r, a) = fixture(); let mut t = at(3, 0, &r);
        t.click_step(1, 0, ClickMode::DoneUpTo, &r).unwrap();
        t.apply(&area_ev("G1_2"), &r, &a);
        assert_eq!(t.cursor().visit, 3);
    }
    #[test] fn all_done_points_to_last_step() {
        let (r, _) = fixture(); let mut t = at(0, 0, &r);
        t.click_step(3, 1, ClickMode::DoneUpTo, &r).unwrap();
        assert_eq!(t.cursor(), c(3, 1)); assert!(!t.step_next(&r));
        assert!(t.step_prev(&r)); assert_eq!(t.cursor(), c(3, 1)); assert!(!t.done().contains(&k("G1_2", 1, 1)));
    }
    #[test] fn toggle_out_of_range_is_error() {
        let (r, _) = fixture(); let mut t = at(1, 1, &r);
        assert_eq!(t.click_step(4, 0, ClickMode::Done, &r), Err("passo fora da rota: visita 4, passo 0".into()));
        assert!(t.click_step(2, 1, ClickMode::Done, &r).is_err());
        assert_eq!(t.cursor(), c(1, 1));
    }
    #[test] fn toggle_to_other_visit_clears_off_route() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev_lvl(7, "Abyss_Hub"), &r, &a);
        assert_eq!(t.view(&r, &a).off_route, Some("Abyss_Hub".into()));
        t.click_step(0, 2, ClickMode::DoneUpTo, &r).unwrap();
        assert_eq!(t.cursor(), c(1, 0));
        let v = t.view(&r, &a); assert_eq!(v.off_route, None);
    }
    #[test] fn click_in_same_visit_advances_step() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        t.apply(&area_ev_lvl(3, "G1_1"), &r, &a);
        t.click_step(0, 0, ClickMode::Done, &r).unwrap();
        assert_eq!(t.cursor(), c(0, 1));
    }
    #[test] fn view_marks_done_steps() {
        let (r, a) = fixture(); let mut t = at(1, 0, &r);
        t.click_step(1, 1, ClickMode::Done, &r).unwrap();
        let v = t.view(&r, &a);
        assert_eq!(v.step_index, 0); assert!(v.steps[1].done); assert!(!v.steps[0].done);
    }
    #[test] fn first_character_adopts_anonymous_done() {
        let (r, a) = fixture(); let mut t = at(1, 0, &r);
        t.apply(&lvl("A", 2), &r, &a);
        assert!(t.progress().characters["A"].done.as_ref().unwrap().contains(&k("G1_1", 0, 2)));
    }

    #[test] fn go_reopens_clicked_and_later_steps() {
        let (r, _) = fixture(); let mut t = at(3, 0, &r);
        assert_eq!(t.click_step(1, 1, ClickMode::Go, &r), Ok(true));
        assert_eq!(t.cursor(), c(1, 1));
        assert_eq!(done_of(&t), ["G1_1#0:0", "G1_1#0:1", "G1_1#0:2", "G1_2#0:0"]);
        assert_eq!(t.progress().characters[""].anchor, anc("G1_2", 0));
        assert_eq!(t.click_step(1, 1, ClickMode::Go, &r), Ok(false));
    }
    #[test] fn go_ahead_keeps_earlier_steps_pending() {
        let (r, _) = fixture(); let mut t = at(0, 0, &r);
        t.click_step(1, 1, ClickMode::Go, &r).unwrap();
        assert_eq!(t.cursor(), c(1, 1)); assert!(t.done().is_empty());
        assert!(t.step_next(&r)); assert_eq!(t.cursor(), c(2, 0));
    }
    #[test] fn step_prev_after_go_goes_back() {
        let (r, _) = fixture(); let mut t = at(0, 0, &r);
        t.click_step(0, 2, ClickMode::Go, &r).unwrap();
        assert!(t.step_prev(&r)); assert_eq!(t.cursor(), c(0, 1));
    }
    #[test] fn done_click_never_unmarks() {
        let (r, _) = fixture(); let mut t = at(2, 0, &r);
        assert_eq!(t.click_step(0, 1, ClickMode::Done, &r), Ok(false));
        assert_eq!(t.click_step(1, 1, ClickMode::DoneUpTo, &r), Ok(false));
        assert!(t.done().contains(&k("G1_1", 0, 1)));
    }
    #[test] fn first_area_starts_a_new_character() {
        let (r, a) = fixture(); let mut t = Tracker::new(Progress::default(), &r);
        t.apply(&lvl("Velho", 30), &r, &a);
        t.apply(&area_ev("G1_3"), &r, &a);
        assert!(t.apply(&area_ev("G1_1"), &r, &a));
        assert_eq!((t.character(), t.cursor()), (None, c(0, 0)));
        assert!(t.done().is_empty()); assert_eq!(t.progress().last_character, None);
        t.apply(&lvl("Novo", 2), &r, &a);
        assert_eq!(t.character(), Some("Novo".into()));
        assert_eq!(t.progress().characters["Velho"].cursor, c(2, 0));
    }
    #[test] fn first_area_again_at_the_start_keeps_character() {
        let (r, a) = fixture(); let mut t = Tracker::new(Progress::default(), &r);
        t.apply(&lvl("A", 2), &r, &a);
        t.apply(&area_ev("G1_1"), &r, &a);
        assert_eq!(t.character(), Some("A".into()));
    }
    #[test] fn reused_name_with_lower_level_replaces_old_progress() {
        let (r, a) = fixture(); let mut t = Tracker::new(Progress::default(), &r);
        t.apply(&lvl("A", 30), &r, &a);
        t.apply(&area_ev("G1_3"), &r, &a);
        t.apply(&area_ev("G1_1"), &r, &a);
        t.apply(&lvl("A", 2), &r, &a);
        assert_eq!((t.cursor(), t.progress().characters["A"].level), (c(0, 0), Some(2)));
    }
    #[test] fn return_to_first_area_recovers_on_next_level_up() {
        let (r, a) = fixture(); let mut t = Tracker::new(Progress::default(), &r);
        t.apply(&lvl("A", 5), &r, &a);
        t.apply(&area_ev("G1_3"), &r, &a);
        t.apply(&area_ev("G1_1"), &r, &a);
        t.apply(&lvl("A", 6), &r, &a);
        assert_eq!((t.character(), t.cursor()), (Some("A".into()), c(2, 0)));
    }

    #[test] fn view_area_level_is_the_shown_zone() {
        let (r, a) = fixture(); let mut t = at(0, 0, &r);
        assert_eq!(t.view(&r, &a).area_level, Some(1));
        t.apply(&area_ev_lvl(7, "Abyss_Hub"), &r, &a);
        assert_eq!(t.view(&r, &a).area_level, Some(1));
    }

    #[test] fn anonymous_character_is_none() {
        let (r, _) = fixture(); assert_eq!(at(0, 0, &r).character(), None);
    }
}
