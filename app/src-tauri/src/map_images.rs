//! Download, cache e estado da imagem de layout. Sem Tauri.

use crate::data::fnv1a64;
use crate::map::{MapRequest, MapView};
use crate::storage::write_atomic;
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

pub const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_SIGNATURE: &[u8] = b"\xff\xd8\xff";

#[derive(Debug, Clone, PartialEq)]
pub enum ImageState {
    Loading,
    Ready(PathBuf),
    Unavailable,
}

fn is_image(head: &[u8]) -> bool {
    head.starts_with(PNG_SIGNATURE) || head.starts_with(JPEG_SIGNATURE)
}

fn cache_path(dir: &Path, url: &str) -> PathBuf {
    let extension = if url.to_ascii_lowercase().ends_with(".png") { "png" } else { "jpg" };
    dir.join(format!("{:016x}.{extension}", fnv1a64(url.as_bytes())))
}

/// Confere só o tamanho e a assinatura.
fn is_valid_file(path: &Path) -> std::io::Result<bool> {
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > MAX_IMAGE_BYTES {
        return Ok(false);
    }
    let mut head = Vec::new();
    file.take(PNG_SIGNATURE.len() as u64).read_to_end(&mut head)?;
    Ok(is_image(&head))
}

/// Imagem já no cache. Apaga o arquivo inválido.
pub fn cached(dir: &Path, url: &str) -> Option<PathBuf> {
    let path = cache_path(dir, url);
    match is_valid_file(&path) {
        Ok(true) => Some(path),
        Ok(false) => {
            let _ = fs::remove_file(&path);
            None
        }
        Err(_) => None,
    }
}

/// Do cache ou da rede. Só grava uma resposta 200 inteira, dentro do limite e com assinatura de imagem.
pub fn fetch_image(dir: &Path, url: &str, timeout: Duration) -> Result<PathBuf, String> {
    if let Some(path) = cached(dir, url) {
        return Ok(path);
    }
    // Sem redirects: o host é fixo.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .new_agent();
    let mut resp = agent.get(url).call().map_err(|e| format!("falha ao baixar {url}: {e}"))?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("resposta inesperada ({status}) de {url}"));
    }
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_IMAGE_BYTES)
        .read_to_vec()
        .map_err(|e| format!("falha ao ler {url}: {e}"))?;
    if !is_image(&bytes) {
        return Err(format!("{url} não é uma imagem PNG ou JPEG"));
    }
    let path = cache_path(dir, url);
    write_atomic(&path, &bytes).map_err(|e| format!("falha ao gravar o cache de {url}: {e}"))?;
    Ok(path)
}

/// Atende os pedidos até o `Sender` sumir. Um pedido mais novo substitui o em andamento; só a
/// imagem exibida é relatada, e uma falha encerra o pedido.
pub fn run_queue(
    rx: Receiver<MapRequest>,
    dir: &Path,
    timeout: Duration,
    mut report: impl FnMut(&str, ImageState),
) {
    while let Ok(mut req) = rx.recv() {
        let mut next = 0;
        loop {
            if let Some(newer) = rx.try_iter().last() {
                req = newer;
                next = 0;
            }
            let Some(url) = req.urls.get(next) else { break };
            next += 1;
            let shown = req.show.as_ref() == Some(url);
            if shown && cached(dir, url).is_none() {
                report(url, ImageState::Loading);
            }
            match fetch_image(dir, url, timeout) {
                Ok(path) => {
                    if shown {
                        report(url, ImageState::Ready(path));
                    }
                }
                Err(e) => {
                    eprintln!("imagem de layout: {e}");
                    if shown {
                        report(url, ImageState::Unavailable);
                    }
                    break;
                }
            }
        }
    }
}

/// O que a janela de mapa deve mostrar: a imagem desejada e o estado dela.
pub struct MapDisplay {
    wanted: Option<String>,
    state: ImageState,
    revision: u64,
    tx: Sender<MapRequest>,
}

impl MapDisplay {
    pub fn new(tx: Sender<MapRequest>) -> Self {
        Self { wanted: None, state: ImageState::Loading, revision: 0, tx }
    }

    pub fn request(&mut self, req: MapRequest) {
        if self.wanted != req.show {
            self.wanted = req.show.clone();
            self.state = ImageState::Loading;
        }
        if self.tx.send(req).is_err() {
            eprintln!("fila de imagens fechada; pedido perdido");
        }
    }

    /// `false`, sem efeito, se `url` não é a desejada.
    pub fn set(&mut self, url: &str, state: ImageState) -> bool {
        let is_wanted = self.wanted.as_deref() == Some(url);
        if is_wanted {
            self.state = state;
        }
        is_wanted
    }

    pub fn payload(&mut self, view: MapView) -> MapPayload {
        self.revision += 1;
        let (status, image_path) = match &view.image {
            None => (ImageStatus::Empty, None),
            Some(image) if self.wanted.as_ref() == Some(&image.url) => match &self.state {
                ImageState::Loading => (ImageStatus::Loading, None),
                ImageState::Ready(path) => (ImageStatus::Ready, Some(path.clone())),
                ImageState::Unavailable => (ImageStatus::Unavailable, None),
            },
            Some(_) => (ImageStatus::Loading, None),
        };
        let (credit, outdated) =
            view.image.map_or((String::new(), false), |image| (image.credit, image.outdated));
        MapPayload {
            revision: self.revision,
            visible: view.visible,
            edit_mode: view.edit_mode,
            opacity: view.opacity,
            index: view.index,
            count: view.count,
            hotkey: view.hotkey,
            credit,
            outdated,
            status,
            image_path,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapPayload {
    pub revision: u64,
    pub visible: bool,
    pub edit_mode: bool,
    pub opacity: f64,
    pub index: usize,
    pub count: usize,
    pub hotkey: String,
    pub credit: String,
    pub outdated: bool,
    pub status: ImageStatus,
    pub image_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageStatus {
    Empty,
    Loading,
    Ready,
    Unavailable,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::LayoutImage;
    use crate::map::{MapRequest, MapView};
    use std::collections::HashMap;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const T: Duration = Duration::from_secs(5);
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimagem";
    const JPEG: &[u8] = b"\xff\xd8\xff\xe0imagem";

    #[derive(Clone)]
    struct Reply {
        status: u16,
        body: Vec<u8>,
        /// `None`: o tamanho real do corpo.
        length: Option<usize>,
        location: Option<String>,
    }

    fn ok(body: &[u8]) -> Reply {
        Reply { status: 200, body: body.to_vec(), length: None, location: None }
    }

    fn status(status: u16) -> Reply {
        Reply { status, ..ok(b"erro") }
    }

    struct Server {
        base: String,
        replies: Arc<Mutex<HashMap<String, Reply>>>,
        paths: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        fn new(replies: &[(&str, Reply)]) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let replies: HashMap<String, Reply> =
                replies.iter().map(|(p, r)| (p.to_string(), r.clone())).collect();
            let replies = Arc::new(Mutex::new(replies));
            let paths = Arc::new(Mutex::new(Vec::new()));
            let (replies2, paths2) = (replies.clone(), paths.clone());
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
                    let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                    paths2.lock().unwrap().push(path.clone());
                    let r = replies2.lock().unwrap().get(&path).cloned().unwrap_or_else(|| status(404));
                    let mut h = format!(
                        "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                        r.status,
                        r.length.unwrap_or(r.body.len())
                    );
                    if let Some(l) = &r.location {
                        h.push_str(&format!("Location: {l}\r\n"));
                    }
                    h.push_str("\r\n");
                    let _ = s.write_all(h.as_bytes());
                    let _ = s.write_all(&r.body);
                }
            });
            Server { base: format!("http://127.0.0.1:{port}"), replies, paths }
        }

        fn url(&self, path: &str) -> String {
            format!("{}{path}", self.base)
        }

        fn set(&self, path: &str, r: Reply) {
            self.replies.lock().unwrap().insert(path.to_string(), r);
        }

        fn paths(&self) -> Vec<String> {
            self.paths.lock().unwrap().clone()
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("poe2-map-images-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn files(d: &Path) -> usize {
        fs::read_dir(d).unwrap().count()
    }

    #[test]
    fn downloads_then_hits_the_cache() {
        let d = tmp("hit");
        let s = Server::new(&[("/c1/a.png", ok(PNG)), ("/c2/a.png", ok(PNG)), ("/c1/b.jpg", ok(JPEG))]);
        let first = fetch_image(&d, &s.url("/c1/a.png"), T).unwrap();
        assert_eq!(fs::read(&first).unwrap(), PNG);
        assert_eq!(fetch_image(&d, &s.url("/c1/a.png"), T).unwrap(), first);
        assert_eq!(s.paths().len(), 1);
        assert_eq!(cached(&d, &s.url("/c1/a.png")), Some(first.clone()));

        let jpeg = fetch_image(&d, &s.url("/c1/b.jpg"), T).unwrap();
        assert_eq!(fs::read(&jpeg).unwrap(), JPEG);
        assert_eq!(jpeg.extension().unwrap(), "jpg");
        assert_eq!(first.extension().unwrap(), "png");

        let other = fetch_image(&d, &s.url("/c2/a.png"), T).unwrap();
        assert_ne!(other, first);
        assert!(!first.file_name().unwrap().to_str().unwrap().starts_with('.'));
    }

    #[test]
    fn bad_responses_leave_no_file() {
        let d = tmp("bad");
        let mut big = PNG.to_vec();
        big.resize(MAX_IMAGE_BYTES as usize + 1, 0);
        let s = Server::new(&[
            ("/html.png", ok(b"<!DOCTYPE html><html></html>")),
            ("/empty.png", ok(b"")),
            ("/missing.png", status(404)),
            ("/moved.png", Reply { location: Some("/good.png".into()), ..status(302) }),
            ("/good.png", ok(PNG)),
            ("/cut.png", Reply { length: Some(PNG.len() + 100), ..ok(PNG) }),
            ("/big.png", ok(&big)),
        ]);
        for path in ["/html.png", "/empty.png", "/missing.png", "/moved.png", "/cut.png", "/big.png"] {
            assert!(fetch_image(&d, &s.url(path), T).is_err(), "{path}");
            assert_eq!(files(&d), 0, "{path}");
        }
        assert!(!s.paths().contains(&"/good.png".to_string()));
    }

    #[test]
    fn invalid_cache_file_is_replaced_once() {
        let d = tmp("invalid");
        let s = Server::new(&[("/a.png", ok(PNG))]);
        let path = fetch_image(&d, &s.url("/a.png"), T).unwrap();

        fs::write(&path, b"lixo").unwrap();
        assert_eq!(fetch_image(&d, &s.url("/a.png"), T).unwrap(), path);
        assert_eq!(fs::read(&path).unwrap(), PNG);
        assert_eq!(s.paths().len(), 2);

        fs::write(&path, b"lixo").unwrap();
        s.set("/a.png", ok(b"lixo"));
        assert!(fetch_image(&d, &s.url("/a.png"), T).is_err());
        assert_eq!(s.paths().len(), 3);
        assert!(!path.exists());
    }

    #[test]
    fn offline_and_silent_servers_fail_in_time() {
        let d = tmp("offline");
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        assert!(fetch_image(&d, &format!("http://127.0.0.1:{port}/a.png"), T).is_err());

        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for s in l.incoming().flatten() {
                held.push(s);
            }
        });
        let t = Instant::now();
        let url = format!("http://127.0.0.1:{port}/a.png");
        assert!(fetch_image(&d, &url, Duration::from_millis(300)).is_err());
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
        assert_eq!(files(&d), 0);
    }

    fn request(s: &Server, show: &str, paths: &[&str]) -> MapRequest {
        MapRequest { show: Some(s.url(show)), urls: paths.iter().map(|p| s.url(p)).collect() }
    }

    /// Enfileira os pedidos, solta o `Sender` e devolve os relatos da fila.
    fn run(d: &Path, requests: Vec<MapRequest>) -> Vec<(String, ImageState)> {
        let (tx, rx) = channel();
        for r in requests {
            tx.send(r).unwrap();
        }
        drop(tx);
        let mut reports = Vec::new();
        run_queue(rx, d, T, |url, state| reports.push((url.to_string(), state)));
        reports
    }

    fn ready(d: &Path, url: &str) -> ImageState {
        ImageState::Ready(cached(d, url).expect("no cache"))
    }

    #[test]
    fn queue_reports_only_the_shown_image() {
        let d = tmp("queue");
        let s = Server::new(&[("/a.png", ok(PNG)), ("/b.png", ok(PNG))]);
        let reports = run(&d, vec![request(&s, "/a.png", &["/a.png", "/b.png"])]);
        let a = s.url("/a.png");
        assert_eq!(reports, [(a.clone(), ImageState::Loading), (a.clone(), ready(&d, &a))]);
        assert!(cached(&d, &s.url("/b.png")).is_some());

        let reports = run(&d, vec![request(&s, "/a.png", &["/a.png", "/b.png"])]);
        assert_eq!(reports, [(a.clone(), ready(&d, &a))]);
        assert_eq!(s.paths(), ["/a.png", "/b.png"]);
    }

    #[test]
    fn queue_failure_stops_the_request_and_can_retry() {
        let d = tmp("retry");
        let s = Server::new(&[("/a.png", status(500)), ("/b.png", ok(PNG))]);
        let a = s.url("/a.png");
        let reports = run(&d, vec![request(&s, "/a.png", &["/a.png", "/b.png"])]);
        assert_eq!(reports, [(a.clone(), ImageState::Loading), (a.clone(), ImageState::Unavailable)]);
        assert_eq!(s.paths(), ["/a.png"]);

        s.set("/a.png", ok(PNG));
        let reports = run(&d, vec![request(&s, "/a.png", &["/a.png", "/b.png"])]);
        assert_eq!(reports.last(), Some(&(a.clone(), ready(&d, &a))));
    }

    #[test]
    fn newest_request_wins() {
        let d = tmp("newest");
        let s = Server::new(&[("/a.png", ok(PNG)), ("/b.png", ok(PNG))]);
        let reports = run(&d, vec![request(&s, "/a.png", &["/a.png"]), request(&s, "/b.png", &["/b.png"])]);
        let b = s.url("/b.png");
        assert_eq!(reports, [(b.clone(), ImageState::Loading), (b.clone(), ready(&d, &b))]);
        assert_eq!(s.paths(), ["/b.png"]);
    }

    fn wanted(url: &str) -> MapRequest {
        MapRequest { show: Some(url.to_string()), urls: vec![url.to_string()] }
    }

    fn view(url: Option<&str>) -> MapView {
        MapView {
            visible: true,
            edit_mode: false,
            opacity: 0.8,
            index: 0,
            count: 1,
            hotkey: "F8".to_string(),
            image: url.map(|u| LayoutImage { url: u.to_string(), credit: "Autor".to_string(), outdated: true }),
        }
    }

    #[test]
    fn late_result_does_not_change_the_screen() {
        let (tx, rx) = channel();
        let mut m = MapDisplay::new(tx);
        m.request(wanted("a"));
        m.request(wanted("b"));
        assert_eq!(rx.try_iter().count(), 2);
        assert!(!m.set("a", ImageState::Ready("a.png".into())));
        let p = m.payload(view(Some("b")));
        assert_eq!((p.status, p.image_path), (ImageStatus::Loading, None));

        assert!(m.set("b", ImageState::Ready("b.png".into())));
        let p = m.payload(view(Some("b")));
        assert_eq!((p.status, p.image_path), (ImageStatus::Ready, Some("b.png".into())));

        // A mesma URL de novo mantém o estado.
        m.request(wanted("b"));
        assert_eq!(m.payload(view(Some("b"))).status, ImageStatus::Ready);
    }

    #[test]
    fn payload_never_mixes_images() {
        let (tx, _rx) = channel();
        let mut m = MapDisplay::new(tx);
        m.request(wanted("a"));
        assert!(m.set("a", ImageState::Ready("a.png".into())));

        let other = m.payload(view(Some("b")));
        assert_eq!(other.status, ImageStatus::Loading);
        assert_eq!(other.image_path, None);

        let empty = m.payload(view(None));
        assert_eq!(empty.status, ImageStatus::Empty);
        assert_eq!((empty.credit.as_str(), empty.outdated, &empty.image_path), ("", false, &None));
        assert!(empty.revision > other.revision);

        assert!(m.set("a", ImageState::Unavailable));
        assert_eq!(m.payload(view(Some("a"))).status, ImageStatus::Unavailable);

        let json = serde_json::to_value(&other).unwrap();
        assert_eq!(json["editMode"], false);
        assert!(json.as_object().unwrap().contains_key("imagePath"));
        assert_eq!(json["status"], "loading");
    }
}
