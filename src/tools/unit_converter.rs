#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitCategory {
    Data,
    Css,
    Temp,
    Length,
    Weight,
}

impl UnitCategory {
    pub const ALL: &'static [UnitCategory] = &[
        UnitCategory::Data,
        UnitCategory::Css,
        UnitCategory::Temp,
        UnitCategory::Length,
        UnitCategory::Weight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Data => "Data",
            Self::Css => "CSS",
            Self::Temp => "Temp",
            Self::Length => "Len",
            Self::Weight => "Wt",
        }
    }

    pub fn units(self) -> &'static [&'static str] {
        match self {
            Self::Data => &["B", "KB", "MB", "GB", "TB"],
            Self::Css => &["px", "rem", "em"],
            Self::Temp => &["°C", "°F", "K"],
            Self::Length => &["km", "mi", "m", "ft"],
            Self::Weight => &["kg", "lb"],
        }
    }
}

pub fn format_unit_val(v: f64) -> String {
    if !v.is_finite() {
        return "—".to_string();
    }
    if v.abs() == 0.0 {
        return "0".to_string();
    }
    if v.abs() < 0.0001 || v.abs() >= 1e9 {
        format!("{v:.4e}")
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Converts `value` from `from_unit` into every unit inside `category`.
pub fn convert_all(category: UnitCategory, value: f64, from_unit: &str) -> Vec<(&'static str, f64)> {
    match category {
        UnitCategory::Data => {
            let bytes = match from_unit {
                "B" => value,
                "KB" => value * 1024.0,
                "MB" => value * 1024.0_f64.powi(2),
                "GB" => value * 1024.0_f64.powi(3),
                "TB" => value * 1024.0_f64.powi(4),
                _ => value,
            };
            vec![
                ("B", bytes),
                ("KB", bytes / 1024.0),
                ("MB", bytes / 1024.0_f64.powi(2)),
                ("GB", bytes / 1024.0_f64.powi(3)),
                ("TB", bytes / 1024.0_f64.powi(4)),
            ]
        }
        UnitCategory::Css => {
            // Base 16px = 1rem = 1em
            let px = match from_unit {
                "rem" | "em" => value * 16.0,
                _ => value,
            };
            vec![("px", px), ("rem", px / 16.0), ("em", px / 16.0)]
        }
        UnitCategory::Temp => {
            let c = match from_unit {
                "°F" => (value - 32.0) * 5.0 / 9.0,
                "K" => value - 273.15,
                _ => value,
            };
            vec![("°C", c), ("°F", c * 9.0 / 5.0 + 32.0), ("K", c + 273.15)]
        }
        UnitCategory::Length => {
            let meters = match from_unit {
                "km" => value * 1000.0,
                "mi" => value * 1609.344,
                "ft" => value * 0.3048,
                _ => value,
            };
            vec![
                ("km", meters / 1000.0),
                ("mi", meters / 1609.344),
                ("m", meters),
                ("ft", meters / 0.3048),
            ]
        }
        UnitCategory::Weight => {
            let kg = match from_unit {
                "lb" => value * 0.45359237,
                _ => value,
            };
            vec![("kg", kg), ("lb", kg / 0.45359237)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_css_and_temp() {
        let css = convert_all(UnitCategory::Css, 16.0, "px");
        assert!((css[1].1 - 1.0).abs() < 1e-9);
        let temp = convert_all(UnitCategory::Temp, 0.0, "°C");
        assert!((temp[1].1 - 32.0).abs() < 1e-9);
        assert!((temp[2].1 - 273.15).abs() < 1e-9);
    }

    #[test]
    fn converts_data_and_weight() {
        let data = convert_all(UnitCategory::Data, 1.0, "GB");
        assert!((data[2].1 - 1024.0).abs() < 1e-6);
        let wt = convert_all(UnitCategory::Weight, 1.0, "kg");
        assert!((wt[1].1 - 2.20462262).abs() < 1e-4);
    }
}
