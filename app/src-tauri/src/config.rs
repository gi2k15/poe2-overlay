//! Configuração do usuário em `config.toml`.

use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

pub const FONT_SIZE_RANGE: RangeInclusive<u32> = 10..=24;
pub const OPACITY_RANGE: RangeInclusive<f64> = 0.3..=1.0;
pub const DEFAULT_DATA_URL: &str = "https://raw.githubusercontent.com/gi2k15/poe2-overlay/main/data";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub log_path: Option<PathBuf>,
    pub font_family: String,
    pub font_size: u32,
    /// Consulta ao abrir se há rota nova; o download só acontece no clique.
    pub auto_update_data: bool,
    /// URL base dos arquivos de dados (`route.json`, `areas.json`).
    pub data_url: String,
    pub guide: WindowGeometry,
    pub map: WindowGeometry,
    pub full_guide_window: WindowGeometry,
    pub hotkeys: HotkeysConfig,
    /// Overlay só aparece com o jogo (ou o próprio app) em foco.
    pub only_when_game_focused: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowGeometry {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: u32,
    pub height: u32,
    pub opacity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeysConfig {
    pub step_next: String,
    pub step_prev: String,
    pub next_layout: String,
    pub edit_mode: String,
    pub toggle_visible: String,
    pub full_guide: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            log_path: None,
            font_family: "Inter, Noto Sans, sans-serif".into(),
            font_size: 14,
            auto_update_data: true,
            data_url: DEFAULT_DATA_URL.into(),
            guide: WindowGeometry { x: None, y: None, width: 380, height: 520, opacity: 0.82 },
            map: WindowGeometry { x: None, y: None, width: 420, height: 380, opacity: 0.82 },
            full_guide_window: WindowGeometry { x: None, y: None, width: 760, height: 860, opacity: 0.9 },
            hotkeys: HotkeysConfig::default(),
            only_when_game_focused: true,
        }
    }
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Config::default().guide
    }
}

impl Default for HotkeysConfig {
    fn default() -> Self {
        HotkeysConfig {
            step_next: "Alt+ArrowDown".into(),
            step_prev: "Alt+ArrowUp".into(),
            next_layout: "Alt+ArrowRight".into(),
            edit_mode: "F9".into(),
            toggle_visible: "F10".into(),
            full_guide: "F11".into(),
        }
    }
}

impl Config {
    /// Força tamanho de fonte e opacidades para dentro dos limites permitidos e troca o tamanho
    /// antigo do mapa (300×300, sem posição salva) pelo atual.
    pub fn clamped(mut self) -> Config {
        self.font_size = self.font_size.clamp(*FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end());
        for g in [&mut self.guide, &mut self.map, &mut self.full_guide_window] {
            g.opacity = if g.opacity.is_nan() {
                *OPACITY_RANGE.end()
            } else {
                g.opacity.clamp(*OPACITY_RANGE.start(), *OPACITY_RANGE.end())
            };
        }
        let map = &mut self.map;
        if (map.x.is_none() || map.y.is_none()) && (map.width, map.height) == (300, 300) {
            let new = Config::default().map;
            (map.width, map.height) = (new.width, new.height);
        }
        self
    }
}

/// Carrega o config. Inexistente: grava os padrões e devolve `(default, None)`.
/// Inválido ou ilegível: devolve `(default, Some(aviso))` sem tocar no arquivo.
pub fn load_config(path: &Path) -> (Config, Option<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => match toml::from_str::<Config>(&text) {
            Ok(cfg) => (cfg.clamped(), None),
            Err(e) => (
                Config::default(),
                Some(format!(
                    "config.toml inválido ({}): usando os padrões; o arquivo não foi alterado. {}",
                    path.display(),
                    e
                )),
            ),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let cfg = Config::default();
            if let Err(e) = save_config(path, &cfg) {
                eprintln!("não foi possível gravar o config padrão em {}: {e}", path.display());
            }
            (cfg, None)
        }
        Err(e) => (
            Config::default(),
            Some(format!(
                "não foi possível ler {} ({e}): usando os padrões; o arquivo não foi alterado.",
                path.display()
            )),
        ),
    }
}

/// Grava o config em TOML, criando a pasta pai se preciso.
pub fn save_config(path: &Path, cfg: &Config) -> std::io::Result<()> {
    let text = toml::to_string(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::storage::write_atomic(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("poe2cfg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn defaults_match_spec() {
        let c = Config::default();
        assert_eq!((c.guide.width, c.guide.opacity), (380, 0.82));
        assert_eq!(c.guide.height, 520);
        assert_eq!((c.map.width, c.map.height, c.map.opacity), (420, 380, 0.82));
        assert_eq!(c.font_size, 14);
        assert_eq!(c.font_family, "Inter, Noto Sans, sans-serif");
        assert_eq!(c.hotkeys.step_next, "Alt+ArrowDown");
        assert_eq!(c.hotkeys.step_prev, "Alt+ArrowUp");
        assert_eq!(c.hotkeys.next_layout, "Alt+ArrowRight");
        assert_eq!(c.hotkeys.edit_mode, "F9");
        assert_eq!(c.hotkeys.toggle_visible, "F10");
        assert_eq!(c.hotkeys.full_guide, "F11");
        assert!(c.log_path.is_none());
        assert!(c.guide.x.is_none());
        assert!(c.auto_update_data);
        assert_eq!(c.data_url, DEFAULT_DATA_URL);
    }

    #[test]
    fn old_map_size_without_position_gets_the_new_default() {
        let load = |text: &str| toml::from_str::<Config>(text).unwrap().clamped().map;
        let g = load("[map]\nwidth = 300\nheight = 300\nopacity = 0.5\n");
        assert_eq!((g.width, g.height, g.opacity), (420, 380, 0.5));
        let g = load("[map]\nx = 10\ny = 20\nwidth = 300\nheight = 300\n");
        assert_eq!((g.width, g.height), (300, 300));
        let g = load("[map]\nwidth = 310\nheight = 300\n");
        assert_eq!((g.width, g.height), (310, 300));
    }

    #[test]
    fn old_config_without_data_fields_gets_defaults() {
        let c: Config = toml::from_str("font_size = 16").unwrap();
        assert!(c.auto_update_data);
        assert_eq!(c.data_url, DEFAULT_DATA_URL);
        let c: Config = toml::from_str("auto_update_data = false\ndata_url = \"http://127.0.0.1:8000/data\"").unwrap();
        assert!(!c.auto_update_data);
        assert_eq!(c.data_url, "http://127.0.0.1:8000/data");
    }

    #[test]
    fn old_config_without_focus_flag_defaults_true() {
        let c: Config = toml::from_str("font_size = 16").unwrap();
        assert!(c.only_when_game_focused);
        let c: Config = toml::from_str("only_when_game_focused = false").unwrap();
        assert!(!c.only_when_game_focused);
    }

    #[test]
    fn partial_toml_fills_defaults() {
        let c: Config = toml::from_str("font_size = 16\n[guide]\nopacity = 0.5").unwrap();
        assert_eq!(c.font_size, 16);
        assert_eq!(c.guide.opacity, 0.5);
        assert_eq!(c.guide.width, 380);
        assert_eq!(c.hotkeys, HotkeysConfig::default());
    }

    #[test]
    fn old_config_without_full_guide_window_gets_defaults_and_clamps() {
        let c: Config = toml::from_str("font_size = 16\n").unwrap();
        let g = &c.full_guide_window;
        assert_eq!((g.x, g.y, g.width, g.height, g.opacity), (None, None, 760, 860, 0.9));
        let c: Config = toml::from_str("[full_guide_window]\nopacity = 9.0\n").unwrap();
        assert_eq!(c.clamped().full_guide_window.opacity, 1.0);
    }

    #[test]
    fn old_config_without_full_guide_gets_f8() {
        let c: Config = toml::from_str("[hotkeys]\nstep_next = \"Alt+J\"\n").unwrap();
        assert_eq!((c.hotkeys.step_next.as_str(), c.hotkeys.full_guide.as_str()), ("Alt+J", "F11"));
    }

    #[test]
    fn missing_file_writes_defaults() {
        let d = tmp("missing");
        let p = d.join("sub").join("config.toml");
        let (c, w) = load_config(&p);
        assert_eq!(c, Config::default());
        assert!(w.is_none());
        assert!(p.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn invalid_toml_returns_defaults_and_warning() {
        let d = tmp("invalid");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("config.toml");
        std::fs::write(&p, "font_size = \"grande\"").unwrap();
        let (c, w) = load_config(&p);
        assert_eq!(c, Config::default());
        assert!(w.is_some());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "font_size = \"grande\"");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn values_are_clamped() {
        let d = tmp("clamp");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("config.toml");
        std::fs::write(&p, "font_size = 99\n[guide]\nopacity = 0.05\n[map]\nopacity = 7.0").unwrap();
        let (c, w) = load_config(&p);
        assert!(w.is_none());
        assert_eq!(c.font_size, 24);
        assert_eq!(c.guide.opacity, 0.3);
        assert_eq!(c.map.opacity, 1.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn roundtrip() {
        let d = tmp("roundtrip");
        let p = d.join("config.toml");
        for with_some in [false, true] {
            let mut c = Config::default();
            if with_some {
                c.log_path = Some(PathBuf::from("/tmp/Client.txt"));
                c.guide.x = Some(-10);
                c.guide.y = Some(20);
                c.map.x = Some(5);
                c.font_size = 18;
            }
            save_config(&p, &c).unwrap();
            let (loaded, w) = load_config(&p);
            assert!(w.is_none());
            assert_eq!(loaded, c);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
