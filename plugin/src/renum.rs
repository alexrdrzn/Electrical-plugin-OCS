//! `EL_RENUM`: un solo número por potencial.
//!
//! Cuando un cable une dos potenciales ya numerados (p. ej. `-K1:A2 → -X1:1`
//! como `201C` y luego `-X1:1 → M`), los cables y sus etiquetas se renumeran:
//! con riel, al nombre del riel; si no, al número más usado. `EL_WIRE` lo lanza
//! solo al terminar y antes de empezar.

use crate::scan::Scan;
use crate::xdata;
use elec_engine::wiring::{label_anchor, renumber};
use ocs_plugin_api::host::{EntityType, HostApi};

pub const COMMAND: &str = "EL_RENUM";
/// Distancia máxima entre una etiqueta y su posición esperada.
const LABEL_TOL: f64 = 1.0;

/// Aplica la renumeración; devuelve los cambios (número anterior, nuevo).
pub fn run(host: &mut dyn HostApi, scan: &Scan) -> Vec<(String, String)> {
    let wires: Vec<_> = scan.wires.iter().map(|(n, a, b, _)| (n.clone(), a.clone(), b.clone())).collect();
    let changes = renumber(&wires);
    if changes.is_empty() {
        return Vec::new();
    }
    let mut used_labels = vec![false; scan.labels.len()];
    let mut done = Vec::new();
    host.begin_undo_group("Renumerar cables");
    for (i, new) in changes {
        let (old, a, b, _) = &scan.wires[i];
        let Some(mut pl) = scan.wire_ents[i].clone() else { continue };
        pl.common.extended_data.upsert_record(xdata::record([
            format!("WIRE={new}"),
            format!("A={}", a.encode()),
            format!("B={}", b.encode()),
        ]));
        let pts: Vec<[f64; 2]> = pl.vertices.iter().map(|v| [v.location.x, v.location.y]).collect();
        if !host.update_entity(EntityType::LwPolyline(pl)) {
            continue;
        }
        // Etiqueta: la del mismo número en la posición donde `EL_WIRE` la pone.
        if let Some((at, vertical)) = label_anchor(&pts) {
            let at = if vertical { [at[0] + 1.5, at[1]] } else { at };
            let found = scan.labels.iter().enumerate().position(|(k, t)| {
                !used_labels[k]
                    && t.value == *old
                    && (t.insertion_point.x - at[0]).hypot(t.insertion_point.y - at[1]) < LABEL_TOL
            });
            if let Some(k) = found {
                used_labels[k] = true;
                let mut t = scan.labels[k].clone();
                t.value = new.clone();
                t.common.extended_data.upsert_record(xdata::record([format!("WIRENUM={new}")]));
                host.update_entity(EntityType::Text(t));
            }
        }
        done.push((old.clone(), new));
    }
    host.end_undo_group();
    done
}

pub fn summary(changes: &[(String, String)]) -> String {
    let list: Vec<String> = changes.iter().map(|(a, b)| format!("{a}→{b}")).collect();
    format!("Renumerados {} cables por potencial: {}", changes.len(), list.join(", "))
}
