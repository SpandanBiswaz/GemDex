use std::fs;
use std::path::PathBuf;

pub fn scratchpad_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("GemDex").join("scratchpad.txt"))
}

pub fn load() -> String {
    let Some(path) = scratchpad_path() else {
        return String::new();
    };
    fs::read_to_string(path).unwrap_or_default()
}

pub fn save(content: &str) -> std::io::Result<()> {
    let Some(path) = scratchpad_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)
}
