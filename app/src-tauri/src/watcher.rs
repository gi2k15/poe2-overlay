//! Thread que procura e acompanha o Client.txt, enviando cada linha ao núcleo.

use crate::core::{AppCore, LogStatus};
use crate::log::discover::{default_steam_roots, find_client_txt};
use crate::log::tail::LogTail;
use crate::log::LogHistory;
use crate::run_effects;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

const SEARCH_EVERY: Duration = Duration::from_secs(5);
const POLL_EVERY: Duration = Duration::from_millis(250);

pub fn spawn_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        // Uma panic em on_log_line/run_effects não pode matar o watcher em silêncio.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| watch_loop(&app)));
        if r.is_err() {
            eprintln!("panic no watcher do log; recomeçando a busca");
            std::thread::sleep(SEARCH_EVERY);
        }
    });
}

fn with_core<R>(app: &AppHandle, f: impl FnOnce(&mut AppCore) -> R) -> R {
    let state = app.state::<Mutex<AppCore>>();
    let mut core = state.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut core)
}

fn watch_loop(app: &AppHandle) {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    let roots = default_steam_roots(&home);
    loop {
        let manual = with_core(app, |c| c.config.log_path.clone());
        let found = find_client_txt(manual.as_deref(), &roots);
        let mut history = LogHistory::default();
        let opened = found.and_then(|p| match LogTail::open_after_history(p.clone(), |line| history.observe(line)) {
            Ok(t) => Some((p, t)),
            Err(e) => {
                eprintln!("não foi possível abrir {}: {e}", p.display());
                None
            }
        });
        let Some((path, mut tail)) = opened else {
            let effects = with_core(app, |c| c.set_log_status(LogStatus::NotFound { manual }));
            run_effects(app, effects);
            std::thread::sleep(SEARCH_EVERY);
            continue;
        };
        let effects = with_core(app, |c| c.on_log_opened(path, history));
        run_effects(app, effects);
        loop {
            match tail.poll() {
                Ok(lines) => {
                    for line in lines {
                        let effects = with_core(app, |c| c.on_log_line(&line));
                        run_effects(app, effects);
                    }
                }
                Err(e) => {
                    eprintln!("erro ao ler o log: {e}");
                    let effects = with_core(app, |c| c.set_log_status(LogStatus::Searching));
                    run_effects(app, effects);
                    break;
                }
            }
            std::thread::sleep(POLL_EVERY);
        }
        std::thread::sleep(SEARCH_EVERY);
    }
}
