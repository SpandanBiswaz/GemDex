use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

pub const LANGUAGES: &[(&str, &str)] = &[
    ("auto", "Auto"),
    ("en", "EN"),
    ("hi", "HI"),
    ("es", "ES"),
    ("fr", "FR"),
    ("de", "DE"),
    ("ja", "JA"),
];

pub const DEBOUNCE_DURATION: Duration = Duration::from_millis(400);

/// URL-encodes a UTF-8 string (percent-encoding everything except unreserved RFC 3986 chars).
pub fn url_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Performs a synchronous translation request via `ureq`.
pub fn translate(text: &str, source_lang: &str, target_lang: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={}&tl={}&dt=t&q={}",
        url_encode_query(source_lang),
        url_encode_query(target_lang),
        url_encode_query(trimmed),
    );

    let resp = ureq::get(&url)
        .timeout(Duration::from_secs(6))
        .call()
        .map_err(|e| format!("Network error: {e}"))?;

    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Invalid response: {e}"))?;

    let segments = json
        .get(0)
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Unexpected translation payload".to_string())?;

    let mut result = String::new();
    for seg in segments {
        if let Some(chunk) = seg.get(0).and_then(|v| v.as_str()) {
            result.push_str(chunk);
        }
    }

    if result.is_empty() {
        Err("Empty translation result".to_string())
    } else {
        Ok(result)
    }
}

/// Manages debounced background-thread translation state for the UI.
pub struct TranslatorState {
    pub input: String,
    pub output: String,
    pub source_lang: String,
    pub target_lang: String,
    pub loading: bool,
    pub error: Option<String>,
    dirty_since: Option<Instant>,
    rx: Option<Receiver<(u64, Result<String, String>)>>,
    request_seq: u64,
}

impl TranslatorState {
    pub fn new() -> Self {
        Self {
            input: String::new(),
            output: String::new(),
            source_lang: "auto".to_string(),
            target_lang: "es".to_string(),
            loading: false,
            error: None,
            dirty_since: None,
            rx: None,
            request_seq: 0,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.error = None;
        if self.input.trim().is_empty() {
            self.output.clear();
            self.loading = false;
            self.dirty_since = None;
            return;
        }
        self.dirty_since = Some(Instant::now());
    }

    pub fn swap_languages(&mut self) {
        if self.source_lang == "auto" {
            self.source_lang = self.target_lang.clone();
            self.target_lang = "en".to_string();
        } else {
            std::mem::swap(&mut self.source_lang, &mut self.target_lang);
        }
        if !self.output.trim().is_empty() && !self.input.trim().is_empty() {
            std::mem::swap(&mut self.input, &mut self.output);
        }
        self.mark_dirty();
    }

    /// Returns `true` if the UI should request a repaint (pending debounce or in-flight request).
    pub fn poll(&mut self) -> bool {
        let mut needs_repaint = false;

        // Check in-flight background response.
        if let Some(rx) = &self.rx {
            if let Ok((seq, res)) = rx.try_recv() {
                if seq == self.request_seq {
                    self.loading = false;
                    self.rx = None;
                    match res {
                        Ok(text) => {
                            self.output = text;
                            self.error = None;
                        }
                        Err(err) => {
                            self.error = Some(err);
                        }
                    }
                }
            } else {
                needs_repaint = true;
            }
        }

        // Fire background request after debounce window.
        if let Some(since) = self.dirty_since {
            if since.elapsed() >= DEBOUNCE_DURATION {
                self.dirty_since = None;
                self.spawn_request();
                needs_repaint = true;
            } else {
                needs_repaint = true;
            }
        }

        needs_repaint
    }

    pub fn trigger_now(&mut self) {
        if self.input.trim().is_empty() {
            self.output.clear();
            self.loading = false;
            self.dirty_since = None;
            return;
        }
        self.dirty_since = None;
        self.spawn_request();
    }

    fn spawn_request(&mut self) {
        self.request_seq = self.request_seq.wrapping_add(1);
        let seq = self.request_seq;
        let text = self.input.clone();
        let src = self.source_lang.clone();
        let dst = self.target_lang.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        self.error = None;

        thread::spawn(move || {
            let result = translate(&text, &src, &dst);
            let _ = tx.send((seq, result));
        });
    }
}
