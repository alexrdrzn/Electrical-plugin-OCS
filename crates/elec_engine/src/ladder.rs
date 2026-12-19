//! Escalera IEC: rieles de potencial horizontales y trayectorias de corriente
//! verticales numeradas por columna.
//!
//! Rieles: todos menos el último se apilan arriba (separados [`RAIL_GAP`]);
//! el último va abajo. Control: `L+` / `M`. Fuerza: `L1`, `L2`, `L3` arriba y
//! `PE` abajo.
//!
//! La columna es la referencia de posición de cada símbolo (hoja.columna),
//! base de las referencias cruzadas y de la numeración de cables.

use crate::symbols::Prim;
use crate::SheetRef;

/// Separación entre rieles apilados (mm).
pub const RAIL_GAP: f64 = 5.0;

pub const CONTROL_RAILS: &[&str] = &["L+", "M"];
pub const POWER_RAILS: &[&str] = &["L1", "L2", "L3", "PE"];

#[derive(Debug, Clone, PartialEq)]
pub struct Ladder {
    pub sheet: u32,
    /// Esquina superior izquierda: inicio del primer riel.
    pub origin: [f64; 2],
    pub columns: u32,
    /// Ancho de cada columna (mm).
    pub spacing: f64,
    /// Distancia entre el primer y el último riel (mm).
    pub height: f64,
    /// Etiquetas de los rieles, de arriba abajo; el último va en la parte inferior.
    pub rails: Vec<String>,
}

impl Ladder {
    pub fn new(sheet: u32, origin: [f64; 2], columns: u32) -> Self {
        Self::with_rails(sheet, origin, columns, CONTROL_RAILS)
    }

    pub fn with_rails(sheet: u32, origin: [f64; 2], columns: u32, rails: &[&str]) -> Self {
        Self {
            sheet,
            origin,
            columns,
            spacing: 20.0,
            height: 120.0,
            rails: rails.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Lista de rieles tecleada por el usuario: `L1,L2,L3,PE` (también con espacios).
    pub fn parse_rails(text: &str) -> Option<Vec<String>> {
        let v: Vec<String> = text
            .split([',', ' ', ';'])
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        let valid = |s: &String| s.len() <= 6 && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-".contains(c));
        let unique = v.iter().collect::<std::collections::HashSet<_>>().len() == v.len();
        (!v.is_empty() && v.len() <= 8 && unique && v.iter().all(valid)).then_some(v)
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

    /// Altura (y) de cada riel, en el orden de `rails`.
    pub fn rail_ys(&self) -> Vec<f64> {
        let n = self.rails.len();
        (0..n)
            .map(|i| if n >= 2 && i == n - 1 { self.bottom_y() } else { self.top_y() - i as f64 * RAIL_GAP })
            .collect()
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

    /// Riel (etiqueta, y) más cercano a un punto, dentro de la tolerancia.
    pub fn rail_at(&self, p: [f64; 2], tol: f64) -> Option<(&str, f64)> {
        let in_x = p[0] >= self.origin[0] - tol && p[0] <= self.origin[0] + self.width() + tol;
        if !in_x {
            return None;
        }
        self.rails
            .iter()
            .zip(self.rail_ys())
            .filter(|(_, y)| (p[1] - y).abs() <= tol)
            .min_by(|a, b| (p[1] - a.1).abs().total_cmp(&(p[1] - b.1).abs()))
            .map(|(l, y)| (l.as_str(), y))
    }

    /// Geometría: rieles, etiquetas y banda de números de columna.
    pub fn geometry(&self) -> Vec<Prim> {
        let (x0, x1) = (self.origin[0], self.origin[0] + self.width());
        let yt = self.top_y();
        let (band0, band1) = (yt + 4.0, yt + 10.0);
        let mut v: Vec<Prim> = self.rail_ys().into_iter().map(|y| Prim::Line { a: [x0, y], b: [x1, y] }).collect();
        v.push(Prim::Line { a: [x0, band0], b: [x1, band0] });
        v.push(Prim::Line { a: [x0, band1], b: [x1, band1] });
        for i in 0..=self.columns {
            let x = x0 + i as f64 * self.spacing;
            v.push(Prim::Line { a: [x, band0], b: [x, band1] });
        }
        for n in 1..=self.columns {
            let label = n.to_string();
            let w = 0.9 * label.len() as f64;
            v.push(Prim::Text { at: [self.column_x(n) - w, band0 + 1.75], height: 2.5, value: label.into() });
        }
        for (label, y) in self.rails.iter().zip(self.rail_ys()) {
            v.push(Prim::Text { at: [x0 - 8.0, y - 1.0], height: 2.0, value: label.clone().into() });
        }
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
            format!("RAILS={}", self.rails.join(",")),
        ]
    }

    /// Lee pares `clave=valor`. Acepta el formato anterior (`TOP`/`BOT`).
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
        let rails = match m.get("RAILS") {
            Some(r) => r.split(',').map(str::to_string).collect(),
            None => vec![m.get("TOP")?.to_string(), m.get("BOT")?.to_string()],
        };
        Some(Self {
            sheet: m.get("SHEET")?.parse().ok()?,
            origin: [f("X0")?, f("Y0")?],
            columns: m.get("N")?.parse().ok()?,
            spacing: f("DX")?,
            height: f("H")?,
            rails,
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
    fn power_rails_stack_on_top() {
        let l = Ladder::with_rails(2, [0.0, 200.0], 4, POWER_RAILS);
        assert_eq!(l.rail_ys(), vec![200.0, 195.0, 190.0, 80.0]);
        assert_eq!(l.rail_at([10.0, 194.0], 2.0), Some(("L2", 195.0)));
        assert_eq!(l.rail_at([10.0, 191.5], 2.0), Some(("L3", 190.0)));
        assert_eq!(l.rail_at([10.0, 81.0], 2.0), Some(("PE", 80.0)));
        assert_eq!(Ladder::with_rails(1, [0.0, 0.0], 1, &["L1"]).rail_ys(), vec![0.0]);
    }

    #[test]
    fn parse_rail_lists() {
        assert_eq!(Ladder::parse_rails("l1, L2 l3;pe").unwrap(), vec!["L1", "L2", "L3", "PE"]);
        assert_eq!(Ladder::parse_rails("L+,M").unwrap(), vec!["L+", "M"]);
        assert!(Ladder::parse_rails("").is_none());
        assert!(Ladder::parse_rails("L1,L1").is_none());
        assert!(Ladder::parse_rails("L1,X/Y").is_none());
    }

    #[test]
    fn pairs_roundtrip_and_legacy_format() {
        let l = Ladder::with_rails(2, [10.0, 250.5], 8, POWER_RAILS);
        let pairs = l.to_pairs();
        assert_eq!(Ladder::from_pairs(pairs.iter().map(String::as_str)).unwrap(), l);
        assert!(Ladder::from_pairs(["V=1"]).is_none());
        let legacy = ["LADDER=1", "SHEET=1", "X0=0", "Y0=200", "N=8", "DX=20", "H=120", "TOP=L+", "BOT=M"];
        assert_eq!(Ladder::from_pairs(legacy).unwrap(), Ladder::new(1, [0.0, 200.0], 8));
    }

    #[test]
    fn geometry_has_rails_band_and_numbers() {
        let l = Ladder::new(1, [0.0, 0.0], 4);
        let g = l.geometry();
        let texts = g.iter().filter(|p| matches!(p, Prim::Text { .. })).count();
        assert_eq!(texts, 4 + 2);
        assert_eq!(g.len(), 2 + 2 + 5 + texts);
    }
}
