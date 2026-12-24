//! Leitura contínua (tail) do Client.txt por polling.
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::PathBuf;

/// Acompanha um arquivo de log; quem chama faz `poll()` periodicamente.
pub struct LogTail {
    path: PathBuf,
    pos: u64,
    partial: Vec<u8>,
}

impl LogTail {
    /// Entrega as linhas já escritas a `on_old`, uma a uma (o log pode ter centenas de MB), e
    /// continua dali: `poll` só devolve as novas.
    pub fn open_after_history(path: PathBuf, mut on_old: impl FnMut(&str)) -> std::io::Result<LogTail> {
        let mut reader = BufReader::new(File::open(&path)?);
        let mut pos = 0;
        let mut raw = Vec::new();
        loop {
            raw.clear();
            let n = reader.read_until(b'\n', &mut raw)?;
            // Sem `\n`: fim do arquivo ou linha ainda pela metade, que fica para o `poll`.
            if raw.last() != Some(&b'\n') {
                break;
            }
            pos += n as u64;
            on_old(String::from_utf8_lossy(&raw).trim_end_matches(['\r', '\n']));
        }
        Ok(LogTail { path, pos, partial: Vec::new() })
    }

    /// Começa do início do arquivo (que pode nem existir ainda).
    pub fn from_start(path: PathBuf) -> LogTail {
        LogTail { path, pos: 0, partial: Vec::new() }
    }

    /// Devolve as linhas completas novas, sem `\r`/`\n`.
    pub fn poll(&mut self) -> std::io::Result<Vec<String>> {
        // Reabre a cada poll para sobreviver à recriação do arquivo.
        let mut file = File::open(&self.path)?;
        let len = file.metadata()?.len();
        if len < self.pos {
            // Truncado/rotacionado: recomeça do zero e descarta a parcial.
            self.pos = 0;
            self.partial.clear();
        }
        file.seek(SeekFrom::Start(self.pos))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        self.pos += buf.len() as u64;
        self.partial.extend_from_slice(&buf);

        let mut lines = Vec::new();
        let mut start = 0;
        while let Some(i) = self.partial[start..].iter().position(|&b| b == b'\n') {
            let mut raw = &self.partial[start..start + i];
            if raw.last() == Some(&b'\r') {
                raw = &raw[..raw.len() - 1];
            }
            lines.push(String::from_utf8_lossy(raw).into_owned());
            start += i + 1;
        }
        self.partial.drain(..start);
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::Write;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("poe2_tail_{}_{}", name, std::process::id()))
    }

    fn append(p: &PathBuf, bytes: &[u8]) {
        let mut f = OpenOptions::new().create(true).append(true).open(p).unwrap();
        f.write_all(bytes).unwrap();
    }

    #[test]
    fn open_after_history_hands_over_old_lines_and_polls_only_new_ones() {
        let p = tmp("open_history");
        std::fs::write(&p, b"a\r\n\xFFx\nmeia").unwrap();
        let mut old = Vec::new();
        let mut t = LogTail::open_after_history(p.clone(), |l| old.push(l.to_string())).unwrap();
        assert_eq!(old, vec!["a", "\u{FFFD}x"]);
        assert!(t.poll().unwrap().is_empty());
        // A linha que estava pela metade chega inteira, uma vez só.
        append(&p, b" linha\r\n");
        assert_eq!(t.poll().unwrap(), vec!["meia linha"]);
        append(&p, b"b\r\n");
        assert_eq!(t.poll().unwrap(), vec!["b"]);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn poll_handles_crlf_and_partial_line() {
        let p = tmp("partial");
        std::fs::write(&p, b"").unwrap();
        let mut t = LogTail::from_start(p.clone());
        append(&p, b"x\r\ny");
        assert_eq!(t.poll().unwrap(), vec!["x"]);
        append(&p, b"z\r\n");
        assert_eq!(t.poll().unwrap(), vec!["yz"]);
        assert!(t.poll().unwrap().is_empty());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn truncation_restarts_from_zero() {
        let p = tmp("truncate");
        std::fs::write(&p, b"a\r\nb\r\n").unwrap();
        let mut t = LogTail::from_start(p.clone());
        assert_eq!(t.poll().unwrap(), vec!["a", "b"]);
        std::fs::write(&p, b"c\r\n").unwrap();
        assert_eq!(t.poll().unwrap(), vec!["c"]);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn missing_file_is_an_error_not_a_panic() {
        let mut t = LogTail::from_start(tmp("missing_nonexistent"));
        assert!(t.poll().is_err());
    }

    #[test]
    fn invalid_utf8_is_lossy() {
        let p = tmp("utf8");
        std::fs::write(&p, [0x66u8, 0xFF, b'\n']).unwrap();
        let mut t = LogTail::from_start(p.clone());
        let lines = t.poll().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains('f'));
        let _ = std::fs::remove_file(&p);
    }
}
