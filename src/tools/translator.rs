use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

/// 110+ languages supported by free translation endpoints (Google `gtx` / MyMemory).
/// First entry (`auto`) is shown for source language detection only.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("auto", "Auto-detect"),
    ("en", "English"),
    ("es", "Spanish"),
    ("hi", "Hindi"),
    ("bn", "Bengali"),
    ("mr", "Marathi"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("gu", "Gujarati"),
    ("kn", "Kannada"),
    ("ml", "Malayalam"),
    ("pa", "Punjabi"),
    ("ur", "Urdu"),
    ("or", "Odia"),
    ("as", "Assamese"),
    ("ne", "Nepali"),
    ("si", "Sinhala"),
    ("fr", "French"),
    ("de", "German"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh-CN", "Chinese (Simplified)"),
    ("zh-TW", "Chinese (Traditional)"),
    ("ar", "Arabic"),
    ("he", "Hebrew"),
    ("ru", "Russian"),
    ("pt", "Portuguese"),
    ("it", "Italian"),
    ("nl", "Dutch"),
    ("tr", "Turkish"),
    ("pl", "Polish"),
    ("vi", "Vietnamese"),
    ("th", "Thai"),
    ("id", "Indonesian"),
    ("ms", "Malay"),
    ("tl", "Filipino / Tagalog"),
    ("uk", "Ukrainian"),
    ("el", "Greek"),
    ("sv", "Swedish"),
    ("no", "Norwegian"),
    ("da", "Danish"),
    ("fi", "Finnish"),
    ("cs", "Czech"),
    ("sk", "Slovak"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("bg", "Bulgarian"),
    ("hr", "Croatian"),
    ("sr", "Serbian"),
    ("sl", "Slovenian"),
    ("et", "Estonian"),
    ("lv", "Latvian"),
    ("lt", "Lithuanian"),
    ("is", "Icelandic"),
    ("ga", "Irish"),
    ("cy", "Welsh"),
    ("gd", "Scottish Gaelic"),
    ("eu", "Basque"),
    ("ca", "Catalan"),
    ("gl", "Galician"),
    ("sq", "Albanian"),
    ("mk", "Macedonian"),
    ("bs", "Bosnian"),
    ("mt", "Maltese"),
    ("lb", "Luxembourgish"),
    ("be", "Belarusian"),
    ("fa", "Persian (Farsi)"),
    ("ps", "Pashto"),
    ("ku", "Kurdish"),
    ("sd", "Sindhi"),
    ("uz", "Uzbek"),
    ("kk", "Kazakh"),
    ("ky", "Kyrgyz"),
    ("tg", "Tajik"),
    ("tk", "Turkmen"),
    ("az", "Azerbaijani"),
    ("hy", "Armenian"),
    ("ka", "Georgian"),
    ("mn", "Mongolian"),
    ("my", "Burmese (Myanmar)"),
    ("km", "Khmer"),
    ("lo", "Lao"),
    ("jv", "Javanese"),
    ("su", "Sundanese"),
    ("ceb", "Cebuano"),
    ("sw", "Swahili"),
    ("am", "Amharic"),
    ("ha", "Hausa"),
    ("yo", "Yoruba"),
    ("ig", "Igbo"),
    ("zu", "Zulu"),
    ("xh", "Xhosa"),
    ("af", "Afrikaans"),
    ("so", "Somali"),
    ("rw", "Kinyarwanda"),
    ("mg", "Malagasy"),
    ("sn", "Shona"),
    ("ny", "Chichewa"),
    ("st", "Sesotho"),
    ("eo", "Esperanto"),
    ("la", "Latin"),
    ("ht", "Haitian Creole"),
    ("mi", "Maori"),
    ("sm", "Samoan"),
    ("haw", "Hawaiian"),
    ("fy", "Frisian"),
    ("yi", "Yiddish"),
    ("co", "Corsican"),
    ("hmn", "Hmong"),
    ("tt", "Tatar"),
    ("ug", "Uyghur"),
];

pub const DEBOUNCE_DURATION: Duration = Duration::from_millis(400);

pub fn language_label(code: &str) -> &'static str {
    LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, label)| *label)
        .unwrap_or("Unknown")
}

pub fn is_rtl(lang_code: &str) -> bool {
    matches!(lang_code, "he" | "ar" | "fa" | "ur" | "yi" | "ps" | "sd" | "ug")
}

/// Reverses visual character order per line for RTL scripts so LTR-only `egui` renders them naturally.
/// Keeps the original logical string untouched for clipboard copy.
pub fn format_visual_rtl(text: &str, lang_code: &str) -> String {
    if !is_rtl(lang_code) {
        return text.to_string();
    }
    text.lines()
        .map(|line| line.chars().rev().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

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
    pub src_search: String,
    pub dst_search: String,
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
            src_search: String::new(),
            dst_search: String::new(),
            loading: false,
            error: None,
            dirty_since: None,
            rx: None,
            request_seq: 0,
        }
    }

    pub fn is_pending(&self) -> bool {
        self.loading || self.dirty_since.is_some()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_over_100_languages() {
        assert!(LANGUAGES.len() >= 100);
        assert_eq!(LANGUAGES[0].0, "auto");
        assert_eq!(language_label("hi"), "Hindi");
    }

    #[test]
    fn reverses_hebrew_for_ltr_display() {
        assert!(is_rtl("he"));
        assert!(!is_rtl("en"));
        assert_eq!(format_visual_rtl("שלום", "he"), "םולש");
        assert_eq!(format_visual_rtl("hello", "en"), "hello");
    }
}
