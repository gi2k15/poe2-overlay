//! Ações de atalho e conversão do config para atalhos globais.

use crate::config::HotkeysConfig;
use tauri_plugin_global_shortcut::Shortcut;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    StepNext,
    StepPrev,
    NextLayout,
    ToggleEdit,
    ToggleVisible,
    ExitEdit,
    ToggleFullGuide,
    /// Mudança de foco: `true` quando o jogo (ou o próprio app) é a janela ativa. Vem do poller, não de atalho.
    GameActive(bool),
}

/// Tecla que sai do modo edição; registrada só enquanto o modo estiver ativo.
pub const EXIT_EDIT_KEY: &str = "Escape";

/// Converte o config em atalhos. Texto inválido usa o padrão; tecla repetida ignora a ação.
/// Devolve também os avisos (em português).
pub fn bindings(cfg: &HotkeysConfig) -> (Vec<(Shortcut, HotkeyAction)>, Vec<String>) {
    let def = HotkeysConfig::default();
    let items = [
        (HotkeyAction::StepNext, "step_next", &cfg.step_next, &def.step_next),
        (HotkeyAction::StepPrev, "step_prev", &cfg.step_prev, &def.step_prev),
        (HotkeyAction::NextLayout, "next_layout", &cfg.next_layout, &def.next_layout),
        (HotkeyAction::ToggleEdit, "edit_mode", &cfg.edit_mode, &def.edit_mode),
        (HotkeyAction::ToggleVisible, "toggle_visible", &cfg.toggle_visible, &def.toggle_visible),
        (HotkeyAction::ToggleFullGuide, "full_guide", &cfg.full_guide, &def.full_guide),
    ];
    let mut out: Vec<(Shortcut, HotkeyAction)> = Vec::new();
    let mut warnings = Vec::new();
    for (action, name, configured, default) in items {
        let shortcut = match configured.parse::<Shortcut>() {
            Ok(s) => s,
            Err(_) => {
                warnings.push(format!(
                    "Atalho inválido para {name}: \"{configured}\"; usando o padrão \"{default}\"."
                ));
                match default.parse::<Shortcut>() {
                    Ok(s) => s,
                    Err(_) => continue,
                }
            }
        };
        if out.iter().any(|(s, _)| *s == shortcut) {
            warnings.push(format!(
                "Atalho repetido para {name}: \"{configured}\" já está em uso por outra ação; ação ignorada."
            ));
            continue;
        }
        out.push((shortcut, action));
    }
    (out, warnings)
}

/// Rótulo legível: troca os nomes das setas pelos símbolos.
pub fn hotkey_label(s: &str) -> String {
    s.replace("ArrowDown", "↓")
        .replace("ArrowUp", "↑")
        .replace("ArrowRight", "→")
        .replace("ArrowLeft", "←")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_parse() {
        let (b, w) = bindings(&HotkeysConfig::default());
        assert_eq!(b.len(), 6);
        assert!(w.is_empty());
        assert!(EXIT_EDIT_KEY.parse::<Shortcut>().is_ok());
    }

    #[test]
    fn invalid_hotkey_falls_back_to_default() {
        let mut h = HotkeysConfig::default();
        h.step_next = "Alt+???".into();
        let (b, w) = bindings(&h);
        assert_eq!(b.len(), 6);
        assert_eq!(w.len(), 1);
        assert!(b.iter().any(|(s, a)| *a == HotkeyAction::StepNext && *s == "Alt+ArrowDown".parse().unwrap()));
    }

    #[test]
    fn duplicate_hotkey_is_ignored() {
        let mut h = HotkeysConfig::default();
        h.step_prev = "Alt+ArrowDown".into();
        let (b, w) = bindings(&h);
        assert_eq!(b.len(), 5);
        assert_eq!(w.len(), 1);
        assert!(b.iter().any(|(s, a)| *a == HotkeyAction::StepNext && *s == "Alt+ArrowDown".parse().unwrap()));
        assert!(!b.iter().any(|(_, a)| *a == HotkeyAction::StepPrev));
    }

    #[test]
    fn full_guide_default_is_f8() {
        let (b, _) = bindings(&HotkeysConfig::default());
        assert!(b.iter().any(|(s, a)| *a == HotkeyAction::ToggleFullGuide && *s == "F8".parse().unwrap()));
    }

    #[test]
    fn full_guide_conflict_drops_full_guide() {
        let mut h = HotkeysConfig::default();
        h.edit_mode = "F8".into();
        let (b, w) = bindings(&h);
        assert_eq!((b.len(), w.len()), (5, 1));
        assert!(b.iter().any(|(s, a)| *a == HotkeyAction::ToggleEdit && *s == "F8".parse().unwrap()));
        assert!(!b.iter().any(|(_, a)| *a == HotkeyAction::ToggleFullGuide));
    }

    #[test]
    fn labels() {
        assert_eq!(hotkey_label("Alt+ArrowDown"), "Alt+↓");
        assert_eq!(hotkey_label("Alt+ArrowUp"), "Alt+↑");
        assert_eq!(hotkey_label("Alt+ArrowRight"), "Alt+→");
        assert_eq!(hotkey_label("F9"), "F9");
    }
}
