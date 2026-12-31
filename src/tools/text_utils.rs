/// Returns `(word_count, char_count)`.
pub fn counts(text: &str) -> (usize, usize) {
    let words = text.split_whitespace().count();
    let chars = text.chars().count();
    (words, chars)
}

pub fn to_title_case(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut new_word = true;
    for ch in text.chars() {
        if ch.is_whitespace() || ch == '-' || ch == '_' {
            new_word = true;
            result.push(ch);
        } else if new_word {
            for upper in ch.to_uppercase() {
                result.push(upper);
            }
            new_word = false;
        } else {
            for lower in ch.to_lowercase() {
                result.push(lower);
            }
        }
    }
    result
}

pub fn trim_strip(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn json_pretty(text: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("JSON error: {e}"))?;
    serde_json::to_string_pretty(&val).map_err(|e| format!("JSON error: {e}"))
}

pub fn json_minify(text: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("JSON error: {e}"))?;
    serde_json::to_string(&val).map_err(|e| format!("JSON error: {e}"))
}

const B64_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
pub fn base64_decode(input: &str) -> Result<String, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("Invalid Base64 length".to_string());
    }
    let val = |b: u8| -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("Invalid Base64 character".to_string()),
        }
    };
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = if chunk[2] == b'=' { 0 } else { val(chunk[2])? };
        let d = if chunk[3] == b'=' { 0 } else { val(chunk[3])? };
        let n = ((a as u32) << 18) | ((b as u32) << 12) | ((c as u32) << 6) | (d as u32);
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    String::from_utf8(out).map_err(|_| "Decoded bytes are not valid UTF-8".to_string())
}

pub fn url_encode(input: &str) -> String {
    super::translator::url_encode_query(input)
}

#[cfg(test)]
pub fn url_decode(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                    .map_err(|_| "Invalid percent escape".to_string())?;
                let byte =
                    u8::from_str_radix(hex, 16).map_err(|_| "Invalid percent escape".to_string())?;
                out.push(byte);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| "Decoded URL is not valid UTF-8".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_base64_and_url() {
        let sample = "GemDex 2026! hello world";
        assert_eq!(base64_decode(&base64_encode(sample)).unwrap(), sample);
        assert_eq!(url_decode(&url_encode(sample)).unwrap(), sample);
    }

    #[test]
    fn transforms_case_and_json() {
        assert_eq!(to_title_case("hello WORLD"), "Hello World");
        assert_eq!(json_minify("{ \"a\" : 1 }").unwrap(), "{\"a\":1}");
        assert_eq!(counts("one two three"), (3, 13));
    }
}
