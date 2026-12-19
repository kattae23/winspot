//! Recuerda cuántas veces se abrió cada elemento para priorizarlo en los resultados.

use std::collections::HashMap;
use std::path::PathBuf;

pub struct History {
    counts: HashMap<String, u32>,
    path: Option<PathBuf>,
}

impl History {
    pub fn load() -> Self {
        let path = dirs::data_dir().map(|d| d.join("WinSpot").join("history.tsv"));
        let mut counts = HashMap::new();
        if let Some(text) = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                if let Some((n, key)) = line.split_once('\t') {
                    if let Ok(n) = n.parse() {
                        counts.insert(key.to_string(), n);
                    }
                }
            }
        }
        Self { counts, path }
    }

    pub fn bonus(&self, key: &str) -> i64 {
        self.counts
            .get(key)
            .map_or(0, |&n| (n as i64 * 20).min(200))
    }

    pub fn bump(&mut self, key: &str) {
        *self.counts.entry(key.to_string()).or_default() += 1;
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text: String = self
            .counts
            .iter()
            .map(|(k, n)| format!("{n}\t{k}\n"))
            .collect();
        let _ = std::fs::write(path, text);
    }
}
