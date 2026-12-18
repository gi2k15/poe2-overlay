//! Detecção da janela ativa (X11/XWayland) para mostrar o overlay só com o jogo em foco.

use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, Window};
use x11rb::rust_connection::RustConnection;

const GAME_CLASS: &str = "steam_app_2694490";
const GAME_TITLE: &str = "Path of Exile 2";
const OWN_CLASS: &str = "poe2-overlay";
const POLL: Duration = Duration::from_millis(300);

/// `class` é o `WM_CLASS` (partes separadas por NUL ou espaço). Verdadeiro para o jogo
/// ou para o próprio app (o guia completo mantém o overlay visível).
pub fn is_game_active(class: &str, title: &str) -> bool {
    class.contains(GAME_CLASS)
        || title == GAME_TITLE
        || class.split(|c: char| c == '\0' || c.is_whitespace()).any(|p| p == OWN_CLASS)
}

struct Atoms {
    active: Atom,
    net_wm_name: Atom,
    utf8: Atom,
}

fn intern(conn: &RustConnection, name: &str) -> Result<Atom, Box<dyn std::error::Error>> {
    Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
}

fn text_property(
    conn: &RustConnection,
    win: Window,
    prop: Atom,
    ty: Atom,
) -> Result<String, Box<dyn std::error::Error>> {
    let reply = conn.get_property(false, win, prop, ty, 0, 1024)?.reply()?;
    Ok(String::from_utf8_lossy(&reply.value).into_owned())
}

/// Decide o estado a partir da leitura: `Ok(None)` (nenhuma janela com foco) = jogo NÃO ativo;
/// erro de leitura = ativo (não esconder o overlay por falha nossa).
fn active_from<E>(read: Result<Option<(String, String)>, E>) -> bool {
    match read {
        Ok(Some((class, title))) => is_game_active(&class, &title),
        Ok(None) => false,
        Err(_) => true,
    }
}

/// Classe e título da janela ativa; `Ok(None)` se nenhuma janela tem foco; `Err` se não der para ler.
fn active_window(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
) -> Result<Option<(String, String)>, Box<dyn std::error::Error>> {
    let reply = conn.get_property(false, root, atoms.active, AtomEnum::WINDOW, 0, 1)?.reply()?;
    let win = reply.value32().and_then(|mut v| v.next()).ok_or("sem _NET_ACTIVE_WINDOW")?;
    if win == 0 {
        return Ok(None);
    }
    let class = text_property(conn, win, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into())?;
    let mut title = text_property(conn, win, atoms.net_wm_name, atoms.utf8)?;
    if title.is_empty() {
        title = text_property(conn, win, AtomEnum::WM_NAME.into(), AtomEnum::ANY.into())?;
    }
    Ok(Some((class, title)))
}

/// Consulta a janela ativa a cada ~300 ms e chama `on_change` só quando o estado muda.
/// Falha de conexão ou de leitura conta como "jogo ativo" (avisa uma vez).
pub fn spawn_poller(on_change: impl Fn(bool) + Send + 'static) {
    std::thread::spawn(move || {
        let setup = || -> Result<(RustConnection, Window, Atoms), Box<dyn std::error::Error>> {
            let (conn, screen) = RustConnection::connect(None)?;
            let root = conn.setup().roots[screen].root;
            let atoms = Atoms {
                active: intern(&conn, "_NET_ACTIVE_WINDOW")?,
                net_wm_name: intern(&conn, "_NET_WM_NAME")?,
                utf8: intern(&conn, "UTF8_STRING")?,
            };
            Ok((conn, root, atoms))
        };
        let (conn, root, atoms) = match setup() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("foco do jogo: sem conexão X11 ({e}); o overlay fica sempre visível");
                return;
            }
        };
        let mut warned = false;
        let mut last = true;
        loop {
            let read = active_window(&conn, root, &atoms);
            if let (Err(e), false) = (&read, warned) {
                warned = true;
                eprintln!("foco do jogo: não foi possível ler a janela ativa ({e}); tratando como jogo ativo");
            }
            let active = active_from(read);
            if active != last {
                last = active;
                on_change(active);
            }
            std::thread::sleep(POLL);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_game_and_self() {
        assert!(is_game_active("steam_app_2694490\0steam_app_2694490\0", "qualquer"));
        assert!(is_game_active("x", "Path of Exile 2"));
        assert!(is_game_active("poe2-overlay\0Poe2-overlay\0", "Guia completo — poe2-overlay"));
    }

    #[test]
    fn no_active_window_is_inactive_and_error_is_active() {
        assert!(!active_from::<()>(Ok(None)));
        assert!(active_from(Err(())));
        assert!(active_from::<()>(Ok(Some(("poe2-overlay".into(), String::new())))));
        assert!(!active_from::<()>(Ok(Some(("firefox".into(), String::new())))));
    }

    #[test]
    fn rejects_others() {
        assert!(!is_game_active("firefox\0firefox", "Path of Exile 2 - wiki"));
        assert!(!is_game_active("", ""));
        assert!(!is_game_active("not-poe2-overlay", "x"));
    }
}
