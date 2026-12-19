//! `EL_WIRE`: dibuja cables ortogonales que se enganchan a terminales y rieles.
//!
//! Cada clic agrega un tramo ortogonal. Al llegar a un terminal o riel el cable
//! se cierra solo, se numera y el comando queda listo para el siguiente.
//! Enter cierra un cable en un extremo libre; Enter sin cable en curso termina.

use crate::xdata;
use elec_engine::power::{phase_of, split_phase, PoleMap};
use elec_engine::wire::{WireNumbering, WireScheme};
use elec_engine::wiring::{label_anchor, ortho, route_to, Endpoint, Potentials, SnapSet};
use ocs_plugin_api::host::codec::entities::{LwPolyline, LwVertex, Text};
use ocs_plugin_api::host::codec::types::{Vector2, Vector3};
use ocs_plugin_api::host::{CommandStep, EntityType, InteractiveCommand, PreviewWire};

pub const LAYER: &str = "EL_CABLES";
pub const LABEL_LAYER: &str = "EL_NUMEROS";
const SNAP_COLOR: Option<[f32; 4]> = Some([0.0, 0.85, 0.3, 1.0]);
/// Radio del punto de unión en rieles.
const DOT: f64 = 0.6;

pub struct WireCmd {
    snaps: SnapSet,
    by_line: WireNumbering,
    sequential: WireNumbering,
    potentials: Potentials,
    poles: PoleMap,
    /// Base de número ya asignada a cada salida de aparato (`-Q1>` → `201`).
    group_bases: std::collections::HashMap<String, String>,
    points: Vec<[f64; 2]>,
    start: Endpoint,
    done: u32,
    /// Algún cable unió potenciales con números distintos: al terminar se
    /// lanza `EL_RENUM` para dejar un solo número por potencial.
    merged: bool,
}

impl WireCmd {
    pub fn new(snaps: SnapSet, existing_numbers: &[String], potentials: Potentials) -> Self {
        let mut by_line = WireNumbering::new(WireScheme::LineReference, "");
        let mut sequential = WireNumbering::new(WireScheme::Sequential, "W");
        for n in existing_numbers {
            by_line.reserve(n.clone());
            sequential.reserve(n.clone());
            if let Some((base, _)) = split_phase(n).filter(|(b, _)| !b.is_empty()) {
                by_line.reserve(base);
                sequential.reserve(base);
            }
        }
        Self {
            snaps,
            by_line,
            sequential,
            potentials,
            poles: PoleMap::default(),
            group_bases: Default::default(),
            points: Vec::new(),
            start: Endpoint::Free,
            done: 0,
            merged: false,
        }
    }

    /// Polos de los aparatos de fuerza y bases ya usadas por sus salidas.
    pub fn with_power(mut self, poles: PoleMap, group_bases: std::collections::HashMap<String, String>) -> Self {
        self.poles = poles;
        self.group_bases = group_bases;
        self
    }

    /// Número por fase si el cable sale de un polo cuya entrada tiene fase conocida.
    fn phase_number(&mut self, start: &Endpoint, end: &Endpoint) -> Option<String> {
        let (group, phase) = [start, end].into_iter().find_map(|e| {
            let out = self.poles.output(e)?;
            let phase = self.potentials.get(&out.input).and_then(phase_of)?;
            Some((out.group.clone(), phase.to_string()))
        })?;
        let base = match self.group_bases.get(&group) {
            Some(b) => b.clone(),
            None => {
                let b = self.assign_number();
                self.group_bases.insert(group, b.clone());
                b
            }
        };
        Some(format!("{base}{phase}"))
    }

    /// Número por hoja+columna del primer punto dentro de una escalera; si no hay, secuencial.
    fn assign_number(&mut self) -> String {
        let at = self
            .points
            .iter()
            .find_map(|p| self.snaps.ladder_at(*p).and_then(|l| l.sheet_ref_at(*p)));
        match at {
            Some(r) => self.by_line.assign(r),
            None => self.sequential.assign(Default::default()),
        }
    }

    fn finish(&mut self, end: Endpoint) -> CommandStep {
        let mut pts = std::mem::take(&mut self.points);
        pts.dedup();
        let start = std::mem::replace(&mut self.start, Endpoint::Free);
        if pts.len() < 2 {
            return CommandStep::NeedPoint;
        }
        // Orden: riel → su nombre (L1, L+…); potencial ya numerado → mismo número;
        // salida de un polo → base de la salida + fase (201L1); si no, por columna.
        self.points = pts.clone();
        let num = match self.potentials.lookup(&start, &end) {
            Some(n) => n.to_string(),
            None => match self.phase_number(&start, &end) {
                Some(n) => n,
                None => self.assign_number(),
            },
        };
        self.points.clear();
        let known = [self.potentials.get(&start), self.potentials.get(&end)];
        if known.into_iter().flatten().any(|k| k != num) {
            self.merged = true;
        }
        self.potentials.record(&start, &end, &num);
        self.done += 1;

        let mut pl = LwPolyline::from_points(pts.iter().map(|p| Vector2::new(p[0], p[1])).collect());
        pl.common.layer = LAYER.into();
        pl.common.extended_data.upsert_record(xdata::record([
            format!("WIRE={num}"),
            format!("A={}", start.encode()),
            format!("B={}", end.encode()),
        ]));
        let mut ents = vec![EntityType::LwPolyline(pl)];
        if let Some((at, vertical)) = label_anchor(&pts) {
            let mut t = Text::with_value(num.as_str(), Vector3::new(at[0], at[1], 0.0)).with_height(2.0);
            if vertical {
                t = t.with_rotation(std::f64::consts::FRAC_PI_2);
                // Texto girado: se apoya a la derecha del cable.
                t.insertion_point.x += 1.5;
            }
            t.common.layer = LABEL_LAYER.into();
            t.common.extended_data.upsert_record(xdata::record([format!("WIRENUM={num}")]));
            ents.push(EntityType::Text(t));
        }
        // Punto de unión donde el cable toca un riel.
        for (e, p) in [(&start, pts[0]), (&end, pts[pts.len() - 1])] {
            if matches!(e, Endpoint::Rail { .. }) {
                ents.push(EntityType::LwPolyline(junction_dot(p)));
            }
        }
        CommandStep::CommitMany(ents)
    }
}

/// Punto relleno: polilínea cerrada de dos arcos con ancho igual al radio.
fn junction_dot(p: [f64; 2]) -> LwPolyline {
    let r = DOT / 2.0;
    let mut pl = LwPolyline::new();
    for x in [p[0] - r, p[0] + r] {
        let mut v = LwVertex::with_bulge(Vector2::new(x, p[1]), 1.0);
        v.start_width = DOT;
        v.end_width = DOT;
        pl.add_vertex(v);
    }
    pl.is_closed = true;
    pl.constant_width = DOT;
    pl.common.layer = LAYER.into();
    pl
}

impl InteractiveCommand for WireCmd {
    fn prompt(&self) -> String {
        if self.points.is_empty() {
            format!("Cable — punto inicial (terminal o riel){}:", if self.done > 0 { " [Enter termina]" } else { "" })
        } else {
            "Siguiente punto [Enter cierra en extremo libre]:".into()
        }
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        let (p, endpoint) = self.snaps.snap([pt[0], pt[1]]);
        let Some(&prev) = self.points.last() else {
            self.points.push(p);
            self.start = endpoint;
            return CommandStep::NeedPoint;
        };
        if endpoint.is_connected() {
            self.points.extend(route_to(prev, p));
            return self.finish(endpoint);
        }
        self.points.push(ortho(prev, p));
        CommandStep::NeedPoint
    }

    fn on_enter(&mut self) -> CommandStep {
        if self.points.len() >= 2 {
            self.finish(Endpoint::Free)
        } else if self.merged {
            CommandStep::Dispatch(crate::renum::COMMAND.into())
        } else {
            CommandStep::Done
        }
    }

    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        let (p, endpoint) = self.snaps.snap([pt[0], pt[1]]);
        let mut out = Vec::new();
        if endpoint.is_connected() {
            out.push(PreviewWire::Circle { center: [p[0], p[1], 0.0], radius: 1.0, color: SNAP_COLOR });
        }
        if let Some(&prev) = self.points.last() {
            let mut path = self.points.clone();
            if endpoint.is_connected() {
                path.extend(route_to(prev, p));
            } else {
                path.push(ortho(prev, p));
            }
            out.push(PreviewWire::Polyline { points: path.into_iter().map(|q| [q[0], q[1], 0.0]).collect(), color: None });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elec_engine::ladder::Ladder;
    use elec_engine::wiring::PlacedTerminal;

    fn cmd(existing: &[String]) -> WireCmd {
        let snaps = SnapSet::new(
            vec![PlacedTerminal { tag: "-K1".into(), terminal: "A1".into(), at: [50.0, 105.0] }],
            vec![Ladder::new(1, [0.0, 200.0], 10)],
        );
        WireCmd::new(snaps, existing, Potentials::default())
    }

    fn wire_of(step: CommandStep) -> (Vec<[f64; 2]>, Vec<String>, String) {
        let CommandStep::CommitMany(ents) = step else { panic!("se esperaba CommitMany") };
        let EntityType::LwPolyline(pl) = &ents[0] else { panic!() };
        let EntityType::Text(t) = &ents[1] else { panic!() };
        let rec = pl.common.extended_data.get_record(xdata::APP).unwrap();
        (
            pl.vertices.iter().map(|v| [v.location.x, v.location.y]).collect(),
            xdata::pairs(rec).into_iter().map(String::from).collect(),
            t.value.clone(),
        )
    }

    #[test]
    fn rail_to_terminal_routes_and_numbers() {
        let mut c = cmd(&[]);
        assert!(matches!(c.on_point([41.0, 201.0, 0.0]), CommandStep::NeedPoint));
        let (pts, pairs, label) = wire_of(c.on_point([50.5, 104.5, 0.0]));
        assert_eq!(pts, vec![[41.0, 200.0], [50.0, 200.0], [50.0, 105.0]]);
        assert_eq!(pairs, vec!["V=1", "WIRE=L+", "A=RAIL:L+", "B=-K1:A1"]);
        assert_eq!(label, "L+");
        // Otro cable al mismo borne: mismo potencial, mismo número.
        c.on_point([70.0, 150.0, 0.0]);
        c.on_point([70.0, 120.0, 0.0]);
        let (_, pairs, _) = wire_of(c.on_point([50.0, 105.0, 0.0]));
        assert_eq!(pairs[1], "WIRE=L+");
        // Un cable sin conexión común toma el número de su columna.
        c.on_point([45.0, 150.0, 0.0]);
        c.on_point([45.0, 120.0, 0.0]);
        let (_, pairs, _) = wire_of(c.on_enter());
        assert_eq!(pairs[1], "WIRE=103");
    }

    #[test]
    fn joining_numbered_potential_to_rail_asks_renumbering() {
        let mut c = cmd(&[]);
        // Primero un tramo sin riel: toma el número de su columna.
        c.on_point([50.0, 105.0, 0.0]);
        c.on_point([50.0, 150.0, 0.0]);
        let (_, pairs, _) = wire_of(c.on_enter());
        assert_eq!(pairs[1], "WIRE=103");
        assert!(matches!(c.on_enter(), CommandStep::Done), "sin unión no se renumera");
        // Luego el mismo borne al riel: el cable nuevo es L+ y el potencial queda unido.
        c.on_point([50.0, 105.0, 0.0]);
        let (_, pairs, _) = wire_of(c.on_point([50.0, 200.0, 0.0]));
        assert_eq!(pairs[1], "WIRE=L+");
        assert!(matches!(c.on_enter(), CommandStep::Dispatch(ref s) if s == "EL_RENUM"));
    }

    #[test]
    fn power_wires_follow_phases() {
        use elec_engine::symbols::find;
        let q = find("IEC_GUARDAMOTOR").unwrap();
        let ladder = Ladder::with_rails(2, [0.0, 200.0], 4, elec_engine::ladder::POWER_RAILS);
        // Guardamotor -Q1 en columna 1 con centro en (10,150).
        let terminals = q
            .terminals
            .iter()
            .map(|t| PlacedTerminal { tag: "-Q1".into(), terminal: t.name.into(), at: [10.0 + t.at[0], 150.0 + t.at[1]] })
            .collect();
        let mut poles = PoleMap::default();
        let names = q.terminal_names(0);
        poles.add_device("-Q1", &names, &q.poles());
        let mut c = WireCmd::new(SnapSet::new(terminals, vec![ladder]), &[], Potentials::default())
            .with_power(poles, Default::default());
        let mut draw = |a: [f64; 2], b: [f64; 2]| {
            c.on_point([a[0], a[1], 0.0]);
            let step = match c.on_point([b[0], b[1], 0.0]) {
                CommandStep::NeedPoint => c.on_enter(), // extremo libre: Enter cierra
                other => other,
            };
            let CommandStep::CommitMany(ents) = step else { panic!() };
            let EntityType::LwPolyline(pl) = &ents[0] else { panic!() };
            let rec = pl.common.extended_data.get_record(xdata::APP).unwrap();
            (xdata::get(rec, "WIRE").unwrap().to_string(), ents.len())
        };
        // Barras L1, L2, L3 → entradas 1, 3, 5: el cable lleva el nombre del riel + punto de unión.
        assert_eq!(draw([5.0, 200.0], [5.0, 155.0]), ("L1".into(), 3));
        assert_eq!(draw([10.0, 195.0], [10.0, 155.0]), ("L2".into(), 3));
        assert_eq!(draw([15.0, 190.0], [15.0, 155.0]), ("L3".into(), 3));
        // Salidas 2, 4, 6 → misma base por columna + fase; sin riel no hay punto.
        assert_eq!(draw([5.0, 145.0], [5.0, 120.0]).0, "201L1");
        assert_eq!(draw([10.0, 145.0], [10.0, 120.0]).0, "201L2");
        assert_eq!(draw([15.0, 145.0], [15.0, 120.0]), ("201L3".into(), 2));
    }

    #[test]
    fn free_wire_outside_ladder_is_sequential_and_skips_existing() {
        let mut c = cmd(&["W1".to_string()]);
        c.on_point([500.0, 0.0, 0.0]);
        c.on_point([520.0, 3.0, 0.0]);
        let (pts, pairs, _) = wire_of(c.on_enter());
        assert_eq!(pts, vec![[500.0, 0.0], [520.0, 0.0]]);
        assert_eq!(pairs[1], "WIRE=W2");
        assert_eq!(pairs[3], "B=");
        assert!(matches!(c.on_enter(), CommandStep::Done));
    }
}
