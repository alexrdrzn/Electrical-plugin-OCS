//! Numeración de cables.

use crate::SheetRef;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireScheme {
    /// Secuencial global: 1, 2, 3…
    Sequential,
    /// Basado en referencia: hoja + línea + sufijo, p. ej. `312`, `312A`.
    /// (estilo escalera NFPA/JIC, habitual en Norteamérica y México).
    LineReference,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireNumbering {
    pub scheme: WireScheme,
    pub prefix: String,
    next_seq: u32,
    used: std::collections::BTreeSet<String>,
}

impl WireNumbering {
    pub fn new(scheme: WireScheme, prefix: impl Into<String>) -> Self {
        Self { scheme, prefix: prefix.into(), next_seq: 1, used: Default::default() }
    }

    /// Asigna el siguiente número libre para un cable que arranca en `at`.
    pub fn assign(&mut self, at: SheetRef) -> String {
        let candidate = match self.scheme {
            WireScheme::Sequential => loop {
                let s = format!("{}{}", self.prefix, self.next_seq);
                self.next_seq += 1;
                if !self.used.contains(&s) {
                    break s;
                }
            },
            WireScheme::LineReference => {
                let base = format!("{}{}{:02}", self.prefix, at.sheet, at.line);
                if !self.used.contains(&base) {
                    base
                } else {
                    (b'A'..=b'Z')
                        .map(|c| format!("{base}{}", c as char))
                        .find(|s| !self.used.contains(s))
                        .expect("más de 26 cables en la misma línea")
                }
            }
        };
        self.used.insert(candidate.clone());
        candidate
    }

    /// Reserva un número fijado a mano por el usuario.
    pub fn reserve(&mut self, number: impl Into<String>) -> bool {
        self.used.insert(number.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_reference_with_suffixes() {
        let mut n = WireNumbering::new(WireScheme::LineReference, "");
        let at = SheetRef { sheet: 3, line: 12 };
        assert_eq!(n.assign(at), "312");
        assert_eq!(n.assign(at), "312A");
        assert_eq!(n.assign(SheetRef { sheet: 3, line: 5 }), "305");
    }

    #[test]
    fn sequential_skips_reserved() {
        let mut n = WireNumbering::new(WireScheme::Sequential, "W");
        n.reserve("W2");
        let at = SheetRef { sheet: 1, line: 1 };
        assert_eq!(n.assign(at), "W1");
        assert_eq!(n.assign(at), "W3");
    }
}
