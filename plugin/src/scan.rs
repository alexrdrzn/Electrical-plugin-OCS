//! Lectura del estado eléctrico del dibujo (todo lo que lleva XDATA `OCS_ELEC`).

use crate::xdata;
use elec_engine::ladder::Ladder;
use elec_engine::symbols;
use elec_engine::wiring::{Endpoint, PlacedTerminal, Potentials};
use elec_engine::Designation;
use ocs_plugin_api::host::codec::entities::{LwPolyline, Text};
use ocs_plugin_api::host::{EntityType, ExtendedDataRecord, Handle, HostApi};

#[derive(Debug, Clone)]
pub struct PlacedDevice {
    pub symbol: String,
    pub tag: Designation,
    pub at: [f64; 2],
    /// Número de orden del contacto (0 si no aplica).
    pub ordinal: u32,
    /// Nombres de borne propios (`TERMS=`), p. ej. direcciones de un módulo PLC.
    pub terminal_names: Option<Vec<String>>,
    /// Canales de E/S (`IO=dirección|descripción|dispositivo`) de un módulo PLC.
    pub io: Vec<String>,
}

impl PlacedDevice {
    pub fn terminal_names(&self, sym: &symbols::Symbol) -> Vec<String> {
        self.terminal_names.clone().unwrap_or_else(|| sym.terminal_names(self.ordinal))
    }
}

#[derive(Debug, Default)]
pub struct Scan {
    pub devices: Vec<PlacedDevice>,
    pub ladders: Vec<Ladder>,
    pub wire_numbers: Vec<String>,
    /// Cables existentes: (número, extremo A, extremo B, primer punto).
    pub wires: Vec<(String, Endpoint, Endpoint, [f64; 2])>,
    /// Entidad de cada cable (mismo orden que `wires`), para renumerar.
    pub wire_ents: Vec<Option<LwPolyline>>,
    /// Textos de número de cable.
    pub labels: Vec<Text>,
    /// Extremos de los cables existentes, para la numeración por potencial.
    pub potentials: Potentials,
    /// Textos de referencias cruzadas generados (se regeneran con `EL_XREF`).
    pub xref_texts: Vec<Handle>,
    /// Tablas de reportes generadas (se regeneran con `EL_REPORT`).
    pub report_ents: Vec<Handle>,
    /// Layout de tablero generado (se regenera con `EL_PANEL`) y su resumen.
    pub panel_ents: Vec<Handle>,
    pub panel: Option<elec_engine::panel::PanelSummary>,
}

impl Scan {
    /// Terminales de todos los dispositivos colocados (sin rotación/escala por ahora).
    pub fn terminals(&self) -> Vec<PlacedTerminal> {
        self.devices
            .iter()
            .filter_map(|d| Some((d, symbols::find(&d.symbol)?)))
            .flat_map(|(d, sym)| {
                let names = d.terminal_names(&sym);
                sym.terminals.into_iter().zip(names).map(move |(t, name)| PlacedTerminal {
                    tag: d.tag.to_string(),
                    terminal: name,
                    at: [d.at[0] + t.at[0], d.at[1] + t.at[1]],
                })
            })
            .collect()
    }

    /// Números de orden ya usados por contactos auxiliares de `tag`.
    pub fn ordinals_of(&self, tag: &Designation) -> Vec<u32> {
        self.devices.iter().filter(|d| &d.tag == tag && d.ordinal > 0).map(|d| d.ordinal).collect()
    }

    /// Posición hoja.columna de un punto según las escaleras del dibujo.
    pub fn sheet_ref_at(&self, p: [f64; 2]) -> Option<elec_engine::SheetRef> {
        self.ladders.iter().find_map(|l| l.sheet_ref_at(p))
    }

    /// Polos de paso de los aparatos de fuerza colocados.
    pub fn poles(&self) -> elec_engine::power::PoleMap {
        let mut m = elec_engine::power::PoleMap::default();
        for d in &self.devices {
            if let Some(sym) = symbols::find(&d.symbol) {
                let poles = sym.poles();
                if !poles.is_empty() {
                    m.add_device(&d.tag.to_string(), &d.terminal_names(&sym), &poles);
                }
            }
        }
        m
    }

    /// Base de número ya usada por cada salida de aparato, según los cables existentes.
    pub fn group_bases(&self) -> std::collections::HashMap<String, String> {
        let poles = self.poles();
        let mut out = std::collections::HashMap::new();
        for (num, a, b, _) in &self.wires {
            let Some((base, _)) = elec_engine::power::split_phase(num) else { continue };
            if base.is_empty() {
                continue;
            }
            for e in [a, b] {
                if let Some(o) = poles.output(e) {
                    out.entry(o.group.clone()).or_insert_with(|| base.to_string());
                }
            }
        }
        out
    }

    pub fn next_sheet(&self) -> u32 {
        self.ladders.iter().map(|l| l.sheet).max().unwrap_or(0) + 1
    }

    fn add(&mut self, rec: &ExtendedDataRecord, entity: &EntityType, handle: Handle) {
        let p = xdata::pairs(rec);
        if xdata::get(rec, "XREF").is_some() {
            self.xref_texts.push(handle);
        } else if xdata::get(rec, "REPORT").is_some() {
            self.report_ents.push(handle);
        } else if let (Some(_), EntityType::Text(t)) = (xdata::get(rec, "WIRENUM"), entity) {
            self.labels.push(t.clone());
        } else if let Some(v) = xdata::get(rec, "PANEL") {
            if v == "1" {
                self.panel = crate::panel_cmd::parse_summary(rec);
            }
            self.panel_ents.push(handle);
        } else if let Some(l) = Ladder::from_pairs(p.iter().copied()) {
            self.ladders.push(l);
        } else if let Some(n) = xdata::get(rec, "WIRE") {
            let a = Endpoint::decode(xdata::get(rec, "A").unwrap_or(""));
            let b = Endpoint::decode(xdata::get(rec, "B").unwrap_or(""));
            self.potentials.record(&a, &b, n);
            self.wire_numbers.push(n.to_string());
            let pl = match entity {
                EntityType::LwPolyline(pl) => Some(pl.clone()),
                _ => None,
            };
            let first = pl.as_ref().and_then(|pl| pl.vertices.first()).map(|v| [v.location.x, v.location.y]);
            self.wire_ents.push(pl);
            self.wires.push((n.to_string(), a, b, first.unwrap_or([f64::NAN; 2])));
        } else if let (EntityType::Insert(ins), Some(sym), Some(tag)) =
            (entity, xdata::get(rec, "SYM"), xdata::get(rec, "TAG"))
        {
            if let Ok(tag) = Designation::parse(tag) {
                self.devices.push(PlacedDevice {
                    symbol: sym.to_string(),
                    tag,
                    at: [ins.insert_point.x, ins.insert_point.y],
                    ordinal: xdata::get(rec, "POS").and_then(|p| p.parse().ok()).unwrap_or(0),
                    terminal_names: xdata::get(rec, "TERMS").map(|t| t.split(',').map(String::from).collect()),
                    io: p.iter().filter_map(|v| v.strip_prefix("IO=")).map(String::from).collect(),
                });
            }
        }
    }
}

fn common(e: &EntityType) -> Option<&ocs_plugin_api::host::codec::entities::EntityCommon> {
    Some(match e {
        EntityType::Insert(x) => &x.common,
        EntityType::Line(x) => &x.common,
        EntityType::LwPolyline(x) => &x.common,
        EntityType::Text(x) => &x.common,
        EntityType::Circle(x) => &x.common,
        _ => return None,
    })
}

pub fn scan(host: &mut dyn HostApi) -> Scan {
    let mut out = Scan::default();
    let mut offset = 0u64;
    loop {
        let q = format!(r#"{{"xdata_app":"{}","offset":{offset},"limit":2000}}"#, xdata::APP);
        let Ok(page) = host.query_entities(&q) else { break };
        for e in &page.entities {
            if let Some(c) = common(e) {
                if let Some(rec) = c.extended_data.get_record(xdata::APP) {
                    out.add(rec, e, c.handle);
                }
            }
        }
        match page.next_offset {
            Some(n) => offset = n,
            None => break,
        }
    }
    out
}
