//! Layout 2D del tablero: equipos en riel DIN con canaletas, y puerta con
//! los elementos de mando y señalización. Medidas en mm.
//!
//! Interior: canaleta perimetral; entre cada par de rieles, una canaleta
//! horizontal. Los equipos se acomodan de izquierda a derecha y por grupos
//! (protección, maniobra, PLC, bornes). Se elige el gabinete estándar más
//! chico donde cabe todo.

/// Medidas estándar de gabinete (ancho × alto).
pub const ENCLOSURES: &[(f64, f64)] = &[
    (300.0, 400.0),
    (400.0, 500.0),
    (400.0, 600.0),
    (500.0, 700.0),
    (600.0, 800.0),
    (800.0, 1000.0),
    (800.0, 1200.0),
    (1000.0, 1200.0),
    (1200.0, 1600.0),
];
/// Margen interior (lámina de montaje).
pub const MARGIN: f64 = 20.0;
/// Ancho de canaleta (40×60 mm).
pub const DUCT: f64 = 40.0;
/// Ancho del riel DIN.
pub const RAIL: f64 = 35.0;
/// Ancho de un borne de paso (2.5 mm²) y de la tapa final.
pub const TERMINAL_W: f64 = 6.2;
const END_PLATE: f64 = 2.0;
const TERMINAL_H: f64 = 47.0;
/// Holgura de cada fila hacia las canaletas (cableado y tapas).
const ROW_CLEAR: f64 = 20.0;
/// Separación entre grupos de equipos en un mismo riel.
const GROUP_GAP: f64 = 10.0;
/// Paso de los elementos de puerta (Ø22 mm con su bisel).
const DOOR_PITCH: f64 = 40.0;

/// Equipo del esquema que va en el tablero.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelDevice {
    pub tag: String,
    pub symbol: String,
    /// Bornes de la regleta (solo `IEC_BORNE`).
    pub terminals: u32,
}

/// Dónde va un equipo: en riel (ancho, alto, grupo) o en la puerta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mount {
    Rail { w: f64, h: f64, group: u8 },
    Door,
}

/// Huella según el símbolo; `None` si no va en el tablero (motores, contactos…).
pub fn mount(symbol: &str, terminals: u32) -> Option<Mount> {
    let rail = |w, h, group| Some(Mount::Rail { w, h, group });
    match symbol {
        "IEC_INTERRUPTOR_3P" => rail(54.0, 90.0, 0),
        "IEC_GUARDAMOTOR" => rail(45.0, 90.0, 0),
        "IEC_BOBINA" => rail(45.0, 85.0, 1),
        "IEC_RELE_TERMICO" => rail(45.0, 75.0, 1),
        s if s.starts_with("IEC_PLC_") => rail(45.0, 100.0, 2),
        "IEC_BORNE" => rail(terminals as f64 * TERMINAL_W + END_PLATE, TERMINAL_H, 3),
        "IEC_PULSADOR_NA" | "IEC_PULSADOR_NC" | "IEC_LAMPARA" => Some(Mount::Door),
        _ => None,
    }
}

/// Rectángulo: esquina inferior izquierda, ancho y alto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub tag: String,
    pub label: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// Gabinete elegido (ancho, alto).
    pub enclosure: (f64, f64),
    /// Rieles DIN: y del eje, x inicial y final (coordenadas locales: origen abajo a la izquierda).
    pub rails: Vec<(f64, f64, f64)>,
    pub ducts: Vec<Rect>,
    pub parts: Vec<Placed>,
    /// Puerta: centros de los elementos (Ø22).
    pub door: Vec<(String, [f64; 2])>,
    pub warnings: Vec<String>,
}

/// Materiales del tablero para la lista de materiales.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelSummary {
    pub enclosure: (f64, f64),
    pub rail_mm: f64,
    pub duct_mm: f64,
}

impl Layout {
    pub fn summary(&self) -> PanelSummary {
        PanelSummary { enclosure: self.enclosure, rail_mm: self.rail_length(), duct_mm: self.duct_length() }
    }

    pub fn rail_length(&self) -> f64 {
        self.rails.iter().map(|r| r.2 - r.1).sum()
    }
    pub fn duct_length(&self) -> f64 {
        self.ducts.iter().map(|d| d.w.max(d.h)).sum()
    }
}

/// Filas de equipos para un ancho útil dado.
fn rows(items: &[(String, String, f64, f64, u8)], usable: f64) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut x = 0.0;
    let mut last_group = None;
    for (i, it) in items.iter().enumerate() {
        let gap = if last_group.is_some_and(|g| g != it.4) { GROUP_GAP } else { 0.0 };
        if x + gap + it.2 > usable && !rows.last().unwrap().is_empty() {
            rows.push(Vec::new());
            x = 0.0;
        } else {
            x += gap;
        }
        x += it.2;
        last_group = Some(it.4);
        rows.last_mut().unwrap().push(i);
    }
    rows
}

/// Alto necesario: canaletas arriba, entre filas y abajo, más el alto de cada fila.
fn height_needed(items: &[(String, String, f64, f64, u8)], rows: &[Vec<usize>]) -> f64 {
    let content: f64 = rows.iter().map(|r| r.iter().map(|&i| items[i].3).fold(RAIL, f64::max) + ROW_CLEAR).sum();
    2.0 * MARGIN + (rows.len() + 1) as f64 * DUCT + content
}

pub fn layout(devices: &[PanelDevice]) -> Layout {
    let mut items: Vec<(String, String, f64, f64, u8)> = Vec::new();
    let mut door = Vec::new();
    for d in devices {
        match mount(&d.symbol, d.terminals) {
            Some(Mount::Rail { w, h, group }) => {
                let label = if d.symbol == "IEC_BORNE" { format!("{} ({})", d.tag, d.terminals) } else { d.tag.clone() };
                items.push((d.tag.clone(), label, w, h, group));
            }
            Some(Mount::Door) => door.push(d.tag.clone()),
            None => {}
        }
    }
    items.sort_by_key(|i| (i.4, crate::report::natural_key(&i.0)));
    door.sort_by_key(|t| crate::report::natural_key(t));

    let mut out = Layout::default();
    let fits = ENCLOSURES.iter().copied().find(|&(w, h)| {
        let usable = w - 2.0 * (MARGIN + DUCT);
        items.iter().all(|i| i.2 <= usable) && height_needed(&items, &rows(&items, usable)) <= h
    });
    let (w, h) = fits.unwrap_or_else(|| {
        out.warnings.push("Los equipos no caben en el gabinete más grande: revisa el layout".into());
        *ENCLOSURES.last().unwrap()
    });
    out.enclosure = (w, h);
    let usable = w - 2.0 * (MARGIN + DUCT);
    let rows = rows(&items, usable);

    // Canaletas verticales a los lados y horizontales entre filas.
    let (x0, x1) = (MARGIN, w - MARGIN);
    let inner = (x0 + DUCT, x1 - DUCT);
    let mut y = h - MARGIN;
    let bottom_y = MARGIN.min(h - height_needed(&items, &rows) + MARGIN);
    out.ducts.push(Rect { x: x0, y: bottom_y, w: DUCT, h: y - bottom_y });
    out.ducts.push(Rect { x: x1 - DUCT, y: bottom_y, w: DUCT, h: y - bottom_y });
    for r in &rows {
        out.ducts.push(Rect { x: inner.0, y: y - DUCT, w: inner.1 - inner.0, h: DUCT });
        y -= DUCT;
        let row_h = r.iter().map(|&i| items[i].3).fold(RAIL, f64::max) + ROW_CLEAR;
        let axis = y - row_h / 2.0;
        out.rails.push((axis, inner.0, inner.1));
        let mut x = inner.0;
        let mut last_group = None;
        for &i in r {
            let (tag, label, pw, ph, group) = &items[i];
            if last_group.is_some_and(|g| g != *group) {
                x += GROUP_GAP;
            }
            out.parts.push(Placed { tag: tag.clone(), label: label.clone(), rect: Rect { x, y: axis - ph / 2.0, w: *pw, h: *ph } });
            x += pw;
            last_group = Some(*group);
        }
        y -= row_h;
    }
    out.ducts.push(Rect { x: inner.0, y: y - DUCT, w: inner.1 - inner.0, h: DUCT });

    // Puerta: rejilla centrada en la mitad superior.
    let per_row = ((w - 2.0 * MARGIN) / DOOR_PITCH).floor().max(1.0) as usize;
    let n = per_row.min(door.len()) as f64;
    for (i, tag) in door.into_iter().enumerate() {
        let (r, c) = (i / per_row, i % per_row);
        let start = w / 2.0 - (n - 1.0) * DOOR_PITCH / 2.0;
        out.door.push((tag, [start + c as f64 * DOOR_PITCH, h * 0.75 - r as f64 * DOOR_PITCH]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(tag: &str, symbol: &str, terminals: u32) -> PanelDevice {
        PanelDevice { tag: tag.into(), symbol: symbol.into(), terminals }
    }

    #[test]
    fn small_starter_fits_small_enclosure() {
        let l = layout(&[
            d("-K1", "IEC_BOBINA", 0),
            d("-Q1", "IEC_GUARDAMOTOR", 0),
            d("-F1", "IEC_RELE_TERMICO", 0),
            d("-M1", "IEC_MOTOR_3F", 0),
            d("-X1", "IEC_BORNE", 6),
            d("-S1", "IEC_PULSADOR_NC", 0),
            d("-H1", "IEC_LAMPARA", 0),
        ]);
        assert_eq!(l.enclosure, (300.0, 400.0));
        let tags: Vec<_> = l.parts.iter().map(|p| p.tag.as_str()).collect();
        assert_eq!(tags, ["-Q1", "-F1", "-K1", "-X1"]);
        assert_eq!(l.parts[3].label, "-X1 (6)");
        assert_eq!(l.door.len(), 2);
        assert!(l.warnings.is_empty());
        // Nada se sale del gabinete ni se encima.
        for p in &l.parts {
            assert!(p.rect.x >= MARGIN + DUCT && p.rect.x + p.rect.w <= 300.0 - MARGIN - DUCT + 1e-9);
            assert!(p.rect.y >= MARGIN && p.rect.y + p.rect.h <= 400.0 - MARGIN);
        }
        assert!(l.rail_length() > 0.0 && l.duct_length() > 0.0);
    }

    #[test]
    fn grows_enclosure_and_rows() {
        let mut devs: Vec<_> = (1..=12).map(|i| d(&format!("-K{i}"), "IEC_BOBINA", 0)).collect();
        devs.extend((1..=4).map(|i| d(&format!("-A{i}"), "IEC_PLC_DI8", 0)));
        let l = layout(&devs);
        assert_eq!(l.enclosure, (400.0, 600.0));
        assert_eq!(l.rails.len(), 3);
        assert_eq!(l.parts.len(), 16);
    }
}
