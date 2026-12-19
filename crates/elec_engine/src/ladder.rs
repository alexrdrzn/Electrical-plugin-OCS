//! Escalera IEC: dos rieles de potencial horizontales (arriba y abajo) y
//! trayectorias de corriente verticales numeradas por columna.
//!
//! La columna es la referencia de posición de cada símbolo (hoja.columna),
//! base de las referencias cruzadas y de la numeración de cables.

use crate::symbols::Prim;
use crate::SheetRef;

#[derive(Debug, Clone, PartialEq)]
pub struct Ladder {
    pub sheet: u32,
    /// Esquina superior izquierda: inicio del riel superior.
    pub origin: [f64; 2],
    pub columns: u32,
    /// Ancho de cada columna (mm).
    pub spacing: f64,
    /// Distancia entre rieles (mm).
    pub height: f64,
    pub top_label: String,
    pub bottom_label: String,
}

impl Ladder {
    pub fn new(sheet: u32, origin: [f64; 2], columns: u32) -> Self {
        Self {
            sheet,
            origin,
            columns,
            spacing: 20.0,
            height: 120.0,
            top_label: "L+".into(),
            bottom_label: "M".into(),
        }
    }

    pub fn width(&self) -> f64 {
        self.columns as f64 * self.spacing
    }
    pub fn top_y(&self) -> f64 {
        self.origin[1]
    }
    pub fn bottom_y(&self) -> f64 {
        self.origin[1] - self.height
    }

    /// Centro X de la columna `n` (1..=columns).
    pub fn column_x(&self, n: u32) -> f64 {
        self.origin[0] + (n as f64 - 0.5) * self.spacing
    }

    /// Columna (1..) a la que pertenece un punto, si cae dentro de la escalera.
    pub fn column_at(&self, p: [f64; 2]) -> Option<u32> {
        let tol = 0.5;
        let inside_y = p[1] <= self.top_y() + tol && p[1] >= self.bottom_y() - tol;
        let dx = p[0] - self.origin[0];
        if !inside_y || dx < 0.0 || dx > self.width() {
            return None;
        }
        Some(((dx / self.spacing).floor() as u32 + 1).min(self.columns))
    }

    pub fn sheet_ref_at(&self, p: [f64; 2]) -> Option<SheetRef> {
        self.column_at(p).map(|line| SheetRef { sheet: self.sheet, line })
    }

    /// Riel (etiqueta, y) sobre el que cae un punto, con tolerancia.
    pub fn rail_at(&self, p: [f64; 2], tol: f64) -> Option<(&str, f64)> {
        let in_x = p[0] >= self.origin[0] - tol && p[0] <= self.origin[0] + self.width() + tol;
        if !in_x {
            return None;
        }
        if (p[1] - self.top_y()).abs() <= tol {
            Some((&self.top_label, self.top_y()))
        } else if (p[1] - self.bottom_y()).abs() <= tol {
            Some((&self.bottom_label, self.bottom_y()))
        } else {
            None
        }
    }

    /// Geometría: rieles, etiquetas y banda de números de columna.
    pub fn geometry(&self) -> Vec<Prim> {
        let (x0, x1) = (self.origin[0], self.origin[0] + self.width());
        let (yt, yb) = (self.top_y(), self.bottom_y());
        let (band0, band1) = (yt + 4.0, yt + 10.0);
        let mut v = vec![
            Prim::Line { a: [x0, yt], b: [x1, yt] },
            Prim::Line { a: [x0, yb], b: [x1, yb] },
            Prim::Line { a: [x0, band0], b: [x1, band0] },
            Prim::Line { a: [x0, band1], b: [x1, band1] },
        ];
        for i in 0..=self.columns {
            let x = x0 + i as f64 * self.spacing;
            v.push(Prim::Line { a: [x, band0], b: [x, band1] });
        }
        for n in 1..=self.columns {
            let label = n.to_string();
            let w = 0.9 * label.len() as f64;
            v.push(Prim::Text { at: [self.column_x(n) - w, band0 + 1.75], height: 2.5, value: label.into() });
        }
        v.push(Prim::Text { at: [x0 - 8.0, yt - 1.25], height: 2.5, value: self.top_label.clone().into() });
        v.push(Prim::Text { at: [x0 - 8.0, yb - 1.25], height: 2.5, value: self.bottom_label.clone().into() });
        v
    }

    /// Serializa a pares `clave=valor` (para XDATA).
    pub fn to_pairs(&self) -> Vec<String> {
        vec![
            "LADDER=1".into(),
            format!("SHEET={}", self.sheet),
            format!("X0={}", self.origin[0]),
            format!("Y0={}", self.origin[1]),
            format!("N={}", self.columns),
            format!("DX={}", self.spacing),
            format!("H={}", self.height),
            format!("TOP={}", self.top_label),
            format!("BOT={}", self.bottom_label),
        ]
    }

    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut m = std::collections::HashMap::new();
        for p in pairs {
            if let Some((k, v)) = p.split_once('=') {
                m.insert(k, v);
            }
        }
        if m.get("LADDER") != Some(&"1") {
            return None;
        }
        let f = |k: &str| m.get(k)?.parse::<f64>().ok();
        Some(Self {
            sheet: m.get("SHEET")?.parse().ok()?,
            origin: [f("X0")?, f("Y0")?],
            columns: m.get("N")?.parse().ok()?,
            spacing: f("DX")?,
            height: f("H")?,
            top_label: m.get("TOP")?.to_string(),
            bottom_label: m.get("BOT")?.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_and_rails() {
        let l = Ladder::new(3, [0.0, 200.0], 10);
        assert_eq!(l.column_x(1), 10.0);
        assert_eq!(l.column_at([10.0, 150.0]), Some(1));
        assert_eq!(l.column_at([199.0, 81.0]), Some(10));
        assert_eq!(l.column_at([200.0, 150.0]), Some(10));
        assert_eq!(l.column_at([210.0, 150.0]), None);
        assert_eq!(l.column_at([50.0, 60.0]), None);
        assert_eq!(l.sheet_ref_at([45.0, 100.0]).unwrap().to_string(), "3.3");
        assert_eq!(l.rail_at([50.0, 200.4], 1.0), Some(("L+", 200.0)));
        assert_eq!(l.rail_at([50.0, 80.0], 1.0), Some(("M", 80.0)));
        assert_eq!(l.rail_at([50.0, 150.0], 1.0), None);
    }

    #[test]
    fn pairs_roundtrip() {
        let mut l = Ladder::new(2, [10.0, 250.5], 8);
        l.top_label = "L1".into();
        let pairs = l.to_pairs();
        let back = Ladder::from_pairs(pairs.iter().map(String::as_str)).unwrap();
        assert_eq!(back, l);
        assert!(Ladder::from_pairs(["V=1"]).is_none());
    }

    #[test]
    fn geometry_has_rails_band_and_numbers() {
        let l = Ladder::new(1, [0.0, 0.0], 4);
        let g = l.geometry();
        let texts = g.iter().filter(|p| matches!(p, Prim::Text { .. })).count();
        assert_eq!(texts, 4 + 2);
        assert_eq!(g.len(), 4 + 5 + texts);
    }
}
