use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Currency {
    pub symbol: String,
    pub value: f64,
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.symbol, self.value)
    }
}

impl Currency {
    pub fn parse(s: &str) -> Result<Self, String> {
        // Try to extract symbol and numeric value
        let s = s.trim();
        if s.is_empty() {
            return Err("Empty currency string".to_string());
        }

        // Extract numeric part (first number found)
        let num_str: String = s.chars()
            .filter(|c| c.is_ascii_digit() || *c == '.')
            .collect();

        let value: f64 = num_str.parse()
            .map_err(|_| format!("Could not parse currency from '{}'", s))?;

        // Determine symbol from prefix
        let symbol = if s.contains('$') || s.contains("USD") {
            "USD".to_string()
        } else if s.contains('£') || s.contains("GBP") {
            "GBP".to_string()
        } else if s.contains('€') || s.contains("EUR") {
            "EUR".to_string()
        } else {
            "UNK".to_string()
        };

        Ok(Currency { symbol, value })
    }

    pub fn usd(value: f64) -> Self {
        Currency { symbol: "USD".to_string(), value }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_usd() {
        let c = Currency::parse("$45.99").unwrap();
        assert_eq!(c.symbol, "USD");
        assert!((c.value - 45.99).abs() < 0.01);
    }

    #[test]
    fn test_parse_gbp() {
        let c = Currency::parse("£12.50").unwrap();
        assert_eq!(c.symbol, "GBP");
        assert!((c.value - 12.50).abs() < 0.01);
    }

    #[test]
    fn test_parse_plain_number() {
        let c = Currency::parse("100").unwrap();
        assert_eq!(c.symbol, "UNK");
        assert!((c.value - 100.0).abs() < 0.01);
    }

    #[test]
    fn test_parse_empty_fails() {
        assert!(Currency::parse("").is_err());
    }
}