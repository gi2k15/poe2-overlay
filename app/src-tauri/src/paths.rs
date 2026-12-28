//! Caminhos XDG usados pelo overlay (sem crate `dirs`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Resolve um diretório base XDG: usa a variável só se for caminho absoluto;
/// caso contrário, `home/default_rel`.
pub fn xdg_base(var: Option<OsString>, home: &Path, default_rel: &str) -> PathBuf {
    match var {
        Some(v) if Path::new(&v).is_absolute() => PathBuf::from(v),
        _ => home.join(default_rel),
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// `$XDG_CONFIG_HOME|~/.config` + `poe2-overlay/config.toml`.
pub fn config_path() -> PathBuf {
    xdg_base(std::env::var_os("XDG_CONFIG_HOME"), &home(), ".config")
        .join("poe2-overlay")
        .join("config.toml")
}

/// `$XDG_STATE_HOME|~/.local/state` + `poe2-overlay/progress.json`.
pub fn progress_path() -> PathBuf {
    xdg_base(std::env::var_os("XDG_STATE_HOME"), &home(), ".local/state")
        .join("poe2-overlay")
        .join("progress.json")
}

/// `$XDG_CACHE_HOME|~/.cache` + `poe2-overlay/data`.
pub fn data_cache_dir() -> PathBuf {
    xdg_base(std::env::var_os("XDG_CACHE_HOME"), &home(), ".cache")
        .join("poe2-overlay")
        .join("data")
}

/// `$XDG_CACHE_HOME|~/.cache` + `poe2-overlay/layouts`.
pub fn layouts_cache_dir() -> PathBuf {
    data_cache_dir().with_file_name("layouts")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_cache_dir_ends_in_app_folder() {
        assert!(data_cache_dir().ends_with("poe2-overlay/data"));
    }

    #[test]
    fn layouts_cache_dir_is_sibling_of_data() {
        assert!(layouts_cache_dir().ends_with("poe2-overlay/layouts"));
        assert_eq!(layouts_cache_dir().parent(), data_cache_dir().parent());
    }

    #[test]
    fn xdg_relative_var_is_ignored() {
        assert_eq!(xdg_base(Some("rel".into()), Path::new("/h"), ".config"), PathBuf::from("/h/.config"));
        assert_eq!(xdg_base(Some("/x".into()), Path::new("/h"), ".config"), PathBuf::from("/x"));
        assert_eq!(xdg_base(None, Path::new("/h"), ".config"), PathBuf::from("/h/.config"));
    }
}
