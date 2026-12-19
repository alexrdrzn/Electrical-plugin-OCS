//! `EL_WIRE`: dibuja cables ortogonales que se enganchan a terminales y rieles.
//!
//! Cada clic agrega un tramo ortogonal. Al llegar a un terminal o riel el cable
//! se cierra solo, se numera y el comando queda listo para el siguiente.
//! Enter cierra un cable en un extremo libre; Enter sin cable en curso termina.

use crate::xdata;
use elec_engine::wire::{WireNumbering, WireScheme};
use elec_engine::wiring::{label_anchor, ortho, route_to, Endpoint, Potentials, SnapSet};
use ocs_plugin_api::host::codec::entities::{LwPolyline, Text};
use ocs_plugin_api::host::codec::types::{Vector2, Vector3};
use ocs_plugin_api::host::{CommandStep, EntityType, InteractiveCommand, PreviewWire};

pub const LAYER: &str = "EL_CABLES";
pub const LABEL_LAYER: &str = "EL_NUMEROS";
const SNAP_COLOR: Option<[f32; 4]> = Some([0.0, 0.85, 0.3, 1.0]);

pub struct WireCmd {
    snaps: SnapSet,
    by_line: WireNumbering,
    sequential: WireNumbering,
    potentials: Potentials,
    points: Vec<[f64; 2]>,
    start: Endpoint,
    done: u32,
}

impl WireCmd {
    pub fn new(snaps: SnapSet, existing_numbers: &[String], potentials: Potentials) -> Self {
        let mut by_line = WireNumbering::new(WireScheme::LineReference, "");
        let mut sequential = WireNumbering::new(WireScheme::Sequential, "W");
        for n in existing_numbers {
            by_line.reserve(n.clone());
            sequential.reserve(n.clone());
        }
        Self { snaps, by_line, sequential, potentials, points: Vec::new(), start: Endpoint::Free, done: 0 }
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
        // Mismo potencial que un cable ya conectado a alguno de sus extremos → mismo número.
        let num = match self.potentials.lookup(&start, &end) {
            Some(n) => n.to_string(),
            None => {
                self.points = pts.clone();
                let n = self.assign_number();
                self.points.clear();
                n
            }
        };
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
        CommandStep::CommitMany(ents)
    }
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
        assert_eq!(pairs, vec!["V=1", "WIRE=103", "A=RAIL:L+", "B=-K1:A1"]);
        assert_eq!(label, "103");
        // Otro cable al mismo borne: mismo potencial, mismo número.
        c.on_point([70.0, 150.0, 0.0]);
        c.on_point([70.0, 120.0, 0.0]);
        let (_, pairs, _) = wire_of(c.on_point([50.0, 105.0, 0.0]));
        assert_eq!(pairs[1], "WIRE=103");
        // Un cable nuevo sin conexión común en la misma columna lleva sufijo.
        c.on_point([45.0, 150.0, 0.0]);
        c.on_point([45.0, 120.0, 0.0]);
        let (_, pairs, _) = wire_of(c.on_enter());
        assert_eq!(pairs[1], "WIRE=103A");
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
