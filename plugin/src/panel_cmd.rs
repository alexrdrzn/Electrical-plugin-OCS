//! `EL_PANEL`: dibuja el layout del tablero a partir del esquema.
//!
//! Interior (riel DIN, canaletas y huellas de los equipos) y puerta (mando y
//! señalización), a escala 1:1 en mm, debajo de las hojas. Capa `EL_TABLERO`.
//! Se regenera: cada ejecución borra el layout anterior, en un solo deshacer.

use crate::scan::Scan;
use crate::xdata;
use elec_engine::panel::{layout, Layout, PanelDevice, PanelSummary, Rect};
use elec_engine::symbols;
use ocs_plugin_api::host::codec::entities::{Circle, Line, LwPolyline, Text};
use ocs_plugin_api::host::codec::types::{Vector2, Vector3};
use ocs_plugin_api::host::{EntityType, HostApi};

pub const LAYER: &str = "EL_TABLERO";
/// Separación entre el interior y la puerta.
const DOOR_GAP: f64 = 100.0;

/// Equipos del esquema: uno por designación; las regletas cuentan sus bornes.
pub fn devices(scan: &Scan) -> Vec<PanelDevice> {
    let mut out: Vec<PanelDevice> = Vec::new();
    for d in &scan.devices {
        let Some(sym) = symbols::find(&d.symbol) else { continue };
        if sym.inherits_tag {
            continue;
        }
        let tag = d.tag.to_string();
        match out.iter_mut().find(|p| p.tag == tag) {
            Some(p) if sym.is_terminal_block() => p.terminals += 1,
            Some(_) => {}
            None => out.push(PanelDevice { tag, symbol: sym.id.to_string(), terminals: 1 }),
        }
    }
    out
}

pub fn summary_record(s: &PanelSummary) -> Vec<String> {
    vec![
        "PANEL=1".into(),
        format!("W={}", s.enclosure.0),
        format!("H={}", s.enclosure.1),
        format!("RAIL={:.0}", s.rail_mm),
        format!("DUCT={:.0}", s.duct_mm),
    ]
}

pub fn parse_summary(rec: &ocs_plugin_api::host::ExtendedDataRecord) -> Option<PanelSummary> {
    let n = |k| xdata::get(rec, k)?.parse::<f64>().ok();
    Some(PanelSummary { enclosure: (n("W")?, n("H")?), rail_mm: n("RAIL")?, duct_mm: n("DUCT")? })
}

struct Pen {
    o: [f64; 2],
    out: Vec<EntityType>,
}

impl Pen {
    fn tag(&self, c: &mut ocs_plugin_api::host::codec::entities::EntityCommon) {
        c.layer = LAYER.into();
        if c.extended_data.get_record(xdata::APP).is_none() {
            c.extended_data.upsert_record(xdata::record(["PANEL=0".to_string()]));
        }
    }
    fn p(&self, x: f64, y: f64) -> Vector3 {
        Vector3::new(self.o[0] + x, self.o[1] + y, 0.0)
    }
    fn rect(&mut self, r: Rect) {
        let pts = [[r.x, r.y], [r.x + r.w, r.y], [r.x + r.w, r.y + r.h], [r.x, r.y + r.h]];
        let mut pl = LwPolyline::from_points(pts.iter().map(|q| Vector2::new(self.o[0] + q[0], self.o[1] + q[1])).collect());
        pl.is_closed = true;
        self.tag(&mut pl.common);
        self.out.push(EntityType::LwPolyline(pl));
    }
    fn line(&mut self, a: [f64; 2], b: [f64; 2]) {
        let mut l = Line::from_points(self.p(a[0], a[1]), self.p(b[0], b[1]));
        self.tag(&mut l.common);
        self.out.push(EntityType::Line(l));
    }
    fn circle(&mut self, c: [f64; 2], r: f64) {
        let mut e = Circle::from_center_radius(self.p(c[0], c[1]), r);
        self.tag(&mut e.common);
        self.out.push(EntityType::Circle(e));
    }
    fn text(&mut self, v: &str, at: [f64; 2], h: f64) {
        let mut t = Text::with_value(v, self.p(at[0], at[1])).with_height(h);
        self.tag(&mut t.common);
        self.out.push(EntityType::Text(t));
    }
}

/// Entidades del layout con su esquina inferior izquierda en `o`.
pub fn entities(l: &Layout, o: [f64; 2]) -> Vec<EntityType> {
    let (w, h) = l.enclosure;
    let mut pen = Pen { o, out: Vec::new() };
    // El marco del gabinete lleva el resumen para la lista de materiales.
    let mut frame = LwPolyline::from_points(
        [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].iter().map(|q| Vector2::new(o[0] + q[0], o[1] + q[1])).collect(),
    );
    frame.is_closed = true;
    frame.common.extended_data.upsert_record(xdata::record(summary_record(&l.summary())));
    pen.tag(&mut frame.common);
    pen.out.push(EntityType::LwPolyline(frame));
    pen.text(&format!("Tablero — interior, gabinete {w}×{h} mm"), [0.0, h + 12.0], 10.0);

    for d in &l.ducts {
        pen.rect(*d);
    }
    for &(y, x0, x1) in &l.rails {
        pen.line([x0, y - 17.5], [x1, y - 17.5]);
        pen.line([x0, y + 17.5], [x1, y + 17.5]);
    }
    for p in &l.parts {
        pen.rect(p.rect);
        let r = p.rect;
        if p.label.contains('(') {
            // Regleta: una división por borne.
            let mut x = r.x + elec_engine::panel::TERMINAL_W;
            while x < r.x + r.w - 1.0 {
                pen.line([x, r.y], [x, r.y + r.h]);
                x += elec_engine::panel::TERMINAL_W;
            }
            pen.text(&p.label, [r.x, r.y - 7.0], 5.0);
        } else {
            pen.text(&p.label, [r.x + 3.0, r.y + r.h - 9.0], 5.0);
        }
    }

    // Puerta.
    let dx = w + DOOR_GAP;
    pen.rect(Rect { x: dx, y: 0.0, w, h });
    pen.text("Puerta — vista frontal", [dx, h + 12.0], 10.0);
    for (tag, c) in &l.door {
        let c = [dx + c[0], c[1]];
        pen.circle(c, 15.0);
        pen.circle(c, 11.0);
        pen.text(tag, [c[0] - 7.0, c[1] - 24.0], 5.0);
    }
    pen.out
}

/// Esquina inferior izquierda: debajo de las hojas, alineado con la primera.
fn origin(scan: &Scan, h: f64) -> [f64; 2] {
    let x = scan.ladders.iter().map(|l| l.origin[0]).fold(f64::NAN, f64::min);
    let y = scan.ladders.iter().map(|l| l.bottom_y()).fold(f64::NAN, f64::min);
    if x.is_nan() { [0.0, -h] } else { [x, y - 60.0 - h] }
}

pub fn update(host: &mut dyn HostApi, scan: Scan) {
    let devs = devices(&scan);
    let l = layout(&devs);
    if l.parts.is_empty() && l.door.is_empty() {
        host.push_error("No hay equipos de tablero en el esquema (interruptores, contactores, PLC, bornes, mando)");
        return;
    }
    let ents = entities(&l, origin(&scan, l.enclosure.1));
    host.begin_undo_group("Layout de tablero");
    if !scan.panel_ents.is_empty() {
        host.remove_entities(scan.panel_ents.clone());
    }
    host.add_entities(ents);
    host.end_undo_group();
    let s = l.summary();
    host.push_info(&format!(
        "Tablero: gabinete {}×{} mm, {} equipos en {} rieles ({:.2} m), {:.2} m de canaleta, {} elementos en puerta",
        s.enclosure.0,
        s.enclosure.1,
        l.parts.len(),
        l.rails.len(),
        s.rail_mm / 1000.0,
        s.duct_mm / 1000.0,
        l.door.len()
    ));
    for w in &l.warnings {
        host.push_error(w);
    }
}
