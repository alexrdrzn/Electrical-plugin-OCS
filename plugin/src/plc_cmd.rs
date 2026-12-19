//! `EL_PLCIO`: genera las hojas de E/S de PLC desde una tabla CSV.
//!
//! Flujo: `Tabla de E/S (CSV):` → `Esquina superior izquierda de la primera hoja:`.
//! Cada módulo ocupa una hoja de escalera (`L+`/`M`, 8 columnas):
//!   - entradas: riel `L+` → dispositivo de campo → borne del módulo (abajo);
//!   - salidas: borne del módulo (arriba) → carga → riel `M`.
//! Los bornes del módulo se llaman como su dirección (`-A1:I0.3`) y los cables
//! se numeran igual que con `EL_WIRE`.

use crate::scan::Scan;
use crate::wire_cmd::WireCmd;
use crate::{blocks, ladder_cmd, xdata};
use elec_engine::ladder::Ladder;
use elec_engine::plc::{group_modules, parse_csv, IoKind, Module};
use elec_engine::symbols::{self, plc_pitch, Symbol};
use elec_engine::wiring::{PlacedTerminal, SnapSet};
use elec_engine::{next_free, Designation};
use ocs_plugin_api::host::codec::entities::Text;
use ocs_plugin_api::host::codec::types::Vector3;
use ocs_plugin_api::host::{
    CommandStep, EntityType, InteractiveCommand, InteractiveInputKind, PreviewWire,
};
use std::collections::HashMap;

pub const LAYER: &str = "EL_PLC";
const COLUMNS: u32 = 8;
/// Separación horizontal entre hojas generadas.
const SHEET_STEP: f64 = 200.0;
/// Caracteres máximos de la descripción junto al cable.
const DESC_MAX: usize = 22;

/// Símbolos que puede colocar `EL_PLCIO` (sus bloques deben existir antes).
pub const SYMBOLS: &[&str] = &[
    "IEC_PLC_DI8",
    "IEC_PLC_DO8",
    "IEC_PLC_AI4",
    "IEC_PLC_AO4",
    "IEC_PULSADOR_NA",
    "IEC_CONTACTO_NA",
    "IEC_BOBINA",
    "IEC_LAMPARA",
];

/// Símbolo de campo según la clase del dispositivo y el sentido de la señal.
fn field_symbol(kind: IoKind, tag: &Designation) -> Option<Symbol> {
    let id = match (kind, tag.class_letters()) {
        (IoKind::DigitalIn, "S") => "IEC_PULSADOR_NA",
        (IoKind::DigitalIn, "K") => "IEC_CONTACTO_NA",
        (IoKind::DigitalOut, "K") => "IEC_BOBINA",
        (IoKind::DigitalOut, "H") => "IEC_LAMPARA",
        _ => return None,
    };
    symbols::find(id)
}

fn text(value: &str, at: [f64; 2], height: f64, vertical: bool, module: &str) -> EntityType {
    let mut t = Text::with_value(value, Vector3::new(at[0], at[1], 0.0)).with_height(height);
    if vertical {
        t = t.with_rotation(std::f64::consts::FRAC_PI_2);
    }
    t.common.layer = LAYER.into();
    t.common.extended_data.upsert_record(xdata::record([format!("PLCTXT={module}")]));
    EntityType::Text(t)
}

fn short(s: &str) -> String {
    if s.chars().count() <= DESC_MAX {
        s.to_string()
    } else {
        s.chars().take(DESC_MAX - 1).chain(['…']).collect()
    }
}

fn sheet_ladder(scan: &Scan, i: usize, at: [f64; 2]) -> Ladder {
    Ladder::new(scan.next_sheet() + i as u32, [at[0] + i as f64 * SHEET_STEP, at[1]], COLUMNS)
}

/// Entidades de todas las hojas: escaleras, módulos, dispositivos, cables y textos.
pub fn generate(scan: &Scan, modules: &[Module], at: [f64; 2]) -> Vec<EntityType> {
    let mut tags: Vec<Designation> = scan.devices.iter().map(|d| d.tag.clone()).collect();
    let mut ordinals: HashMap<String, Vec<u32>> = HashMap::new();
    let mut ladders = scan.ladders.clone();
    let mut terminals = scan.terminals();
    let mut ents = Vec::new();
    let mut wires: Vec<([f64; 2], [f64; 2])> = Vec::new();

    let mut place = |sym: &Symbol, p: [f64; 2], tag: &str, names: Vec<String>, rec, ents: &mut Vec<EntityType>| {
        for (t, name) in sym.terminals.iter().zip(&names) {
            terminals.push(PlacedTerminal { tag: tag.into(), terminal: name.clone(), at: [p[0] + t.at[0], p[1] + t.at[1]] });
        }
        ents.push(EntityType::Insert(blocks::make_insert_named(sym, [p[0], p[1], 0.0], tag, &names, rec)));
    };

    for (i, m) in modules.iter().enumerate() {
        let ladder = sheet_ladder(scan, i, at);
        ents.extend(ladder_cmd::LadderCmd::entities(&ladder));
        let (y0, bottom) = (ladder.top_y(), ladder.bottom_y());
        let input = m.kind.is_input();
        // Módulo: abajo en entradas (cable desde L+), arriba en salidas (cable hacia M).
        let mp = [ladder.column_x(1), if input { y0 - 85.0 } else { y0 - 35.0 }];
        let dev_y = if input { y0 - 40.0 } else { y0 - 80.0 };
        let desc_y = if input { y0 - 82.0 } else { y0 - 72.0 };
        ladders.push(ladder);

        let tag = next_free("A", None, None, &tags);
        tags.push(tag.clone());
        let tag = tag.to_string();
        let msym = symbols::find(&format!("IEC_PLC_{}", m.kind.code())).expect("símbolo de módulo");
        let names: Vec<String> = m.addresses().iter().map(ToString::to_string).collect();
        let io = m.channels.iter().flatten().map(|p| {
            let clean = |s: &str| s.replace('|', "/");
            format!("IO={}|{}|{}", p.address, clean(&p.description), p.device.as_deref().unwrap_or(""))
        });
        let rec = xdata::record(
            [format!("SYM={}", msym.id), format!("TAG={tag}"), format!("TERMS={}", names.join(","))]
                .into_iter()
                .chain(io),
        );
        place(&msym, mp, &tag, names, rec, &mut ents);
        let title_y = if input { mp[1] - 11.0 } else { mp[1] + 7.0 };
        ents.push(text(&m.title(), [mp[0] + 14.0, title_y], 2.0, false, &tag));

        let pitch = plc_pitch(m.kind.is_analog());
        for (c, ch) in m.channels.iter().enumerate() {
            let Some(p) = ch else { continue };
            let x = mp[0] + c as f64 * pitch;
            if !p.description.is_empty() {
                ents.push(text(&short(&p.description), [x - 2.5, desc_y], 1.8, true, &tag));
            }
            let Some(dev) = p.device.as_deref() else { continue };
            let Some(sym) = Designation::parse(dev).ok().and_then(|d| field_symbol(m.kind, &d)) else {
                // Sin símbolo (sensor, transmisor…): solo su designación.
                ents.push(text(dev, [x + 2.0, dev_y], 2.5, false, &tag));
                continue;
            };
            let ordinal = if sym.is_ordinal_contact() {
                let used = ordinals.entry(dev.to_string()).or_insert_with(|| {
                    Designation::parse(dev).map(|d| scan.ordinals_of(&d)).unwrap_or_default()
                });
                let n = symbols::next_ordinal(used.iter().copied());
                used.push(n);
                n
            } else {
                0
            };
            let names = sym.terminal_names(ordinal);
            let rec = xdata::device_record(sym.id, dev, ordinal);
            place(&sym, [x, dev_y], dev, names, rec, &mut ents);
            let (top, low) = ([x, dev_y + 5.0], [x, dev_y - 5.0]);
            if input {
                wires.push(([x, y0], top));
                wires.push((low, [x, mp[1]]));
            } else {
                wires.push(([x, mp[1]], top));
                wires.push((low, [x, bottom]));
            }
        }
    }

    // Los cables se trazan con la misma lógica de `EL_WIRE` (enganche y numeración).
    let mut cmd = WireCmd::new(SnapSet::new(terminals, ladders), &scan.wire_numbers, scan.potentials.clone());
    for (a, b) in wires {
        cmd.on_point([a[0], a[1], 0.0]);
        match cmd.on_point([b[0], b[1], 0.0]) {
            CommandStep::CommitMany(v) => ents.extend(v),
            _ => {
                if let CommandStep::CommitMany(v) = cmd.on_enter() {
                    ents.extend(v);
                }
            }
        }
    }
    ents
}

enum Stage {
    File,
    Point,
}

pub struct PlcIoCmd {
    scan: Scan,
    modules: Vec<Module>,
    stage: Stage,
    message: Option<String>,
}

impl PlcIoCmd {
    pub fn new(scan: Scan) -> Self {
        Self { scan, modules: Vec::new(), stage: Stage::File, message: None }
    }

    /// Carga la tabla; devuelve un mensaje de error si no sirve.
    fn load(&mut self, path: &str) -> Result<(), String> {
        let path = path.trim().trim_matches('"');
        let text = std::fs::read_to_string(path).map_err(|e| format!("No se pudo leer «{path}»: {e}"))?;
        let (points, errors) = parse_csv(&text);
        if points.is_empty() {
            return Err(format!("«{path}» no tiene señales válidas"));
        }
        self.modules = group_modules(&points);
        let first = self.scan.next_sheet();
        let mut msg = format!(
            "{} señales en {} módulos, hojas {}–{}",
            points.len(),
            self.modules.len(),
            first,
            first + self.modules.len() as u32 - 1
        );
        if let Some(e) = errors.first() {
            msg += &format!(" ({} líneas omitidas; {e})", errors.len());
        }
        self.message = Some(msg);
        Ok(())
    }
}

impl InteractiveCommand for PlcIoCmd {
    fn prompt(&self) -> String {
        let m = self.message.as_deref().map(|m| format!("{m} — ")).unwrap_or_default();
        match self.stage {
            Stage::File => format!("{m}Tabla de E/S (CSV: dirección;descripción;dispositivo):"),
            Stage::Point => format!("{m}esquina superior izquierda de la primera hoja:"),
        }
    }

    fn input_kind(&self) -> InteractiveInputKind {
        match self.stage {
            Stage::File => InteractiveInputKind::FreeText,
            Stage::Point => InteractiveInputKind::Point,
        }
    }

    fn on_text_input(&mut self, text: &str) -> CommandStep {
        if matches!(self.stage, Stage::File) {
            match self.load(text) {
                Ok(()) => self.stage = Stage::Point,
                Err(e) => self.message = Some(e),
            }
        }
        CommandStep::NeedPoint
    }

    fn on_enter(&mut self) -> CommandStep {
        CommandStep::Cancel
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        if !matches!(self.stage, Stage::Point) {
            return CommandStep::NeedPoint;
        }
        CommandStep::CommitManyAndEnd(generate(&self.scan, &self.modules, [pt[0], pt[1]]))
    }

    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        if !matches!(self.stage, Stage::Point) {
            return Vec::new();
        }
        (0..self.modules.len())
            .map(|i| {
                let l = sheet_ladder(&self.scan, i, [pt[0], pt[1]]);
                let (x0, x1, y0, y1) = (l.origin[0], l.origin[0] + l.width(), l.top_y(), l.bottom_y());
                PreviewWire::Polyline {
                    points: vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0], [x0, y0, 0.0]],
                    color: None,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wires(ents: &[EntityType]) -> Vec<String> {
        ents.iter()
            .filter_map(|e| match e {
                EntityType::LwPolyline(p) => p.common.extended_data.get_record(xdata::APP),
                _ => None,
            })
            .map(|r| format!("{} {} {}", xdata::get(r, "WIRE").unwrap(), xdata::get(r, "A").unwrap(), xdata::get(r, "B").unwrap()))
            .collect()
    }

    #[test]
    fn generates_sheets_devices_and_wires() {
        let csv = "%I0.0;Paro;S0\n%I0.1;Marcha;S1\n%I0.2;Confirmación;K1\n%I0.3;Nivel;B1\n\
                   %Q0.0;Motor;K1\n%Q0.1;Piloto;H1\n%IW64;Presión;B2\n";
        let (pts, _) = parse_csv(csv);
        let mods = group_modules(&pts);
        let ents = generate(&Scan::default(), &mods, [0.0, 200.0]);
        let w = wires(&ents);
        assert_eq!(
            w,
            [
                "L+ RAIL:L+ -S0:13", "101 -S0:14 -A1:I0.0",
                "L+ RAIL:L+ -S1:13", "102 -S1:14 -A1:I0.1",
                "L+ RAIL:L+ -K1:13", "103 -K1:14 -A1:I0.2",
                "201 -A2:Q0.0 -K1:A1", "M -K1:A2 RAIL:M",
                "202 -A2:Q0.1 -H1:X1", "M -H1:X2 RAIL:M",
            ]
        );
        let inserts: Vec<String> = ents
            .iter()
            .filter_map(|e| match e {
                EntityType::Insert(i) => i.common.extended_data.get_record(xdata::APP),
                _ => None,
            })
            .map(|r| format!("{}{}", xdata::get(r, "TAG").unwrap(), xdata::get(r, "TERMS").map(|t| format!("[{t}]")).unwrap_or_default()))
            .collect();
        assert_eq!(inserts[0], "-A1[I0.0,I0.1,I0.2,I0.3,I0.4,I0.5,I0.6,I0.7]");
        assert_eq!(inserts.iter().filter(|t| t.starts_with("-A")).count(), 3);
        assert!(inserts.contains(&"-A3[IW64,IW66,IW68,IW70]".to_string()));
    }
}
