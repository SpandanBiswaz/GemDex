use chrono::{Local, NaiveTime, TimeZone, Utc};
#[cfg(test)]
use chrono_tz::Tz;

/// Common timezone presets shown in the drawer.
pub const PRESETS: &[(&str, &str)] = &[
    ("UTC", "UTC"),
    ("IST", "Asia/Kolkata"),
    ("EST", "America/New_York"),
    ("PST", "America/Los_Angeles"),
    ("GMT", "Europe/London"),
    ("JST", "Asia/Tokyo"),
];

/// Converts a UTC timestamp (or `None` for current time) to a target IANA timezone offline.
#[cfg(test)]
pub fn convert_time(base_utc: chrono::DateTime<Utc>, tz_name: &str) -> Result<String, String> {
    let tz: Tz = tz_name
        .parse()
        .map_err(|_| format!("Unknown timezone: {tz_name}"))?;
    let converted = base_utc.with_timezone(&tz);
    Ok(converted.format("%H:%M:%S  (%a %d %b)").to_string())
}

/// Parses an optional `HH:MM` local time string into a `DateTime<Utc>` for today.
/// Empty input defaults to `Utc::now()`.
pub fn parse_base_time(input: &str) -> Result<chrono::DateTime<Utc>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(Utc::now());
    }
    let naive_time = NaiveTime::parse_from_str(trimmed, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%H:%M:%S"))
        .map_err(|_| "Use HH:MM (24h) or leave blank for now".to_string())?;
    let today = Local::now().date_naive();
    let naive_dt = today.and_time(naive_time);
    let local_dt = Local
        .from_local_datetime(&naive_dt)
        .earliest()
        .ok_or_else(|| "Ambiguous local time".to_string())?;
    Ok(local_dt.with_timezone(&Utc))
}

/// Returns converted times for all preset timezones.
#[cfg(test)]
pub fn convert_all_presets(base_utc: chrono::DateTime<Utc>) -> Vec<(&'static str, String)> {
    PRESETS
        .iter()
        .map(|(label, iana)| {
            let formatted = convert_time(base_utc, iana).unwrap_or_else(|_| "—".to_string());
            (*label, formatted)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_presets_without_error() {
        let now = Utc::now();
        let rows = convert_all_presets(now);
        assert_eq!(rows.len(), PRESETS.len());
        assert!(rows.iter().all(|(_, v)| v != "—"));
    }

    #[test]
    fn parses_hh_mm() {
        assert!(parse_base_time("14:30").is_ok());
        assert!(parse_base_time("").is_ok());
        assert!(parse_base_time("not-a-time").is_err());
    }
}
