//! Descoberta do Client.txt do PoE2 pelas bibliotecas da Steam ou por caminho manual.

use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub const POE2_LOG_RELATIVE: &str = "steamapps/common/Path of Exile 2/logs/Client.txt";

static PATH_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""path"\s+"([^"]+)""#).unwrap());

/// Extrai os valores das chaves `"path"` de um libraryfolders.vdf.
pub fn steam_library_paths(vdf: &str) -> Vec<PathBuf> {
    PATH_RE.captures_iter(vdf).map(|c| PathBuf::from(&c[1])).collect()
}

/// Raízes padrão da Steam no Linux.
pub fn default_steam_roots(home: &Path) -> Vec<PathBuf> {
    vec![home.join(".local/share/Steam"), home.join(".steam/steam")]
}

/// Caminho manual tem prioridade absoluta (se não existir, não cai para a Steam).
/// Sem caminho manual, procura o log em cada biblioteca das raízes dadas.
pub fn find_client_txt(manual: Option<&Path>, steam_roots: &[PathBuf]) -> Option<PathBuf> {
    if let Some(m) = manual {
        return m.is_file().then(|| m.to_path_buf());
    }
    let mut libs: Vec<PathBuf> = Vec::new();
    for root in steam_roots {
        let mut found = vec![root.clone()];
        if let Ok(vdf) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            found.extend(steam_library_paths(&vdf));
        }
        for lib in found {
            // Preserva a ordem da primeira ocorrência.
            if !libs.contains(&lib) {
                libs.push(lib);
            }
        }
    }
    libs.into_iter().map(|l| l.join(POE2_LOG_RELATIVE)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Pasta temporária única por teste, apagada ao sair de escopo.
    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_log(lib: &Path) -> PathBuf {
        let log = lib.join(POE2_LOG_RELATIVE);
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        fs::write(&log, "x").unwrap();
        log
    }

    fn write_vdf(root: &Path, lib: &Path) {
        fs::create_dir_all(root.join("steamapps")).unwrap();
        let vdf = format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}", lib.display());
        fs::write(root.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
    }

    #[test]
    fn parses_library_paths() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"/home/u/.local/share/Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/home/u/Games/Steam\"\n\t}\n}";
        assert_eq!(
            steam_library_paths(vdf),
            vec![PathBuf::from("/home/u/.local/share/Steam"), PathBuf::from("/home/u/Games/Steam")]
        );
    }

    #[test]
    fn finds_log_in_second_library() {
        let t = Tmp::new("poe2-discover-second");
        let root = t.0.join("root");
        let lib2 = t.0.join("lib2");
        write_vdf(&root, &lib2);
        let log = make_log(&lib2);
        assert_eq!(find_client_txt(None, &[root]), Some(log));
    }

    #[test]
    fn manual_path_wins() {
        let t = Tmp::new("poe2-discover-manual");
        let root = t.0.join("root");
        let lib2 = t.0.join("lib2");
        write_vdf(&root, &lib2);
        make_log(&lib2);
        let manual = t.0.join("manual.txt");
        fs::write(&manual, "x").unwrap();
        assert_eq!(find_client_txt(Some(&manual), &[root]), Some(manual));
    }

    #[test]
    fn manual_path_missing_returns_none() {
        let t = Tmp::new("poe2-discover-manual-missing");
        let root = t.0.join("root");
        let lib2 = t.0.join("lib2");
        write_vdf(&root, &lib2);
        make_log(&lib2);
        assert_eq!(find_client_txt(Some(&t.0.join("nao-existe.txt")), &[root]), None);
    }

    #[test]
    fn nothing_found_returns_none() {
        let t = Tmp::new("poe2-discover-none");
        assert_eq!(find_client_txt(None, &[t.0.join("root")]), None);
    }

    #[test]
    fn default_roots_under_home() {
        let roots = default_steam_roots(Path::new("/home/u"));
        assert_eq!(roots, vec![PathBuf::from("/home/u/.local/share/Steam"), PathBuf::from("/home/u/.steam/steam")]);
    }
}
