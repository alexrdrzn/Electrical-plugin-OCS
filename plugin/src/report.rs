//! `EL_REPORT`: genera los reportes del dibujo.
//!
//! - Tablas en el DWG (capa `EL_REPORTES`), a la derecha de la última escalera.
//!   Se regeneran: cada ejecución borra las anteriores, en un solo deshacer.
//! - CSV (`;`, UTF-8 con BOM para Excel) en `<dibujo>_reportes/` junto al DWG,
//!   si el dibujo ya está guardado.

use crate::scan::Scan;
use crate::xdata;
use elec_engine::report::{self, Item, Table, WireItem};
use elec_engine::symbols;
use ocs_plugin_api::host::codec::entities::{Line, Text};
use ocs_plugin_api::host::codec::types::Vector3;
use ocs_plugin_api::host::{EntityType, HostApi};

pub const LAYER: &str = "EL_REPORTES";
const TEXT_H: f64 = 2.0;
const TITLE_H: f64 = 3.5;
const ROW_H: f64 = 4.0;
/// Ancho aproximado de un carácter respecto a la altura del texto.
const CHAR_W: f64 = 0.8;
const GAP: f64 = 15.0;

pub fn items(scan: &Scan) -> (Vec<Item>, Vec<WireItem>) {
    let items = scan
        .devices
        .iter()
        .filter_map(|d| {
            let symbol = symbols::find(&d.symbol)?;
            Some(Item {
                tag: d.tag.to_string(),
                terminals: d.terminal_names(&symbol),
                symbol,
                at: scan.sheet_ref_at(d.at),
                io: d.io.clone(),
            })
        })
        .collect();
    let wires = scan
        .wires
        .iter()
        .map(|(n, a, b, p)| WireItem { number: n.clone(), a: a.clone(), b: b.clone(), at: scan.sheet_ref_at(*p) })
        .collect();
    (items, wires)
}

fn tagged<T>(mut e: T, file: &str, common: impl Fn(&mut T) -> &mut ocs_plugin_api::host::codec::entities::EntityCommon) -> T {
    let c = common(&mut e);
    c.layer = LAYER.into();
    c.extended_data.upsert_record(xdata::record([format!("REPORT={file}")]));
    e
}

fn text(value: &str, at: [f64; 2], h: f64, file: &str) -> EntityType {
    let t = Text::with_value(value, Vector3::new(at[0], at[1], 0.0)).with_height(h);
    EntityType::Text(tagged(t, file, |t| &mut t.common))
}

fn line(a: [f64; 2], b: [f64; 2], file: &str) -> EntityType {
    let l = Line::from_points(Vector3::new(a[0], a[1], 0.0), Vector3::new(b[0], b[1], 0.0));
    EntityType::Line(tagged(l, file, |l| &mut l.common))
}

/// Dibuja una tabla con su esquina superior izquierda en `at`; devuelve su ancho.
pub fn draw_table(t: &Table, at: [f64; 2], out: &mut Vec<EntityType>) -> f64 {
    let widths: Vec<f64> = (0..t.headers.len())
        .map(|c| {
            let chars = t.rows.iter().map(|r| r[c].chars().count()).chain([t.headers[c].chars().count()]).max().unwrap_or(1);
            chars as f64 * TEXT_H * CHAR_W + 3.0
        })
        .collect();
    let width: f64 = widths.iter().sum();
    let (x0, y0) = (at[0], at[1]);
    out.push(text(&t.title, [x0, y0 + 2.0], TITLE_H, t.file));
    let rows = t.rows.len() + 1;
    let y1 = y0 - rows as f64 * ROW_H;
    // Marco, líneas de renglón y separadores de columna.
    for i in 0..=rows {
        let y = y0 - i as f64 * ROW_H;
        out.push(line([x0, y], [x0 + width, y], t.file));
    }
    let mut x = x0;
    for w in widths.iter().chain([&0.0]) {
        out.push(line([x, y0], [x, y1], t.file));
        x += w;
    }
    let cells = std::iter::once(t.headers.iter().map(|h| h.to_string()).collect::<Vec<_>>()).chain(t.rows.iter().cloned());
    for (r, row) in cells.enumerate() {
        let y = y0 - (r as f64 + 1.0) * ROW_H + (ROW_H - TEXT_H) / 2.0;
        let mut x = x0;
        for (c, v) in row.iter().enumerate() {
            if !v.is_empty() {
                out.push(text(v, [x + 1.5, y], TEXT_H, t.file));
            }
            x += widths[c];
        }
    }
    width
}

/// Esquina de las tablas: a la derecha de la última escalera, a la altura de la más alta.
fn origin(scan: &Scan) -> [f64; 2] {
    let x = scan.ladders.iter().map(|l| l.origin[0] + l.width()).fold(f64::NAN, f64::max);
    let y = scan.ladders.iter().map(|l| l.top_y()).fold(f64::NAN, f64::max);
    if x.is_nan() { [0.0, 0.0] } else { [x + 40.0, y] }
}

fn write_csv(host: &dyn HostApi, tables: &[Table]) -> Result<Option<std::path::PathBuf>, String> {
    let Some(path) = host.document_path(host.tab_id()) else { return Ok(None) };
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "dibujo".into());
    let dir = path.with_file_name(format!("{stem}_reportes"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for t in tables {
        let f = dir.join(format!("{}.csv", t.file));
        std::fs::write(&f, format!("\u{feff}{}", t.to_csv())).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(Some(dir))
}

pub fn update(host: &mut dyn HostApi, scan: Scan) {
    let (items, wires) = items(&scan);
    let tables = report::all(&items, &wires, scan.panel.as_ref());

    let mut ents = Vec::new();
    let mut at = origin(&scan);
    for t in &tables {
        at[0] += draw_table(t, at, &mut ents) + GAP;
    }
    host.begin_undo_group("Reportes eléctricos");
    if !scan.report_ents.is_empty() {
        host.remove_entities(scan.report_ents.clone());
    }
    host.add_entities(ents);
    host.end_undo_group();

    let count = |file: &str| tables.iter().find(|t| t.file == file).map_or(0, |t| t.rows.len());
    let check = tables.last().expect("verificación");
    let issues = if check.rows[0][0] == "OK" { 0 } else { check.rows.len() };
    let mut msg = format!(
        "Reportes: {} renglones de materiales, {} cables, {} bornes, {} E/S, {} observaciones",
        count("materiales"),
        count("cables"),
        count("bornes"),
        count("es_plc"),
        issues
    );
    match write_csv(host, &tables) {
        Ok(Some(dir)) => msg += &format!(". CSV en {}", dir.display()),
        Ok(None) => msg += ". Guarda el dibujo para exportar también los CSV",
        Err(e) => host.push_error(&format!("No se pudieron escribir los CSV: {e}")),
    }
    host.push_info(&msg);
    if issues > 0 {
        for r in &check.rows {
            host.push_output(&format!("  {}: {} {}", r[0], r[1], r[2]));
        }
    }
}
