//! `EL_XREF`: regenera las referencias cruzadas bobina ↔ contactos.
//!
//! Borra los textos generados antes (XDATA `XREF=`) y los vuelve a crear a
//! partir del estado actual del dibujo, en una sola operación de deshacer.

use crate::scan::{PlacedDevice, Scan};
use crate::xdata;
use elec_engine::symbols;
use elec_engine::xref::{compute, ref_label, Element};
use elec_engine::DeviceKind;
use ocs_plugin_api::host::codec::entities::Text;
use ocs_plugin_api::host::codec::types::Vector3;
use ocs_plugin_api::host::{EntityType, HostApi};

pub const LAYER: &str = "EL_REFERENCIAS";
const HEIGHT: f64 = 1.8;
const ROW: f64 = 2.6;

fn text(value: &str, at: [f64; 2], tag: &str) -> EntityType {
    let mut t = Text::with_value(value, Vector3::new(at[0], at[1], 0.0)).with_height(HEIGHT);
    t.common.layer = LAYER.into();
    t.common.extended_data.upsert_record(xdata::record([format!("XREF={tag}")]));
    EntityType::Text(t)
}

fn element(scan: &Scan, d: &PlacedDevice) -> Option<Element> {
    let sym = symbols::find(&d.symbol)?;
    Some(Element {
        tag: d.tag.to_string(),
        kind: sym.kind,
        terminals: d.terminal_names(&sym),
        at: scan.sheet_ref_at(d.at),
    })
}

/// Textos de referencias cruzadas para el estado escaneado, más el resumen.
pub fn build(scan: &Scan) -> (Vec<EntityType>, Vec<String>) {
    let elements: Vec<_> = scan.devices.iter().filter_map(|d| element(scan, d)).collect();
    let x = compute(&elements);
    let mut ents = Vec::new();
    for d in &scan.devices {
        let Some(sym) = symbols::find(&d.symbol) else { continue };
        let tag = d.tag.to_string();
        match sym.kind {
            DeviceKind::Coil => {
                // Tabla a la izquierda del cable que sale de A2.
                for (i, row) in x.coil_tables.get(&tag).into_iter().flatten().enumerate() {
                    let at = [d.at[0] - 15.5, d.at[1] - 8.0 - i as f64 * ROW];
                    ents.push(text(row, at, &tag));
                }
            }
            DeviceKind::ContactNo | DeviceKind::ContactNc | DeviceKind::PowerContact => {
                let slot = sym.attrs.iter().find(|a| a.tag == "TAG").map_or([-9.0, -0.9], |a| a.at);
                let coil = x.coil_of.get(&tag).copied().flatten();
                let at = [d.at[0] + slot[0], d.at[1] + slot[1] - ROW];
                ents.push(text(&ref_label(coil), at, &tag));
            }
            DeviceKind::Other => {}
        }
    }
    let mut report = vec![format!(
        "Referencias cruzadas: {} bobina(s), {} contacto(s).",
        x.coil_tables.len(),
        x.coil_of.len()
    )];
    for o in &x.orphans {
        report.push(format!("Aviso: contacto {} {} sin bobina ({}).", o.tag, o.terminals.join("-"), ref_label(o.at)));
    }
    for t in &x.duplicated_coils {
        report.push(format!("Aviso: {t} tiene más de una bobina."));
    }
    (ents, report)
}

pub fn update(host: &mut dyn HostApi, scan: Scan) {
    let (ents, report) = build(&scan);
    host.begin_undo_group("Referencias cruzadas");
    if !scan.xref_texts.is_empty() {
        host.remove_entities(scan.xref_texts.clone());
    }
    if !ents.is_empty() {
        host.add_entities(ents);
    }
    host.end_undo_group();
    for line in report {
        host.push_info(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elec_engine::ladder::Ladder;
    use elec_engine::Designation;

    fn dev(sym: &str, tag: &str, at: [f64; 2], ordinal: u32) -> PlacedDevice {
        PlacedDevice { symbol: sym.into(), tag: Designation::parse(tag).unwrap(), at, ordinal, terminal_names: None, io: vec![] }
    }

    fn values(ents: &[EntityType]) -> Vec<(String, [f64; 2])> {
        ents.iter()
            .map(|e| match e {
                EntityType::Text(t) => (t.value.clone(), [t.insertion_point.x, t.insertion_point.y]),
                _ => panic!(),
            })
            .collect()
    }

    #[test]
    fn start_stop_circuit() {
        let scan = Scan {
            devices: vec![
                dev("IEC_BOBINA", "-K1", [10.0, 105.0], 0),
                dev("IEC_CONTACTO_NA", "-K1", [30.0, 140.0], 1),
                dev("IEC_CONTACTO_NA", "-K1", [50.0, 140.0], 2),
                dev("IEC_CONTACTO_NC", "-K9", [70.0, 140.0], 1),
                dev("IEC_LAMPARA", "-H1", [50.0, 105.0], 0),
            ],
            ladders: vec![Ladder::new(1, [0.0, 200.0], 8)],
            ..Default::default()
        };
        let (ents, report) = build(&scan);
        let v = values(&ents);
        assert_eq!(v[0], ("13-14 /1.2".to_string(), [-5.5, 97.0]));
        assert_eq!(v[1].0, "23-24 /1.3");
        assert_eq!(v[1].1[1], 97.0 - ROW);
        assert_eq!(v[2], ("/1.1".to_string(), [21.0, 140.0 - 0.9 - ROW]));
        assert_eq!(v[4].0, "/?");
        assert_eq!(ents.len(), 5);
        assert!(report[1].contains("-K9 11-12 sin bobina (/1.4)"));
    }
}
