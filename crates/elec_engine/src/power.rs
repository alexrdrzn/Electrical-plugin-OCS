//! Numeración por fase en circuitos de fuerza.
//!
//! Un cable que sale por el borne de salida de un polo (2, 4, 6) lleva la fase
//! del cable que entra por su borne de entrada (1, 3, 5). Los tres cables de una
//! misma salida comparten la base: `201L1`, `201L2`, `201L3`.

use crate::wiring::Endpoint;
use std::collections::HashMap;

pub const PHASES: &[&str] = &["L1", "L2", "L3", "N"];

/// Separa un número en (base, fase): `201L2` → (`201`, `L2`); `L1` → (``, `L1`).
pub fn split_phase(number: &str) -> Option<(&str, &str)> {
    PHASES.iter().find_map(|p| number.strip_suffix(p).map(|base| (base, *p)))
}

pub fn phase_of(number: &str) -> Option<&str> {
    split_phase(number).map(|(_, p)| p)
}

/// Borne de salida de un polo: a qué salida pertenece y cuál es su entrada.
#[derive(Debug, Clone, PartialEq)]
pub struct PoleOutput {
    /// Identifica la salida del aparato (los 3 polos comparten base de número).
    pub group: String,
    /// Borne de entrada del mismo polo.
    pub input: Endpoint,
}

#[derive(Debug, Clone, Default)]
pub struct PoleMap {
    outputs: HashMap<String, PoleOutput>,
}

impl PoleMap {
    /// Registra los polos de un aparato colocado (`names` en el orden del símbolo).
    pub fn add_device(&mut self, tag: &str, names: &[String], poles: &[(usize, usize)]) {
        for &(i, o) in poles {
            let out = Endpoint::Terminal { tag: tag.into(), terminal: names[o].clone() };
            let input = Endpoint::Terminal { tag: tag.into(), terminal: names[i].clone() };
            self.outputs.insert(out.encode(), PoleOutput { group: format!("{tag}>"), input });
        }
    }

    pub fn output(&self, e: &Endpoint) -> Option<&PoleOutput> {
        self.outputs.get(&e.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases() {
        assert_eq!(split_phase("201L2"), Some(("201", "L2")));
        assert_eq!(split_phase("L1"), Some(("", "L1")));
        assert_eq!(split_phase("101"), None);
        assert_eq!(phase_of("L+"), None);
        assert_eq!(phase_of("7N"), Some("N"));
    }

    #[test]
    fn pole_outputs() {
        let names: Vec<String> = ["1", "3", "5", "2", "4", "6"].iter().map(|s| s.to_string()).collect();
        let mut m = PoleMap::default();
        m.add_device("-Q1", &names, &[(0, 3), (1, 4), (2, 5)]);
        let o = m.output(&Endpoint::decode("-Q1:4")).unwrap();
        assert_eq!(o.group, "-Q1>");
        assert_eq!(o.input.encode(), "-Q1:3");
        assert!(m.output(&Endpoint::decode("-Q1:3")).is_none());
    }
}
