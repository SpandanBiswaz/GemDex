use std::fs;
use std::path::PathBuf;

pub const MAX_HISTORY: usize = 10;

pub fn pins_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("GemDex").join("pins.json"))
}

pub struct ClipboardState {
    pub history: Vec<String>,
    pub pins: Vec<String>,
    pub draft_pin: String,
}

impl ClipboardState {
    pub fn load() -> Self {
        let pins = pins_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default();

        Self {
            history: Vec::new(),
            pins,
            draft_pin: String::new(),
        }
    }

    /// Records a copied snippet into the rolling 10-item history (deduplicated, newest first).
    pub fn record(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        self.history.retain(|item| item != trimmed);
        self.history.insert(0, trimmed.to_string());
        self.history.truncate(MAX_HISTORY);
    }

    pub fn pin(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        if !self.pins.iter().any(|p| p == trimmed) {
            self.pins.insert(0, trimmed.to_string());
            self.save_pins();
        }
    }

    pub fn unpin(&mut self, index: usize) {
        if index < self.pins.len() {
            self.pins.remove(index);
            self.save_pins();
        }
    }

    fn save_pins(&self) {
        let Some(path) = pins_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.pins) {
            let _ = fs::write(path, json);
        }
    }
}
