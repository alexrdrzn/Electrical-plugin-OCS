//! Designación de referencia IEC 81346: `=FUNCIÓN+UBICACIÓN-PRODUCTO`.
//!
//! Ejemplo: `=M01+TC1-K3` → función M01, tablero TC1, contactor K3.
//! Todos los aspectos son opcionales salvo el producto (`-`).

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Designation {
    /// Aspecto función (`=`), p. ej. `M01`.
    pub function: Option<String>,
    /// Aspecto ubicación (`+`), p. ej. `TC1`.
    pub location: Option<String>,
    /// Aspecto producto (`-`), p. ej. `K3`.
    pub product: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignationError {
    MissingProduct,
    EmptyAspect(char),
    Duplicated(char),
    InvalidChar(char),
}

impl Designation {
    pub fn parse(s: &str) -> Result<Self, DesignationError> {
        let mut d = Designation::default();
        let mut product: Option<String> = None;
        let s = s.trim();
        let mut i = 0;
        let bytes: Vec<char> = s.chars().collect();
        while i < bytes.len() {
            let prefix = bytes[i];
            if !matches!(prefix, '=' | '+' | '-') {
                return Err(DesignationError::InvalidChar(prefix));
            }
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && !matches!(bytes[end], '=' | '+' | '-') {
                let c = bytes[end];
                if !(c.is_ascii_alphanumeric() || c == '.' || c == '_') {
                    return Err(DesignationError::InvalidChar(c));
                }
                end += 1;
            }
            let value: String = bytes[start..end].iter().collect();
            if value.is_empty() {
                return Err(DesignationError::EmptyAspect(prefix));
            }
            let slot = match prefix {
                '=' => &mut d.function,
                '+' => &mut d.location,
                _ => &mut product,
            };
            if slot.is_some() {
                return Err(DesignationError::Duplicated(prefix));
            }
            *slot = Some(value.to_ascii_uppercase());
            i = end;
        }
        d.product = product.ok_or(DesignationError::MissingProduct)?;
        Ok(d)
    }

    /// Letra de clase del producto (IEC 81346-2), p. ej. `K` en `K3`, `QA` en `QA1`.
    pub fn class_letters(&self) -> &str {
        let end = self
            .product
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(self.product.len());
        &self.product[..end]
    }
}

/// Siguiente designación libre de una clase (p. ej. `K` → `-K3` si existen K1 y K2).
/// Respeta función y ubicación: K1 en `+TC1` no ocupa K1 en `+TC2`.
pub fn next_free<'a>(
    class: &str,
    function: Option<&str>,
    location: Option<&str>,
    existing: impl IntoIterator<Item = &'a Designation>,
) -> Designation {
    let class = class.to_ascii_uppercase();
    let function = function.map(str::to_ascii_uppercase);
    let location = location.map(str::to_ascii_uppercase);
    let used: std::collections::BTreeSet<u32> = existing
        .into_iter()
        .filter(|d| d.function == function && d.location == location)
        .filter(|d| d.class_letters() == class)
        .filter_map(|d| d.product[class.len()..].parse().ok())
        .collect();
    let n = (1..).find(|n| !used.contains(n)).expect("rango agotado");
    Designation { function, location, product: format!("{class}{n}") }
}

impl fmt::Display for Designation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(func) = &self.function {
            write!(f, "={func}")?;
        }
        if let Some(loc) = &self.location {
            write!(f, "+{loc}")?;
        }
        write!(f, "-{}", self.product)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_designation() {
        let d = Designation::parse("=m01+TC1-k3").unwrap();
        assert_eq!(d.function.as_deref(), Some("M01"));
        assert_eq!(d.location.as_deref(), Some("TC1"));
        assert_eq!(d.product, "K3");
        assert_eq!(d.to_string(), "=M01+TC1-K3");
        assert_eq!(d.class_letters(), "K");
    }

    #[test]
    fn product_only() {
        let d = Designation::parse("-QA12").unwrap();
        assert_eq!(d.to_string(), "-QA12");
        assert_eq!(d.class_letters(), "QA");
    }

    #[test]
    fn next_free_fills_gaps_per_location() {
        let ex: Vec<Designation> = ["+TC1-K1", "+TC1-K3", "+TC2-K1", "+TC1-KA1", "+TC1-S1"]
            .iter()
            .map(|s| Designation::parse(s).unwrap())
            .collect();
        assert_eq!(next_free("K", None, Some("tc1"), &ex).to_string(), "+TC1-K2");
        assert_eq!(next_free("K", None, Some("TC2"), &ex).to_string(), "+TC2-K2");
        assert_eq!(next_free("H", None, None, &ex).to_string(), "-H1");
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(Designation::parse("=M01"), Err(DesignationError::MissingProduct));
        assert_eq!(Designation::parse("-K1-K2"), Err(DesignationError::Duplicated('-')));
        assert_eq!(Designation::parse("-"), Err(DesignationError::EmptyAspect('-')));
        assert_eq!(Designation::parse("K1"), Err(DesignationError::InvalidChar('K')));
    }
}
