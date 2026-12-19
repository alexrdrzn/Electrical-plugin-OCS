//! Referencias cruzadas entre bobinas y contactos (estilo IEC/EPLAN).
//!
//! - Bajo cada bobina: una fila por contacto, `bornes /hoja.columna`
//!   (p. ej. `13-14 /1.2`), primero los polos de potencia, luego NA y NC.
//! - Bajo cada contacto: la posición de su bobina (`/1.1`).

use crate::{DeviceKind, SheetRef};
use std::collections::BTreeMap;

/// Un elemento (bobina o contacto) ya ubicado en el esquema.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub tag: String,
    pub kind: DeviceKind,
    /// Nombres reales de los bornes, en el orden del símbolo.
    pub terminals: Vec<String>,
    /// `None` si está fuera de cualquier escalera.
    pub at: Option<SheetRef>,
}

/// Referencia de posición en texto: `/1.2`, o `/?` si no está en una escalera.
pub fn ref_label(at: Option<SheetRef>) -> String {
    at.map_or_else(|| "/?".to_string(), |r| format!("/{r}"))
}

/// Bornes de un contacto en pares de paso: `[1,3,5,2,4,6]` → `1-2`, `3-4`, `5-6`.
pub fn terminal_pairs(terminals: &[String]) -> Vec<String> {
    let half = terminals.len() / 2;
    (0..half).map(|i| format!("{}-{}", terminals[i], terminals[i + half])).collect()
}

#[derive(Debug, Default, PartialEq)]
pub struct CrossRefs {
    /// Filas de la tabla bajo cada bobina, por designación.
    pub coil_tables: BTreeMap<String, Vec<String>>,
    /// Posición de la bobina de cada contacto (`None` si la bobina no existe).
    pub coil_of: BTreeMap<String, Option<SheetRef>>,
    /// Contactos sin bobina en el esquema.
    pub orphans: Vec<Element>,
    /// Designaciones con más de una bobina.
    pub duplicated_coils: Vec<String>,
}

pub fn compute(elements: &[Element]) -> CrossRefs {
    let mut out = CrossRefs::default();
    let mut coils: BTreeMap<&str, Option<SheetRef>> = BTreeMap::new();
    for e in elements.iter().filter(|e| e.kind == DeviceKind::Coil) {
        if coils.insert(&e.tag, e.at).is_some() && !out.duplicated_coils.contains(&e.tag) {
            out.duplicated_coils.push(e.tag.clone());
        }
    }
    let order = |k: DeviceKind| match k {
        DeviceKind::PowerContact => 0,
        DeviceKind::ContactNo => 1,
        DeviceKind::ContactNc => 2,
        _ => 3,
    };
    let mut contacts: Vec<&Element> = elements
        .iter()
        .filter(|e| matches!(e.kind, DeviceKind::ContactNo | DeviceKind::ContactNc | DeviceKind::PowerContact))
        .collect();
    contacts.sort_by(|a, b| (order(a.kind), &a.terminals).cmp(&(order(b.kind), &b.terminals)));
    for tag in coils.keys() {
        out.coil_tables.insert(tag.to_string(), Vec::new());
    }
    for c in contacts {
        match coils.get(c.tag.as_str()) {
            Some(coil_at) => {
                out.coil_of.insert(c.tag.clone(), *coil_at);
                let rows = out.coil_tables.get_mut(&c.tag).expect("tabla creada arriba");
                for pair in terminal_pairs(&c.terminals) {
                    rows.push(format!("{pair} {}", ref_label(c.at)));
                }
            }
            None => {
                out.coil_of.insert(c.tag.clone(), None);
                out.orphans.push(c.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(tag: &str, kind: DeviceKind, t: &[&str], at: Option<(u32, u32)>) -> Element {
        Element {
            tag: tag.into(),
            kind,
            terminals: t.iter().map(|s| s.to_string()).collect(),
            at: at.map(|(sheet, line)| SheetRef { sheet, line }),
        }
    }

    #[test]
    fn coil_table_and_contact_refs() {
        let x = compute(&[
            el("-K1", DeviceKind::ContactNc, &["21", "22"], Some((2, 5))),
            el("-K1", DeviceKind::ContactNo, &["13", "14"], Some((1, 2))),
            el("-K1", DeviceKind::Coil, &["A1", "A2"], Some((1, 1))),
            el("-K1", DeviceKind::PowerContact, &["1", "3", "5", "2", "4", "6"], Some((3, 4))),
            el("-K2", DeviceKind::ContactNo, &["13", "14"], None),
        ]);
        assert_eq!(
            x.coil_tables["-K1"],
            vec!["1-2 /3.4", "3-4 /3.4", "5-6 /3.4", "13-14 /1.2", "21-22 /2.5"]
        );
        assert_eq!(x.coil_of["-K1"], Some(SheetRef { sheet: 1, line: 1 }));
        assert_eq!(x.coil_of["-K2"], None);
        assert_eq!(x.orphans.len(), 1);
        assert_eq!(ref_label(None), "/?");
    }

    #[test]
    fn duplicated_coils_are_reported() {
        let x = compute(&[
            el("-K1", DeviceKind::Coil, &["A1", "A2"], Some((1, 1))),
            el("-K1", DeviceKind::Coil, &["A1", "A2"], Some((1, 4))),
        ]);
        assert_eq!(x.duplicated_coils, vec!["-K1"]);
        assert!(x.coil_tables["-K1"].is_empty());
    }
}
