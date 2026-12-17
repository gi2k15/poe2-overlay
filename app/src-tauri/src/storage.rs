use crate::state::Progress;
use std::path::{Path, PathBuf};

/// Acrescenta um sufixo ao nome do arquivo (ex.: `progress.json` -> `progress.json.tmp`).
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Carrega o progresso. Arquivo ausente vira progresso vazio; arquivo corrompido
/// é movido para `<nome>.corrupt` e o aviso (pt-BR) é devolvido junto.
pub fn load_progress(path: &Path) -> (Progress, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Progress::default(), None),
        Err(e) => {
            let aviso = format!("Não foi possível ler o progresso ({e}); começando do zero.");
            return (Progress::default(), Some(aviso));
        }
    };
    match serde_json::from_str::<Progress>(&text) {
        Ok(p) => (p, None),
        Err(e) => {
            let corrupt = with_suffix(path, ".corrupt");
            // rename substitui um .corrupt anterior; se falhar, nada é apagado.
            let aviso = match std::fs::rename(path, &corrupt) {
                Ok(()) => format!(
                    "O arquivo de progresso estava corrompido ({e}); foi guardado em {} e o progresso recomeçou do zero.",
                    corrupt.display()
                ),
                Err(re) => format!(
                    "O arquivo de progresso estava corrompido ({e}) e não pôde ser movido ({re}); o progresso recomeçou do zero."
                ),
            };
            (Progress::default(), Some(aviso))
        }
    }
}

/// Grava o progresso de forma atômica: escreve `<nome>.tmp` e renomeia.
pub fn save_progress(path: &Path, p: &Progress) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(p).map_err(std::io::Error::other)?;
    let tmp = with_suffix(path, ".tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::CharProgress;
    use std::fs;

    /// Pasta temporária única por teste, recriada vazia.
    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("poe2-storage-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test] fn missing_file_is_empty_progress() {
        let d = tmp("missing");
        assert_eq!(load_progress(&d.join("progress.json")), (Progress::default(), None));
        fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn roundtrip() {
        let d = tmp("roundtrip"); let f = d.join("progress.json");
        let mut p = Progress::default();
        p.last_character = Some("A".into());
        p.characters.insert("A".into(), CharProgress { level: Some(7), ..Default::default() });
        save_progress(&f, &p).unwrap();
        assert_eq!(load_progress(&f), (p, None));
        fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn missing_fields_use_defaults() {
        let d = tmp("defaults"); let f = d.join("progress.json");
        fs::write(&f, r#"{"version":1}"#).unwrap();
        assert_eq!(load_progress(&f), (Progress::default(), None));
        fs::write(&f, r#"{"characters":{"A":{}}}"#).unwrap();
        let (p, warn) = load_progress(&f);
        assert!(warn.is_none()); assert_eq!(p.characters["A"], CharProgress::default());
        fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn corrupt_file_is_moved_aside() {
        let d = tmp("corrupt"); let f = d.join("progress.json");
        fs::write(&f, "{").unwrap();
        let (p, warn) = load_progress(&f);
        assert_eq!(p, Progress::default()); assert!(warn.is_some());
        assert_eq!(fs::read_to_string(d.join("progress.json.corrupt")).unwrap(), "{");
        assert!(!f.exists());
        fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn corrupt_replaces_previous_corrupt_copy() {
        let d = tmp("corrupt2"); let f = d.join("progress.json");
        fs::write(d.join("progress.json.corrupt"), "velho").unwrap();
        fs::write(&f, "[").unwrap();
        assert!(load_progress(&f).1.is_some());
        assert_eq!(fs::read_to_string(d.join("progress.json.corrupt")).unwrap(), "[");
        fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn save_is_atomic() {
        let d = tmp("atomic"); let f = d.join("sub").join("progress.json");
        save_progress(&f, &Progress::default()).unwrap();
        assert!(f.exists()); assert!(!d.join("sub").join("progress.json.tmp").exists());
        fs::remove_dir_all(&d).unwrap();
    }
}
