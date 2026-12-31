use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Screen edge where the GemDex handle is docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockEdge {
    Left,
    Right,
    Top,
    Bottom,
}

fn default_true() -> bool {
    true
}

/// Persisted user configuration stored at `%APPDATA%/GemDex/config.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GemDexConfig {
    /// Active screen edge (default: `Right`).
    pub edge: DockEdge,
    /// Normalized offset along the docked edge in `[0.0, 1.0]` (default: `0.40`).
    pub offset: f32,
    /// Whether GemDex starts automatically with Windows (default: `true`).
    #[serde(default = "default_true", alias = "launch_at_startup")]
    pub auto_launch: bool,
}

impl Default for GemDexConfig {
    fn default() -> Self {
        Self {
            edge: DockEdge::Right,
            offset: 0.40_f32,
            auto_launch: true,
        }
    }
}

impl GemDexConfig {
    pub fn config_path() -> Option<PathBuf> {
        let base = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(base).join("GemDex").join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)
    }
}
