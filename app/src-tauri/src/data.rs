//! Escolha e validação dos dados da rota (cache baixado ou embutido). Sem rede e sem Tauri.
use crate::route::{
    parse_areas, parse_route, Areas, Route, EMBEDDED_AREAS_JSON, EMBEDDED_ROUTE_JSON,
};
use crate::storage::write_atomic;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_DATA_BYTES: usize = 5 * 1024 * 1024;

/// FNV-1a de 64 bits.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Hash do par de arquivos; o byte 0 separa os dois textos.
pub fn content_hash(route_json: &str, areas_json: &str) -> String {
    let mut buf = Vec::with_capacity(route_json.len() + areas_json.len() + 1);
    buf.extend_from_slice(route_json.as_bytes());
    buf.push(0u8);
    buf.extend_from_slice(areas_json.as_bytes());
    format!("{:016x}", fnv1a64(&buf))
}

pub fn embedded_hash() -> String {
    content_hash(EMBEDDED_ROUTE_JSON, EMBEDDED_AREAS_JSON)
}

pub fn validate_pair(route_json: &str, areas_json: &str) -> Result<(Route, Areas), String> {
    if route_json.len() > MAX_DATA_BYTES {
        return Err("route.json grande demais".to_string());
    }
    if areas_json.len() > MAX_DATA_BYTES {
        return Err("areas.json grande demais".to_string());
    }
    let route = parse_route(route_json).map_err(|e| format!("route.json inválido: {e}"))?;
    let areas = parse_areas(areas_json).map_err(|e| format!("areas.json inválido: {e}"))?;
    if route.acts.is_empty() {
        return Err("route.json sem atos".to_string());
    }
    for (_, v) in route.visits() {
        for id in std::iter::once(&v.area_id).chain(v.alt_area_ids.iter()) {
            if areas.get(id).is_none() {
                return Err(format!("a área {id} da rota não existe em areas.json"));
            }
        }
    }
    // Rota antiga (passos `buff` em vez de `reward`): não entra no cache, senão uma build nova
    // que abre antes do push do main regravaria a rota velha por cima da embutida.
    if route.visits().iter().any(|(_, v)| v.steps.iter().any(|s| s.kind == "buff")) {
        return Err("route.json no formato antigo (passos buff); use reward".to_string());
    }
    Ok((route, areas))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub embedded_hash: String,
    pub route_etag: Option<String>,
    pub areas_etag: Option<String>,
    /// Segundos Unix.
    pub fetched_at: u64,
    pub game_version: String,
}

pub struct CachedPair {
    pub route_json: String,
    pub areas_json: String,
    pub meta: Meta,
}

fn read_limited(path: &Path) -> Option<String> {
    let len = std::fs::metadata(path).ok()?.len();
    if len > MAX_DATA_BYTES as u64 {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

pub fn read_cache(dir: &Path) -> Option<CachedPair> {
    let route_json = read_limited(&dir.join("route.json"))?;
    let areas_json = read_limited(&dir.join("areas.json"))?;
    let meta_json = read_limited(&dir.join("meta.json"))?;
    let meta = serde_json::from_str(&meta_json).ok()?;
    Some(CachedPair { route_json, areas_json, meta })
}

pub fn write_cache(dir: &Path, route_json: &str, areas_json: &str, meta: &Meta) -> std::io::Result<()> {
    write_atomic(&dir.join("areas.json"), areas_json.as_bytes())?;
    write_atomic(&dir.join("route.json"), route_json.as_bytes())?;
    let m = serde_json::to_string_pretty(meta).map_err(std::io::Error::other)?;
    write_atomic(&dir.join("meta.json"), m.as_bytes())
}

pub struct LoadedData {
    pub route: Route,
    pub areas: Areas,
    pub from_cache: bool,
    pub content_hash: String,
}

fn try_cache(dir: &Path) -> Option<LoadedData> {
    let c = read_cache(dir)?;
    if c.meta.embedded_hash != embedded_hash() {
        eprintln!("cache de dados ignorado: veio de outra build");
        return None;
    }
    match validate_pair(&c.route_json, &c.areas_json) {
        Ok((route, areas)) => Some(LoadedData {
            route,
            areas,
            from_cache: true,
            content_hash: content_hash(&c.route_json, &c.areas_json),
        }),
        Err(e) => {
            eprintln!("cache de dados ignorado: {e}");
            None
        }
    }
}

pub fn load_data(dir: &Path, auto_update: bool) -> LoadedData {
    if auto_update {
        if let Some(l) = try_cache(dir) {
            return l;
        }
    }
    let (route, areas) = validate_pair(EMBEDDED_ROUTE_JSON, EMBEDDED_AREAS_JSON)
        .expect("dados embutidos inválidos");
    LoadedData { route, areas, from_cache: false, content_hash: embedded_hash() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const ROUTE: &str = include_str!("../tests/fixtures/route-sample.json");
    const AREAS: &str = include_str!("../tests/fixtures/areas-sample.json");

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("poe2-data-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn meta(h: &str) -> Meta {
        Meta { embedded_hash: h.to_string(), route_etag: Some("\"r1\"".into()), areas_etag: None, fetched_at: 1_700_000_000, game_version: "1.0.x".into() }
    }

    fn edited_route(f: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut v: serde_json::Value = serde_json::from_str(ROUTE).unwrap();
        f(&mut v);
        v.to_string()
    }

    #[test] fn fnv_known_vectors() { assert_eq!(fnv1a64(b""), 0xcbf29ce484222325); assert_eq!(fnv1a64(b"a"), 0xaf63dc4c8601ec8c); }
    #[test] fn content_hash_separates_files() { assert_ne!(content_hash("ab", "c"), content_hash("a", "bc")); assert_eq!(content_hash("a", "b").len(), 16); }
    #[test] fn embedded_pair_is_valid() { assert!(validate_pair(EMBEDDED_ROUTE_JSON, EMBEDDED_AREAS_JSON).is_ok()); }
    #[test] fn sample_pair_is_valid() { assert_eq!(validate_pair(ROUTE, AREAS).unwrap().0.visits().len(), 5); }
    #[test] fn validate_rejects_truncated_route() { assert!(validate_pair(&ROUTE[..ROUTE.len() / 2], AREAS).is_err()); }
    #[test] fn validate_rejects_invalid_areas() { assert!(validate_pair(ROUTE, "{}").is_err()); }
    #[test] fn validate_rejects_empty_acts() { let r = edited_route(|v| v["acts"] = serde_json::json!([])); assert!(validate_pair(&r, AREAS).is_err()); }
    #[test] fn validate_rejects_unknown_area() { let r = edited_route(|v| v["acts"][0]["zones"][1]["areaId"] = "G9_9".into()); let err = validate_pair(&r, AREAS).err().unwrap(); assert!(err.contains("G9_9"), "{err}"); }
    #[test] fn validate_rejects_unknown_alt_area() { let r = edited_route(|v| v["acts"][0]["zones"][1]["altAreaIds"] = serde_json::json!(["G9_8"])); let err = validate_pair(&r, AREAS).err().unwrap(); assert!(err.contains("G9_8"), "{err}"); }
    #[test] fn validate_rejects_old_buff_step_format() {
        let r = edited_route(|v| v["acts"][0]["zones"][0]["steps"][0]["kind"] = "buff".into());
        let err = validate_pair(&r, AREAS).err().unwrap();
        assert!(err.contains("buff"), "{err}");
    }
    #[test] fn validate_rejects_oversize() { assert!(validate_pair(&" ".repeat(MAX_DATA_BYTES + 1), AREAS).is_err()); }

    #[test]
    fn cache_roundtrip() {
        let d = tmp("roundtrip");
        let m = meta("abc");
        write_cache(&d, ROUTE, AREAS, &m).unwrap();
        let c = read_cache(&d).unwrap();
        assert_eq!(c.route_json, ROUTE);
        assert_eq!(c.areas_json, AREAS);
        assert_eq!(c.meta, m);
        let sobras = fs::read_dir(&d).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "tmp")).count();
        assert_eq!(sobras, 0);
    }

    #[test] fn load_data_without_cache_uses_embedded() { let d = tmp("none"); let l = load_data(&d, true); assert!(!l.from_cache); assert_eq!(l.content_hash, embedded_hash()); }
    #[test] fn load_data_uses_valid_cache() { let d = tmp("valid"); write_cache(&d, ROUTE, AREAS, &meta(&embedded_hash())).unwrap(); let l = load_data(&d, true); assert!(l.from_cache); assert_eq!(l.route.visits().len(), 5); assert_eq!(l.content_hash, content_hash(ROUTE, AREAS)); }
    #[test] fn load_data_ignores_cache_from_other_build() { let d = tmp("other"); write_cache(&d, ROUTE, AREAS, &meta("outra-build")).unwrap(); assert!(!load_data(&d, true).from_cache); }
    #[test] fn load_data_ignores_cache_when_auto_update_off() { let d = tmp("off"); write_cache(&d, ROUTE, AREAS, &meta(&embedded_hash())).unwrap(); assert!(!load_data(&d, false).from_cache); }

    #[test]
    fn load_data_ignores_invalid_cache() {
        let truncated = &ROUTE[..ROUTE.len() / 2];
        let d = tmp("invalid-route");
        write_cache(&d, truncated, AREAS, &meta(&embedded_hash())).unwrap();
        assert!(!load_data(&d, true).from_cache);
        assert_eq!(fs::read_to_string(d.join("route.json")).unwrap(), truncated);

        let d = tmp("invalid-areas");
        write_cache(&d, ROUTE, AREAS, &meta(&embedded_hash())).unwrap();
        fs::remove_file(d.join("areas.json")).unwrap();
        assert!(!load_data(&d, true).from_cache);

        let d = tmp("invalid-meta");
        write_cache(&d, ROUTE, AREAS, &meta(&embedded_hash())).unwrap();
        fs::write(d.join("meta.json"), "{").unwrap();
        assert!(!load_data(&d, true).from_cache);
    }
}
