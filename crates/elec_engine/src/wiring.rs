//! Cables: puntos de conexión, snapping y enrutado ortogonal.

use crate::ladder::Ladder;

/// Extremo de un cable.
#[derive(Debug, Clone, PartialEq)]
pub enum Endpoint {
    /// Terminal de un dispositivo: designación + nombre del terminal.
    Terminal { tag: String, terminal: String },
    /// Riel de potencial de una escalera.
    Rail { label: String },
    /// Extremo libre.
    Free,
}

impl Endpoint {
    /// Forma textual para XDATA: `-K1:A1`, `RAIL:L+` o vacío.
    pub fn encode(&self) -> String {
        match self {
            Endpoint::Terminal { tag, terminal } => format!("{tag}:{terminal}"),
            Endpoint::Rail { label } => format!("RAIL:{label}"),
            Endpoint::Free => String::new(),
        }
    }

    pub fn decode(s: &str) -> Self {
        if s.is_empty() {
            Endpoint::Free
        } else if let Some(label) = s.strip_prefix("RAIL:") {
            Endpoint::Rail { label: label.into() }
        } else if let Some((tag, terminal)) = s.rsplit_once(':') {
            Endpoint::Terminal { tag: tag.into(), terminal: terminal.into() }
        } else {
            Endpoint::Free
        }
    }

    pub fn is_connected(&self) -> bool {
        !matches!(self, Endpoint::Free)
    }
}

/// Potenciales conocidos: qué número lleva cada extremo conectado.
///
/// Dos cables que comparten un borne (o un riel) están al mismo potencial y
/// llevan el mismo número, como en la numeración por potencial de IEC/EPLAN.
#[derive(Debug, Clone, Default)]
pub struct Potentials {
    by_endpoint: std::collections::HashMap<String, String>,
}

impl Potentials {
    /// Número que corresponde a un cable con estos extremos, si ya está definido:
    /// el nombre del riel si toca uno (`L+`, `M`); si no, el de un cable que ya
    /// comparte borne (el del inicio tiene prioridad).
    pub fn lookup<'a>(&'a self, a: &'a Endpoint, b: &'a Endpoint) -> Option<&'a str> {
        let rail = [a, b].into_iter().find_map(|e| match e {
            Endpoint::Rail { label } => Some(label.as_str()),
            _ => None,
        });
        rail.or_else(|| {
            [a, b]
                .into_iter()
                .filter(|e| e.is_connected())
                .find_map(|e| self.by_endpoint.get(&e.encode()))
                .map(String::as_str)
        })
    }

    /// Número del potencial de un extremo concreto, si se conoce.
    pub fn get<'a>(&'a self, e: &'a Endpoint) -> Option<&'a str> {
        match e {
            Endpoint::Rail { label } => Some(label.as_str()),
            _ => self.by_endpoint.get(&e.encode()).map(String::as_str),
        }
    }

    pub fn record(&mut self, a: &Endpoint, b: &Endpoint, number: &str) {
        for e in [a, b] {
            if e.is_connected() {
                self.by_endpoint.entry(e.encode()).or_insert_with(|| number.to_string());
            }
        }
    }
}

/// Terminal de un dispositivo ya colocado, en coordenadas del dibujo.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedTerminal {
    pub tag: String,
    pub terminal: String,
    pub at: [f64; 2],
}

/// Lo que se puede "enganchar" al dibujar un cable.
#[derive(Debug, Clone, Default)]
pub struct SnapSet {
    pub terminals: Vec<PlacedTerminal>,
    pub ladders: Vec<Ladder>,
    pub tolerance: f64,
}

impl SnapSet {
    pub fn new(terminals: Vec<PlacedTerminal>, ladders: Vec<Ladder>) -> Self {
        Self { terminals, ladders, tolerance: 2.0 }
    }

    /// Ajusta un punto al terminal más cercano (prioridad) o a un riel.
    pub fn snap(&self, p: [f64; 2]) -> ([f64; 2], Endpoint) {
        let d2 = |a: [f64; 2]| (a[0] - p[0]).powi(2) + (a[1] - p[1]).powi(2);
        if let Some(t) = self
            .terminals
            .iter()
            .filter(|t| d2(t.at) <= self.tolerance.powi(2))
            .min_by(|a, b| d2(a.at).total_cmp(&d2(b.at)))
        {
            return (t.at, Endpoint::Terminal { tag: t.tag.clone(), terminal: t.terminal.clone() });
        }
        for l in &self.ladders {
            if let Some((label, y)) = l.rail_at(p, self.tolerance) {
                return ([p[0], y], Endpoint::Rail { label: label.to_string() });
            }
        }
        (p, Endpoint::Free)
    }

    /// Escalera que contiene un punto (para la referencia de columna).
    pub fn ladder_at(&self, p: [f64; 2]) -> Option<&Ladder> {
        self.ladders.iter().find(|l| l.column_at(p).is_some())
    }
}

/// Fuerza un tramo ortogonal: conserva el eje de mayor desplazamiento.
pub fn ortho(prev: [f64; 2], p: [f64; 2]) -> [f64; 2] {
    if (p[0] - prev[0]).abs() >= (p[1] - prev[1]).abs() {
        [p[0], prev[1]]
    } else {
        [prev[0], p[1]]
    }
}

/// Une `prev` con un destino exacto (terminal o riel) en tramos ortogonales:
/// primero horizontal y luego vertical, porque los terminales IEC entran en vertical.
pub fn route_to(prev: [f64; 2], target: [f64; 2]) -> Vec<[f64; 2]> {
    let eps = 1e-9;
    if (prev[0] - target[0]).abs() < eps || (prev[1] - target[1]).abs() < eps {
        vec![target]
    } else {
        vec![[target[0], prev[1]], target]
    }
}

/// Punto donde rotular el número: centro del tramo más largo, desplazado a la derecha
/// (tramo vertical) o arriba (tramo horizontal).
pub fn label_anchor(points: &[[f64; 2]]) -> Option<([f64; 2], bool)> {
    let seg = points.windows(2).max_by(|a, b| {
        let len = |s: &[[f64; 2]]| (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
        len(a).total_cmp(&len(b))
    })?;
    let mid = [(seg[0][0] + seg[1][0]) / 2.0, (seg[0][1] + seg[1][1]) / 2.0];
    let vertical = (seg[1][0] - seg[0][0]).abs() < (seg[1][1] - seg[0][1]).abs();
    Some((if vertical { [mid[0] + 1.0, mid[1]] } else { [mid[0], mid[1] + 1.0] }, vertical))
}

/// Agrupa cables en potenciales: dos cables están en el mismo si comparten un
/// borne o un riel. Devuelve los índices de cada grupo, en orden.
pub fn potential_groups<'a>(ends: impl IntoIterator<Item = (&'a Endpoint, &'a Endpoint)>) -> Vec<Vec<usize>> {
    let ends: Vec<_> = ends.into_iter().collect();
    let mut parent: Vec<usize> = (0..ends.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let mut first: std::collections::HashMap<String, usize> = Default::default();
    for (i, (a, b)) in ends.iter().enumerate() {
        for e in [*a, *b] {
            if !e.is_connected() {
                continue;
            }
            match first.get(&e.encode()) {
                Some(&j) => {
                    let (x, y) = (root(&mut parent, i), root(&mut parent, j));
                    parent[x] = y;
                }
                None => {
                    first.insert(e.encode(), i);
                }
            }
        }
    }
    let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for i in 0..ends.len() {
        let r = root(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut v: Vec<Vec<usize>> = groups.into_values().collect();
    v.sort_by_key(|g| g[0]);
    v
}

/// Renumeración por potencial: un potencial lleva un solo número. Si toca un
/// riel, el del riel; si no, el más usado (en empate, el menor en orden natural).
/// Con dos rieles distintos (cortocircuito) no se toca. Devuelve (índice, número nuevo).
pub fn renumber(wires: &[(String, Endpoint, Endpoint)]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for g in potential_groups(wires.iter().map(|w| (&w.1, &w.2))) {
        let mut rails: Vec<&str> = g
            .iter()
            .flat_map(|&i| [&wires[i].1, &wires[i].2])
            .filter_map(|e| match e {
                Endpoint::Rail { label } => Some(label.as_str()),
                _ => None,
            })
            .collect();
        rails.sort();
        rails.dedup();
        let target = match rails.as_slice() {
            [rail] => rail.to_string(),
            [] => {
                let mut count: std::collections::BTreeMap<&str, usize> = Default::default();
                for &i in &g {
                    *count.entry(wires[i].0.as_str()).or_default() += 1;
                }
                let best = count.values().copied().max().unwrap_or(0);
                let mut c: Vec<&str> = count.into_iter().filter(|(_, n)| *n == best).map(|(k, _)| k).collect();
                c.sort_by_key(|k| crate::report::natural_key(k));
                c[0].to_string()
            }
            _ => continue,
        };
        out.extend(g.into_iter().filter(|&i| wires[i].0 != target).map(|i| (i, target.clone())));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapset() -> SnapSet {
        SnapSet::new(
            vec![
                PlacedTerminal { tag: "-K1".into(), terminal: "A1".into(), at: [10.0, 105.0] },
                PlacedTerminal { tag: "-K1".into(), terminal: "A2".into(), at: [10.0, 95.0] },
            ],
            vec![Ladder::new(1, [0.0, 200.0], 10)],
        )
    }

    #[test]
    fn endpoint_codec() {
        for e in [
            Endpoint::Terminal { tag: "+TC1-K1".into(), terminal: "A1".into() },
            Endpoint::Rail { label: "L+".into() },
            Endpoint::Free,
        ] {
            assert_eq!(Endpoint::decode(&e.encode()), e);
        }
    }

    #[test]
    fn snapping_prefers_terminals_then_rails() {
        let s = snapset();
        let (p, e) = s.snap([11.0, 104.0]);
        assert_eq!(p, [10.0, 105.0]);
        assert_eq!(e.encode(), "-K1:A1");
        let (p, e) = s.snap([30.0, 201.5]);
        assert_eq!(p, [30.0, 200.0]);
        assert_eq!(e.encode(), "RAIL:L+");
        assert_eq!(s.snap([50.0, 50.0]).1, Endpoint::Free);
        assert_eq!(s.ladder_at([30.0, 150.0]).unwrap().sheet, 1);
    }

    #[test]
    fn potentials_share_numbers_through_terminals() {
        let k1a1 = Endpoint::decode("-K1:A1");
        let s2 = Endpoint::decode("-S2:14");
        let aux = Endpoint::decode("-K1:14");
        let mut p = Potentials::default();
        p.record(&s2, &k1a1, "101B");
        assert_eq!(p.lookup(&aux, &k1a1), Some("101B"));
        assert_eq!(p.lookup(&Endpoint::Free, &Endpoint::Free), None);
        p.record(&aux, &k1a1, "101B");
        assert_eq!(p.lookup(&aux, &Endpoint::Free), Some("101B"));
    }

    #[test]
    fn rails_name_their_potential() {
        let mut p = Potentials::default();
        let rail = Endpoint::decode("RAIL:L+");
        let s1 = Endpoint::decode("-S1:11");
        assert_eq!(p.lookup(&s1, &rail), Some("L+"));
        p.record(&rail, &s1, "L+");
        assert_eq!(p.lookup(&s1, &Endpoint::Free), Some("L+"));
        // El riel manda aunque el borne ya tuviera otro número.
        p.record(&Endpoint::decode("-K1:A2"), &Endpoint::Free, "101C");
        assert_eq!(p.lookup(&Endpoint::decode("-K1:A2"), &Endpoint::decode("RAIL:M")), Some("M"));
    }

    #[test]
    fn orthogonal_routing() {
        assert_eq!(ortho([0.0, 0.0], [10.0, 3.0]), [10.0, 0.0]);
        assert_eq!(ortho([0.0, 0.0], [2.0, -9.0]), [0.0, -9.0]);
        assert_eq!(route_to([0.0, 200.0], [10.0, 105.0]), vec![[10.0, 200.0], [10.0, 105.0]]);
        assert_eq!(route_to([10.0, 200.0], [10.0, 105.0]), vec![[10.0, 105.0]]);
    }

    #[test]
    fn label_on_longest_segment() {
        let (p, vertical) = label_anchor(&[[0.0, 200.0], [10.0, 200.0], [10.0, 105.0]]).unwrap();
        assert!(vertical);
        assert_eq!(p, [11.0, 152.5]);
        assert!(label_anchor(&[[0.0, 0.0]]).is_none());
    }

    #[test]
    fn renumber_by_potential() {
        let t = |tag: &str, n: &str| Endpoint::Terminal { tag: tag.into(), terminal: n.into() };
        let rail = |l: &str| Endpoint::Rail { label: l.into() };
        let w = |n: &str, a: Endpoint, b: Endpoint| (n.to_string(), a, b);
        let wires = vec![
            w("201C", t("-K1", "A2"), t("-X1", "1")),
            w("M", t("-X1", "1"), rail("M")),
            w("205", t("-S1", "12"), t("-S2", "13")),
            w("201", t("-S2", "13"), t("-K2", "A1")),
            w("201", t("-K2", "A1"), t("-H1", "X1")),
            w("W1", t("-H9", "X1"), Endpoint::Free),
        ];
        assert_eq!(renumber(&wires), vec![(0, "M".to_string()), (2, "201".to_string())]);
        // Cortocircuito L+ — M: no se renumera nada de ese potencial.
        let mut short = wires.clone();
        short.push(w("L+", rail("L+"), t("-K3", "A1")));
        short.push(w("201C", t("-K3", "A1"), t("-K1", "A2")));
        assert_eq!(renumber(&short), vec![(2, "201".to_string())]);
    }
}
