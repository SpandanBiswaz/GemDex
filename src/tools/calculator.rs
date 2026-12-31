/// Evaluates mathematical expressions completely offline via `meval`.
pub fn eval(expression: &str) -> Result<f64, String> {
    let trimmed = expression.trim();
    if trimmed.is_empty() {
        return Err("Enter an expression".to_string());
    }
    meval::eval_str(trimmed).map_err(|_| "Incomplete or invalid expression".to_string())
}

/// Formats a numeric result cleanly without trailing floating-point noise.
pub fn format_result(val: f64) -> String {
    if !val.is_finite() {
        return "Undefined".to_string();
    }
    if val.fract().abs() < 1e-10 && val.abs() < 1e15 {
        format!("{}", val.round() as i64)
    } else {
        let s = format!("{val:.8}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_basic_math() {
        assert_eq!(eval("2 + 2 * 3").unwrap(), 8.0);
        assert_eq!(format_result(eval("128 * 4").unwrap()), "512");
        assert!(eval("12 +").is_err());
    }
}
