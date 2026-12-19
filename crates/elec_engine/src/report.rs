//! Reportes: lista de materiales, lista de cables, lista de E/S y verificación.
//!
//! Cada reporte es una [`Table`] que el plugin escribe como CSV y dibuja en el DWG.

use crate::panel::PanelSummary;
use crate::plc::Address;
use crate::symbols::Symbol;
use crate::wiring::Endpoint;
use crate::xref::{compute, ref_label, Element};
use crate::SheetRef;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub title: String,
    /// Nombre de archivo sin extensión.
    pub file: &'static str,
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// CSV con `;` (Excel en español) y comillas cuando hacen falta.
    pub fn to_csv(&self) -> String {
        let cell = |s: &str| {
            if s.contains([';', '"', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };
        let line = |cells: Vec<&str>| cells.into_iter().map(cell).collect::<Vec<_>>().join(";");
        let mut out = line(self.headers.clone());
        for r in &self.rows {
            out.push_str("\r\n");
            out.push_str(&line(r.iter().map(String::as_str).collect()));
        }
        out.push_str("\r\n");
        out
    }
}

/// Un símbolo colocado, tal como lo ve el reporte.
#[derive(Debug, Clone)]
pub struct Item {
    pub tag: String,
    pub symbol: Symbol,
    pub at: Option<SheetRef>,
    pub terminals: Vec<String>,
    /// Canales de E/S (`dirección|descripción|dispositivo`), solo en módulos PLC.
    pub io: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct WireItem {
    pub number: String,
    pub a: Endpoint,
    pub b: Endpoint,
    pub at: Option<SheetRef>,
}

/// Clave de orden natural: `K2` < `K10`, `101` < `101A` < `102`.
pub fn natural_key(s: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while chars.peek().is_some() {
        let text: String = std::iter::from_fn(|| chars.next_if(|c| !c.is_ascii_digit())).collect();
        let num: String = std::iter::from_fn(|| chars.next_if(char::is_ascii_digit)).collect();
        out.push((u64::MAX, text));
        out.push((num.parse().unwrap_or(0), String::new()));
    }
    out
}

fn endpoint_label(e: &Endpoint) -> String {
    match e {
        Endpoint::Terminal { tag, terminal } => format!("{tag}:{terminal}"),
        Endpoint::Rail { label } => format!("Riel {label}"),
        Endpoint::Free => "(libre)".into(),
    }
}

fn places(items: &[&Item]) -> String {
    let set: BTreeSet<SheetRef> = items.iter().filter_map(|i| i.at).collect();
    if set.is_empty() {
        return "/?".into();
    }
    set.into_iter().map(|r| ref_label(Some(r))).collect::<Vec<_>>().join(" ")
}

/// Lista de materiales: un renglón por designación (el aparato principal da la descripción).
pub fn bom(items: &[Item], panel: Option<&PanelSummary>) -> Table {
    let mut by_tag: BTreeMap<Vec<(u64, String)>, Vec<&Item>> = BTreeMap::new();
    for i in items {
        by_tag.entry(natural_key(&i.tag)).or_default().push(i);
    }
    let rows = by_tag
        .values()
        .enumerate()
        .map(|(n, parts)| {
            let main: Vec<&Item> = parts.iter().copied().filter(|i| !i.symbol.inherits_tag).collect();
            let strip = parts[0].symbol.is_terminal_block();
            let description = match main.first() {
                _ if strip => format!("Regleta de bornes ({} bornes)", parts.len()),
                Some(m) => m.symbol.name.to_string(),
                None => format!("{} (sin aparato principal)", parts[0].symbol.name),
            };
            vec![
                (n + 1).to_string(),
                parts[0].tag.clone(),
                description,
                if strip { parts.len() } else { main.len().max(1) }.to_string(),
                places(parts),
                String::new(),
                String::new(),
            ]
        })
        .collect::<Vec<_>>();
    let mut rows = rows;
    if let Some(p) = panel {
        let mut extra = |desc: String, qty: String| {
            rows.push(vec![(rows.len() + 1).to_string(), "—".into(), desc, qty, "Tablero".into(), String::new(), String::new()]);
        };
        extra(format!("Gabinete {}×{} mm", p.enclosure.0, p.enclosure.1), "1".into());
        extra("Riel DIN 35 mm (m)".into(), format!("{:.2}", p.rail_mm / 1000.0));
        extra("Canaleta ranurada 40×60 (m)".into(), format!("{:.2}", p.duct_mm / 1000.0));
    }
    Table {
        title: "Lista de materiales".into(),
        file: "materiales",
        headers: vec!["Pos", "Designación", "Descripción", "Cant.", "Ubicación", "Fabricante", "Referencia"],
        rows,
    }
}

/// Lista de cables: número, origen, destino y ubicación.
pub fn wire_list(wires: &[WireItem]) -> Table {
    let mut w: Vec<&WireItem> = wires.iter().collect();
    w.sort_by_key(|x| (natural_key(&x.number), x.at));
    Table {
        title: "Lista de cables".into(),
        file: "cables",
        headers: vec!["Cable", "Desde", "Hasta", "Ubicación"],
        rows: w
            .into_iter()
            .map(|x| vec![x.number.clone(), endpoint_label(&x.a), endpoint_label(&x.b), ref_label(x.at)])
            .collect(),
    }
}

/// Lista de E/S de PLC, en orden de dirección.
pub fn io_list(items: &[Item]) -> Table {
    let mut rows: Vec<(Option<Address>, Vec<String>)> = Vec::new();
    for m in items {
        for ch in &m.io {
            let mut f = ch.splitn(3, '|').map(String::from);
            let (addr, desc, dev) = (f.next().unwrap_or_default(), f.next().unwrap_or_default(), f.next().unwrap_or_default());
            rows.push((Address::parse(&addr), vec![addr, desc, dev, m.tag.clone(), ref_label(m.at)]));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    Table {
        title: "Lista de E/S".into(),
        file: "es_plc",
        headers: vec!["Dirección", "Descripción", "Dispositivo", "Módulo", "Ubicación"],
        rows: rows.into_iter().map(|r| r.1).collect(),
    }
}

/// Potenciales: grupos de cables unidos por bornes o rieles comunes, con sus
/// números y los rieles que tocan.
fn potentials(wires: &[WireItem]) -> Vec<(Vec<String>, Vec<String>)> {
    let key = |e: &Endpoint| match e {
        Endpoint::Free => None,
        e => Some(e.encode()),
    };
    // Unión-búsqueda sobre los cables.
    let mut parent: Vec<usize> = (0..wires.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let mut first: BTreeMap<String, usize> = BTreeMap::new();
    for (i, w) in wires.iter().enumerate() {
        for k in [key(&w.a), key(&w.b)].into_iter().flatten() {
            match first.get(&k) {
                Some(&j) => {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                    parent[a] = b;
                }
                None => {
                    first.insert(k, i);
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for (i, w) in wires.iter().enumerate() {
        let g = groups.entry(root(&mut parent, i)).or_default();
        g.0.insert(w.number.clone());
        for e in [&w.a, &w.b] {
            if let Endpoint::Rail { label } = e {
                g.1.insert(label.clone());
            }
        }
    }
    let sorted = |s: BTreeSet<String>| {
        let mut v: Vec<String> = s.into_iter().collect();
        v.sort_by_key(|x| natural_key(x));
        v
    };
    groups.into_values().map(|(n, r)| (sorted(n), sorted(r))).collect()
}

/// Verificación del esquema; un renglón `OK` si no hay observaciones.
pub fn check(items: &[Item], wires: &[WireItem]) -> Table {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut add = |kind: &str, what: String, detail: String| rows.push(vec![kind.into(), what, detail]);

    let elements: Vec<Element> = items
        .iter()
        .map(|i| Element { tag: i.tag.clone(), kind: i.symbol.kind, terminals: i.terminals.clone(), at: i.at })
        .collect();
    let x = compute(&elements);
    for o in &x.orphans {
        add("Contacto sin bobina", o.tag.clone(), ref_label(o.at));
    }
    // Una designación, un aparato: dos principales (bobinas incluidas) con la misma es un error.
    let mut seen: BTreeMap<&str, Vec<Option<SheetRef>>> = BTreeMap::new();
    let mut numbers: BTreeMap<(&str, &str), u32> = BTreeMap::new();
    for i in items.iter().filter(|i| !i.symbol.inherits_tag) {
        if i.symbol.is_terminal_block() {
            *numbers.entry((i.tag.as_str(), i.terminals[0].as_str())).or_default() += 1;
        } else {
            seen.entry(i.tag.as_str()).or_default().push(i.at);
        }
    }
    for ((tag, n), _) in numbers.into_iter().filter(|(_, c)| *c > 1) {
        add("Borne repetido", format!("{tag}:{n}"), String::new());
    }
    for (tag, at) in seen.into_iter().filter(|(_, v)| v.len() > 1) {
        let at: Vec<String> = at.into_iter().map(ref_label).collect();
        add("Designación repetida", tag.to_string(), at.join(" "));
    }

    let mut connected: BTreeSet<(String, String)> = BTreeSet::new();
    for w in wires {
        for e in [&w.a, &w.b] {
            match e {
                Endpoint::Terminal { tag, terminal } => {
                    connected.insert((tag.clone(), terminal.clone()));
                }
                Endpoint::Free => add("Cable con extremo libre", w.number.clone(), ref_label(w.at)),
                Endpoint::Rail { .. } => {}
            }
        }
    }
    // Los módulos PLC tienen canales de reserva: no se revisan.
    for i in items.iter().filter(|i| i.symbol.class != "A") {
        let mut free: Vec<&str> = i
            .terminals
            .iter()
            .filter(|t| !connected.contains(&(i.tag.clone(), t.to_string())))
            .map(String::as_str)
            .collect();
        free.dedup();
        if !free.is_empty() {
            add("Borne sin conectar", i.tag.clone(), format!("{} {}", free.join(", "), ref_label(i.at)));
        }
    }

    for (numbers, rails) in potentials(wires) {
        if rails.len() > 1 {
            add("Cortocircuito entre rieles", rails.join(" — "), numbers.join(", "));
        } else if numbers.len() > 1 {
            add("Potencial con varios números", numbers.join(", "), String::new());
        }
    }

    if rows.is_empty() {
        rows.push(vec!["OK".into(), "—".into(), "Sin observaciones".into()]);
    }
    Table { title: "Verificación".into(), file: "verificacion", headers: vec!["Tipo", "Elemento", "Detalle"], rows }
}

/// Plano de bornes: por regleta y número, los cables y a dónde van.
pub fn terminal_plan(items: &[Item], wires: &[WireItem]) -> Table {
    let mut strips: Vec<&Item> = items.iter().filter(|i| i.symbol.is_terminal_block()).collect();
    strips.sort_by_key(|i| (natural_key(&i.tag), natural_key(&i.terminals[0])));
    let rows = strips
        .into_iter()
        .map(|i| {
            let me = Endpoint::Terminal { tag: i.tag.clone(), terminal: i.terminals[0].clone() };
            let mut numbers = BTreeSet::new();
            let mut dest = Vec::new();
            for w in wires {
                let other = if w.a == me { &w.b } else if w.b == me { &w.a } else { continue };
                numbers.insert(w.number.clone());
                dest.push(endpoint_label(other));
            }
            dest.resize(2, String::new());
            let numbers: Vec<String> = numbers.into_iter().collect();
            vec![i.tag.clone(), i.terminals[0].clone(), numbers.join(", "), dest[0].clone(), dest[1..].join(", "), ref_label(i.at)]
        })
        .collect();
    Table {
        title: "Plano de bornes".into(),
        file: "bornes",
        headers: vec!["Regleta", "Borne", "Cable", "Destino 1", "Destino 2", "Ubicación"],
        rows,
    }
}

/// Todos los reportes, en el orden en que se dibujan.
pub fn all(items: &[Item], wires: &[WireItem], panel: Option<&PanelSummary>) -> Vec<Table> {
    let mut v = vec![bom(items, panel), wire_list(wires)];
    for t in [terminal_plan(items, wires), io_list(items)] {
        if !t.rows.is_empty() {
            v.push(t);
        }
    }
    v.push(check(items, wires));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbols::find;

    fn item(tag: &str, sym: &str, sheet: u32, line: u32, ordinal: u32) -> Item {
        let symbol = find(sym).unwrap();
        Item {
            tag: tag.into(),
            terminals: symbol.terminal_names(ordinal),
            symbol,
            at: Some(SheetRef { sheet, line }),
            io: vec![],
        }
    }

    fn t(tag: &str, terminal: &str) -> Endpoint {
        Endpoint::Terminal { tag: tag.into(), terminal: terminal.into() }
    }

    #[test]
    fn terminal_strips() {
        let items = [
            item("-X1", "IEC_BORNE", 1, 1, 2),
            item("-X1", "IEC_BORNE", 1, 2, 1),
            item("-X1", "IEC_BORNE", 1, 3, 1),
            item("-K1", "IEC_BOBINA", 1, 1, 0),
        ];
        let wires = [
            WireItem { number: "101".into(), a: t("-K1", "A2"), b: t("-X1", "2"), at: None },
            WireItem { number: "101".into(), a: t("-X1", "2"), b: Endpoint::Rail { label: "M".into() }, at: None },
        ];
        let plan = terminal_plan(&items, &wires);
        assert_eq!(plan.rows[2], ["-X1", "2", "101", "-K1:A2", "Riel M", "/1.1"]);
        assert_eq!(plan.rows[0][1], "1");
        let kinds: Vec<_> = check(&items, &wires).rows.into_iter().map(|r| r[0].clone()).collect();
        assert!(kinds.contains(&"Borne repetido".to_string()));
        assert!(!kinds.contains(&"Designación repetida".to_string()));
        let kinds: Vec<_> = check(&items, &[
            WireItem { number: "201C".into(), a: t("-K1", "A2"), b: t("-X1", "1"), at: None },
            WireItem { number: "M".into(), a: t("-X1", "1"), b: Endpoint::Rail { label: "M".into() }, at: None },
            WireItem { number: "L+".into(), a: Endpoint::Rail { label: "L+".into() }, b: t("-K1", "A1"), at: None },
            WireItem { number: "M".into(), a: t("-K1", "A1"), b: Endpoint::Rail { label: "M".into() }, at: None },
        ])
        .rows
        .into_iter()
        .map(|r| format!("{} {}", r[0], r[1]))
        .collect();
        assert!(kinds.contains(&"Cortocircuito entre rieles L+ — M".to_string()), "{kinds:?}");
        let summary = PanelSummary { enclosure: (300.0, 400.0), rail_mm: 1500.0, duct_mm: 2000.0 };
        let b = bom(&items, Some(&summary));
        assert_eq!(b.rows[1][2], "Regleta de bornes (3 bornes)");
        assert_eq!(b.rows[1][3], "3");
        assert_eq!(b.rows[3][3], "1.50");
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["K10", "K2", "101A", "102", "101", "L+"];
        v.sort_by_key(|s| natural_key(s));
        assert_eq!(v, ["101", "101A", "102", "K2", "K10", "L+"]);
    }

    #[test]
    fn bom_groups_by_tag() {
        let items = [
            item("-K10", "IEC_BOBINA", 1, 3, 0),
            item("-K1", "IEC_BOBINA", 1, 1, 0),
            item("-K1", "IEC_CONTACTO_NA", 1, 2, 1),
            item("-K1", "IEC_CONTACTOS_POTENCIA", 2, 1, 0),
            item("-K5", "IEC_CONTACTO_NC", 1, 4, 1),
        ];
        let b = bom(&items, None);
        let tags: Vec<_> = b.rows.iter().map(|r| r[1].as_str()).collect();
        assert_eq!(tags, ["-K1", "-K5", "-K10"]);
        assert_eq!(b.rows[0][2], items[1].symbol.name);
        assert_eq!(b.rows[0][4], "/1.1 /1.2 /2.1");
        assert!(b.rows[1][2].ends_with("(sin aparato principal)"));
    }

    #[test]
    fn checks_and_csv() {
        let mut m = item("-A1", "IEC_PLC_DI8", 3, 1, 0);
        m.io = vec!["I0.1|Marcha; banda|-S1".into(), "I0.0|Paro|-S0".into()];
        let items = [item("-S1", "IEC_PULSADOR_NA", 1, 1, 0), item("-S1", "IEC_PULSADOR_NC", 1, 2, 0), m];
        let wires = [
            WireItem { number: "L+".into(), a: Endpoint::Rail { label: "L+".into() }, b: t("-S1", "13"), at: None },
            WireItem { number: "L+".into(), a: Endpoint::Rail { label: "L+".into() }, b: t("-S1", "11"), at: None },
            WireItem { number: "102".into(), a: t("-S1", "12"), b: Endpoint::Rail { label: "M".into() }, at: None },
            WireItem { number: "101".into(), a: t("-S1", "14"), b: Endpoint::Free, at: Some(SheetRef { sheet: 1, line: 1 }) },
        ];
        let c = check(&items, &wires);
        let kinds: Vec<_> = c.rows.iter().map(|r| r[0].as_str()).collect();
        assert_eq!(kinds, ["Designación repetida", "Cable con extremo libre"]);
        let io = io_list(&items);
        assert_eq!(io.rows[0][0], "I0.0");
        assert!(io.to_csv().contains("I0.1;\"Marcha; banda\";-S1;-A1;/3.1"));
        assert_eq!(all(&items, &wires, None).len(), 4);
        let w = wire_list(&wires);
        assert_eq!(w.rows[2], ["L+", "Riel L+", "-S1:13", "/?"]);
    }
}
