//! Download da rota e das áreas com ETag, limite de tamanho e validação antes de gravar o cache.
//! Sem Tauri.

use crate::data::{
    content_hash, embedded_hash, read_cache, validate_pair, write_cache, LoadedData, Meta,
    MAX_DATA_BYTES,
};
use crate::route::{Areas, Route};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq)]
pub enum UpdateOutcome {
    NotModified,
    SameAsLoaded,
    NewRoute { game_version: String },
}

pub fn update_notice(game_version: &str) -> String {
    format!("Rota atualizada (versão do jogo {game_version}); reinicie para aplicar")
}

fn file_url(base_url: &str, name: &str) -> String {
    format!("{}/{name}", base_url.trim_end_matches('/'))
}

enum Fetched {
    Body { text: String, etag: Option<String> },
    NotModified,
}

fn fetch_one(agent: &ureq::Agent, url: &str, etag: Option<&str>) -> Result<Fetched, String> {
    let mut req = agent.get(url);
    if let Some(e) = etag {
        req = req.header("If-None-Match", e);
    }
    let mut resp = req.call().map_err(|e| format!("falha ao baixar {url}: {e}"))?;
    match resp.status().as_u16() {
        200 => {
            let etag = resp
                .headers()
                .get("etag")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let text = resp
                .body_mut()
                .with_config()
                .limit(MAX_DATA_BYTES as u64)
                .read_to_string()
                .map_err(|e| format!("falha ao ler {url}: {e}"))?;
            Ok(Fetched::Body { text, etag })
        }
        304 if etag.is_some() => Ok(Fetched::NotModified),
        s => Err(format!("resposta inesperada ({s}) de {url}")),
    }
}

/// Par publicado, já validado, com a `Meta` a gravar no cache.
struct Published {
    route_json: String,
    areas_json: String,
    meta: Meta,
    route: Route,
    areas: Areas,
}

/// Busca o par publicado sem gravar nada. `None`: os dois responderam 304.
fn fetch_published(dir: &Path, base_url: &str, timeout: Duration) -> Result<Option<Published>, String> {
    // Mesmas condições de `load_data`: só assim o 304 duplo equivale a "igual ao que está em uso".
    let cached = read_cache(dir).filter(|c| {
        c.meta.embedded_hash == embedded_hash() && validate_pair(&c.route_json, &c.areas_json).is_ok()
    });
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .new_agent();

    let route_etag = cached.as_ref().and_then(|c| c.meta.route_etag.clone());
    let areas_etag = cached.as_ref().and_then(|c| c.meta.areas_etag.clone());
    let route = fetch_one(&agent, &file_url(base_url, "route.json"), route_etag.as_deref())?;
    let areas = fetch_one(&agent, &file_url(base_url, "areas.json"), areas_etag.as_deref())?;

    let (route_json, new_route_etag, areas_json, new_areas_etag) = match (route, areas) {
        (Fetched::NotModified, Fetched::NotModified) => return Ok(None),
        (r, a) => {
            let c = cached.as_ref();
            let (rt, re) = match r {
                Fetched::Body { text, etag } => (text, etag),
                Fetched::NotModified => (c.ok_or("304 sem cache")?.route_json.clone(), route_etag),
            };
            let (at, ae) = match a {
                Fetched::Body { text, etag } => (text, etag),
                Fetched::NotModified => (c.ok_or("304 sem cache")?.areas_json.clone(), areas_etag),
            };
            (rt, re, at, ae)
        }
    };

    let (route, areas) = validate_pair(&route_json, &areas_json)?;
    let fetched_at = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let meta = Meta {
        embedded_hash: embedded_hash(),
        route_etag: new_route_etag,
        areas_etag: new_areas_etag,
        fetched_at,
        game_version: route.game_version.clone(),
    };
    Ok(Some(Published { route_json, areas_json, meta, route, areas }))
}

fn save(dir: &Path, p: &Published) -> Result<(), String> {
    write_cache(dir, &p.route_json, &p.areas_json, &p.meta)
        .map_err(|e| format!("falha ao gravar o cache: {e}"))
}

/// Diz se o publicado difere do que está em uso. Nunca grava.
pub fn update_available(
    dir: &Path,
    base_url: &str,
    loaded_hash: &str,
    timeout: Duration,
) -> Result<bool, String> {
    Ok(fetch_published(dir, base_url, timeout)?
        .is_some_and(|p| content_hash(&p.route_json, &p.areas_json) != loaded_hash))
}

/// Baixa, valida e grava o publicado. `None`: é igual ao que está em uso.
pub fn download_update(
    dir: &Path,
    base_url: &str,
    loaded_hash: &str,
    timeout: Duration,
) -> Result<Option<LoadedData>, String> {
    let Some(p) = fetch_published(dir, base_url, timeout)? else {
        return Ok(None);
    };
    save(dir, &p)?;
    let hash = content_hash(&p.route_json, &p.areas_json);
    Ok((hash != loaded_hash).then(|| LoadedData {
        route: p.route,
        areas: p.areas,
        from_cache: true,
        content_hash: hash,
    }))
}

pub fn fetch_update(
    dir: &Path,
    base_url: &str,
    loaded_hash: &str,
    timeout: Duration,
) -> Result<UpdateOutcome, String> {
    let Some(p) = fetch_published(dir, base_url, timeout)? else {
        return Ok(UpdateOutcome::NotModified);
    };
    save(dir, &p)?;
    if content_hash(&p.route_json, &p.areas_json) == loaded_hash {
        Ok(UpdateOutcome::SameAsLoaded)
    } else {
        Ok(UpdateOutcome::NewRoute { game_version: p.meta.game_version })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{content_hash, embedded_hash, read_cache, write_cache, Meta, MAX_DATA_BYTES};
    use std::collections::HashMap;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const ROUTE: &str = include_str!("../tests/fixtures/route-sample.json");
    const AREAS: &str = include_str!("../tests/fixtures/areas-sample.json");
    const T: Duration = Duration::from_secs(5);

    struct Reply {
        status: u16,
        etag: Option<&'static str>,
        body: String,
        not_modified_if_etag: bool,
    }

    fn ok(etag: &'static str, body: &str) -> Reply {
        Reply { status: 200, etag: Some(etag), body: body.to_string(), not_modified_if_etag: false }
    }

    fn nm() -> Reply {
        Reply { status: 200, etag: None, body: String::new(), not_modified_if_etag: true }
    }

    fn fake_server(responses: HashMap<&'static str, Reply>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let log2 = log.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { continue };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 1024];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    }
                }
                let req = String::from_utf8_lossy(&buf).to_string();
                log2.lock().unwrap().push(req.clone());
                let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                let lower = req.to_lowercase();
                let resp = match responses.get(path.as_str()) {
                    None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".as_bytes().to_vec(),
                    Some(r) if r.not_modified_if_etag && lower.contains("if-none-match") => {
                        "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".as_bytes().to_vec()
                    }
                    Some(r) => {
                        let mut h = format!("HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n", r.status, r.body.len());
                        if let Some(e) = r.etag {
                            h.push_str(&format!("ETag: {e}\r\n"));
                        }
                        h.push_str("\r\n");
                        let mut v = h.into_bytes();
                        v.extend_from_slice(r.body.as_bytes());
                        v
                    }
                };
                let _ = s.write_all(&resp);
            }
        });
        (format!("http://127.0.0.1:{port}/data"), log)
    }

    fn server(route: Reply, areas: Reply) -> (String, Arc<Mutex<Vec<String>>>) {
        fake_server(HashMap::from([("/data/route.json", route), ("/data/areas.json", areas)]))
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("poe2-loader-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn meta(h: &str) -> Meta {
        Meta {
            embedded_hash: h.to_string(),
            route_etag: Some("\"r1\"".into()),
            areas_etag: Some("\"a1\"".into()),
            fetched_at: 1_700_000_000,
            game_version: "1.0.x".into(),
        }
    }

    fn seeded(name: &str, h: &str) -> PathBuf {
        let d = tmp(name);
        write_cache(&d, ROUTE, AREAS, &meta(h)).unwrap();
        d
    }

    fn assert_seeded(d: &PathBuf) {
        assert_eq!(fs::read_to_string(d.join("route.json")).unwrap(), ROUTE);
        assert_eq!(fs::read_to_string(d.join("areas.json")).unwrap(), AREAS);
        assert_eq!(read_cache(d).unwrap().meta, meta(&embedded_hash()));
    }

    #[test]
    fn first_download_writes_cache() {
        let d = tmp("first");
        let (base, _) = server(ok("\"r1\"", ROUTE), ok("\"a1\"", AREAS));
        let r = fetch_update(&d, &base, "x", T);
        assert_eq!(r, Ok(UpdateOutcome::NewRoute { game_version: "1.0.x".into() }));
        let c = read_cache(&d).unwrap();
        assert_eq!(c.route_json, ROUTE);
        assert_eq!(c.areas_json, AREAS);
        assert_eq!(c.meta.route_etag.as_deref(), Some("\"r1\""));
        assert_eq!(c.meta.areas_etag.as_deref(), Some("\"a1\""));
        assert_eq!(c.meta.embedded_hash, embedded_hash());
    }

    #[test]
    fn same_content_as_loaded_is_silent() {
        let d = tmp("same");
        let (base, _) = server(ok("\"r1\"", ROUTE), ok("\"a1\"", AREAS));
        let r = fetch_update(&d, &base, &content_hash(ROUTE, AREAS), T);
        assert_eq!(r, Ok(UpdateOutcome::SameAsLoaded));
    }

    #[test]
    fn not_modified_sends_etags_and_keeps_cache() {
        let d = seeded("nm", &embedded_hash());
        let (base, log) = server(nm(), nm());
        assert_eq!(fetch_update(&d, &base, "x", T), Ok(UpdateOutcome::NotModified));
        let reqs = log.lock().unwrap().join("\n").to_lowercase();
        assert!(reqs.contains("if-none-match: \"r1\""), "{reqs}");
        assert!(reqs.contains("if-none-match: \"a1\""), "{reqs}");
        assert_seeded(&d);
    }

    #[test]
    fn other_build_cache_sends_no_etag() {
        let d = seeded("other", "outra-build");
        let (base, log) = server(
            Reply { etag: Some("\"r1\""), body: ROUTE.into(), ..nm() },
            Reply { etag: Some("\"a1\""), body: AREAS.into(), ..nm() },
        );
        let r = fetch_update(&d, &base, "x", T);
        assert!(matches!(r, Ok(UpdateOutcome::NewRoute { .. })), "{r:?}");
        assert!(!log.lock().unwrap().join("\n").to_lowercase().contains("if-none-match"));
        assert_eq!(read_cache(&d).unwrap().meta.embedded_hash, embedded_hash());
    }

    #[test]
    fn route_new_areas_not_modified_combines_with_cache() {
        let d = seeded("combine", &embedded_hash());
        let mut v: serde_json::Value = serde_json::from_str(ROUTE).unwrap();
        v["acts"][0]["zones"][0]["steps"][0]["text"] = "Texto novo.".into();
        let new_route = v.to_string();
        let (base, _) = server(ok("\"r2\"", &new_route), nm());
        let r = fetch_update(&d, &base, "x", T);
        assert!(matches!(r, Ok(UpdateOutcome::NewRoute { .. })), "{r:?}");
        let c = read_cache(&d).unwrap();
        assert_eq!(c.route_json, new_route);
        assert_eq!(c.areas_json, AREAS);
        assert_eq!(c.meta.route_etag.as_deref(), Some("\"r2\""));
        assert_eq!(c.meta.areas_etag.as_deref(), Some("\"a1\""));
    }

    #[test]
    fn inconsistent_pair_keeps_cache() {
        let d = seeded("incons", &embedded_hash());
        let mut v: serde_json::Value = serde_json::from_str(ROUTE).unwrap();
        v["acts"][0]["zones"][1]["areaId"] = "G9_9".into();
        let (base, _) = server(ok("\"r2\"", &v.to_string()), nm());
        assert!(fetch_update(&d, &base, "x", T).is_err());
        assert_seeded(&d);
    }

    #[test]
    fn truncated_body_keeps_cache() {
        let d = seeded("trunc", &embedded_hash());
        let (base, _) = server(ok("\"r2\"", &ROUTE[..ROUTE.len() / 2]), nm());
        assert!(fetch_update(&d, &base, "x", T).is_err());
        assert_seeded(&d);
    }

    #[test]
    fn oversized_body_is_rejected() {
        let d = tmp("big");
        let (base, _) = server(ok("\"r1\"", &" ".repeat(MAX_DATA_BYTES + 1)), ok("\"a1\"", AREAS));
        assert!(fetch_update(&d, &base, "x", T).is_err());
        assert!(!d.join("route.json").exists());
    }

    #[test]
    fn server_error_is_rejected() {
        let d = tmp("500");
        let (base, _) = server(Reply { status: 500, etag: None, body: "erro".into(), not_modified_if_etag: false }, ok("\"a1\"", AREAS));
        assert!(fetch_update(&d, &base, "x", T).is_err());
        assert!(!d.join("meta.json").exists());
    }

    #[test]
    fn connection_refused_is_error() {
        let d = tmp("refused");
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        assert!(fetch_update(&d, &format!("http://127.0.0.1:{port}/data"), "x", T).is_err());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
    }

    #[test]
    fn silent_server_times_out() {
        let d = tmp("silent");
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for s in l.incoming().flatten() {
                held.push(s);
            }
        });
        let t = Instant::now();
        let r = fetch_update(&d, &format!("http://127.0.0.1:{port}/data"), "x", Duration::from_millis(300));
        assert!(r.is_err());
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    }

    #[test]
    fn check_reports_difference_without_writing() {
        let d = tmp("check-new");
        let (base, _) = server(ok("\"r1\"", ROUTE), ok("\"a1\"", AREAS));
        assert_eq!(update_available(&d, &base, "x", T), Ok(true));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
    }

    #[test]
    fn check_same_content_is_false() {
        let d = tmp("check-same");
        let (base, _) = server(ok("\"r1\"", ROUTE), ok("\"a1\"", AREAS));
        assert_eq!(update_available(&d, &base, &content_hash(ROUTE, AREAS), T), Ok(false));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
    }

    #[test]
    fn check_not_modified_is_false() {
        let d = seeded("check-nm", &embedded_hash());
        let (base, log) = server(nm(), nm());
        assert_eq!(update_available(&d, &base, "x", T), Ok(false));
        let reqs = log.lock().unwrap().join("\n").to_lowercase();
        assert!(reqs.contains("if-none-match: \"r1\""), "{reqs}");
        assert!(reqs.contains("if-none-match: \"a1\""), "{reqs}");
        assert_seeded(&d);
    }

    #[test]
    fn check_invalid_pair_is_error_and_keeps_cache() {
        let d = seeded("check-incons", &embedded_hash());
        let mut v: serde_json::Value = serde_json::from_str(ROUTE).unwrap();
        v["acts"][0]["zones"][1]["areaId"] = "G9_9".into();
        let (base, _) = server(ok("\"r2\"", &v.to_string()), nm());
        assert!(update_available(&d, &base, "x", T).is_err());
        assert_seeded(&d);
    }

    #[test]
    fn download_writes_cache_and_returns_data() {
        let d = tmp("down-new");
        let (base, _) = server(ok("\"r1\"", ROUTE), ok("\"a1\"", AREAS));
        let l = download_update(&d, &base, "x", T).unwrap().expect("há rota nova");
        assert_eq!(l.route.visits().len(), 5);
        assert!(l.from_cache);
        assert_eq!(l.content_hash, content_hash(ROUTE, AREAS));
        let c = read_cache(&d).unwrap();
        assert_eq!(c.route_json, ROUTE);
        assert_eq!(c.areas_json, AREAS);
        assert_eq!(c.meta.route_etag.as_deref(), Some("\"r1\""));
        assert_eq!(c.meta.embedded_hash, embedded_hash());
    }

    #[test]
    fn download_failure_keeps_cache() {
        let d = seeded("down-500", &embedded_hash());
        let (base, _) = server(Reply { status: 500, etag: None, body: "erro".into(), not_modified_if_etag: false }, nm());
        assert!(download_update(&d, &base, "x", T).is_err());
        assert_seeded(&d);
    }

    #[test]
    fn download_same_content_is_none() {
        let d = tmp("down-same");
        let (base, _) = server(ok("\"r1\"", ROUTE), ok("\"a1\"", AREAS));
        let r = download_update(&d, &base, &content_hash(ROUTE, AREAS), T);
        assert!(matches!(r, Ok(None)));
    }

    #[test]
    fn update_notice_text() {
        assert_eq!(update_notice("1.0.0.5.3"), "Rota atualizada (versão do jogo 1.0.0.5.3); reinicie para aplicar");
    }

    #[test]
    fn file_url_trims_slash() {
        assert_eq!(file_url("http://x/data/", "route.json"), "http://x/data/route.json");
    }
}
