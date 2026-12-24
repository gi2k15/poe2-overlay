//! Ícone na bandeja. O menu só enfileira ações no `Dispatcher`, como os atalhos: o handler roda na
//! thread principal e não pode bloquear. No Linux o Tauri não emite cliques no ícone, só no menu.

use crate::config::HotkeysConfig;
use crate::hotkeys::{effective_key, HotkeyAction};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuBuilder, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::Shortcut;

const VISIBLE: &str = "tray-visible";
const FULL_GUIDE: &str = "tray-full-guide";
const EDIT: &str = "tray-edit";
const CONFIG: &str = "tray-config";
const QUIT: &str = "tray-quit";
const UPDATE: &str = "tray-update";

/// Item "Atualizar guias", que só entra no menu quando há o que atualizar.
struct UpdateItem {
    menu: Menu<Wry>,
    item: MenuItem<Wry>,
    shown: Mutex<bool>,
}

fn action_for(id: &str) -> Option<HotkeyAction> {
    match id {
        VISIBLE => Some(HotkeyAction::ToggleVisible),
        FULL_GUIDE => Some(HotkeyAction::TrayFullGuide),
        EDIT => Some(HotkeyAction::ToggleEdit),
        CONFIG => Some(HotkeyAction::OpenConfig),
        QUIT => Some(HotkeyAction::Quit),
        UPDATE => Some(HotkeyAction::UpdateGuides),
        _ => None,
    }
}

fn label(text: &str, key: Option<String>) -> String {
    match key {
        Some(key) => format!("{text} ({key})"),
        None => text.to_string(),
    }
}

/// Cria o ícone e o menu. O erro é um aviso pronto para o rodapé.
pub fn create_tray(app: &AppHandle, cfg: &HotkeysConfig, list: &[(Shortcut, HotkeyAction)]) -> Result<(), String> {
    // A libappindicator-sys dá panic, em vez de erro, quando a biblioteca não está instalada.
    let build = std::panic::AssertUnwindSafe(|| build_tray(app, cfg, list));
    match std::panic::catch_unwind(build) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(format!("Ícone da bandeja indisponível: {e}")),
        Err(_) => Err("Ícone da bandeja indisponível: instale libayatana-appindicator.".into()),
    }
}

fn build_tray(app: &AppHandle, cfg: &HotkeysConfig, list: &[(Shortcut, HotkeyAction)]) -> tauri::Result<()> {
    let key = |action| effective_key(cfg, list, action);
    let menu = MenuBuilder::new(app)
        .text(VISIBLE, label("Mostrar/ocultar overlay", key(HotkeyAction::ToggleVisible)))
        .text(FULL_GUIDE, label("Guia completo", key(HotkeyAction::ToggleFullGuide)))
        .text(EDIT, label("Modo edição", key(HotkeyAction::ToggleEdit)))
        .separator()
        .text(CONFIG, "Abrir arquivo de configuração")
        .separator()
        .text(QUIT, "Sair")
        .build()?;
    let mut tray = TrayIconBuilder::with_id("main").menu(&menu).on_menu_event(|app, event| {
        if let Some(action) = action_for(event.id().as_ref()) {
            crate::dispatch(app, action);
        }
    });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    let item = MenuItem::with_id(app, UPDATE, "Atualizar guias", true, None::<&str>)?;
    app.manage(UpdateItem { menu, item, shown: Mutex::new(false) });
    Ok(())
}

/// Põe ou tira o item no topo do menu; sem bandeja, não faz nada. Os métodos de menu esperam a
/// thread principal: chamar só de fora dela e sem o lock do núcleo.
pub fn set_update_item(app: &AppHandle, visible: bool) {
    let Some(update) = app.try_state::<UpdateItem>() else { return };
    let mut shown = update.shown.lock().unwrap_or_else(|e| e.into_inner());
    if *shown == visible {
        return;
    }
    let result = if visible {
        update.menu.insert_items(&[&update.item], 0)
    } else {
        update.menu.remove(&update.item)
    };
    match result {
        Ok(()) => *shown = visible,
        Err(e) => eprintln!("menu da bandeja: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(action_for(VISIBLE), Some(HotkeyAction::ToggleVisible));
        assert_eq!(action_for(FULL_GUIDE), Some(HotkeyAction::TrayFullGuide));
        assert_eq!(action_for(EDIT), Some(HotkeyAction::ToggleEdit));
        assert_eq!(action_for(CONFIG), Some(HotkeyAction::OpenConfig));
        assert_eq!(action_for(QUIT), Some(HotkeyAction::Quit));
        assert_eq!(action_for("tray-update"), Some(HotkeyAction::UpdateGuides));
        assert_eq!(action_for("outro"), None);
    }

    #[test]
    fn label_shows_key_when_there_is_one() {
        assert_eq!(label("Modo edição", Some("F9".into())), "Modo edição (F9)");
        assert_eq!(label("Modo edição", None), "Modo edição");
    }
}
