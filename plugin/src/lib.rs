//! Plugin de Open CAD Studio: capa delgada sobre `elec_engine`.
//!
//! Solo traduce comandos/ribbon del host al motor. Toda la lógica
//! eléctrica vive en `elec_engine` (independiente del CAD).

mod blocks;
mod insert;
mod ladder_cmd;
mod panel_cmd;
mod plc_cmd;
mod renum;
mod report;
mod scan;
mod wire_cmd;
mod xdata;
mod xref;

use elec_engine::symbols::{self, Symbol};
use elec_engine::{next_free, Designation, DeviceKind};
use elec_engine::wiring::SnapSet;
use ocs_plugin_api::host::{BuiltinPlugin, HostApi};
use ocs_plugin_api::manifest::{ApiVersion, PluginManifest};
use ocs_plugin_api::ribbon::{CadModule, IconKind, ModuleEvent, RibbonGroup, RibbonItem, ToolDef};

static MANIFEST: PluginManifest = PluginManifest {
    id: "ocs.electrical",
    name: "Eléctrico",
    version: env!("CARGO_PKG_VERSION"),
    description: "Planos eléctricos: control, fuerza, PLC y tableros",
    api_version: ApiVersion::CURRENT,
    ribbon_order: 60,
    xdata_apps: &[xdata::APP],
    command_prefixes: &["EL_"],
};

/// Prefijo de los comandos de inserción: `EL_INS_` + id sin `IEC_`.
const INS_PREFIX: &str = "EL_INS_";

fn insert_command(sym: &Symbol) -> String {
    format!("{INS_PREFIX}{}", sym.id.trim_start_matches("IEC_"))
}

fn glyph(sym: &Symbol) -> &'static str {
    match sym.class {
        "K" if sym.kind == DeviceKind::Coil => "▭",
        "K" => "⊣",
        "S" => "⏻",
        "H" => "⊗",
        "M" => "Ⓜ",
        "Q" => "⊠",
        "F" => "⌇",
        "A" => "▤",
        "X" => "⦶",
        _ => "◆",
    }
}

struct ElecModule;

impl CadModule for ElecModule {
    fn id(&self) -> &'static str {
        "electrical"
    }
    fn title(&self) -> &'static str {
        "Eléctrico"
    }
    fn ribbon_groups(&self) -> &[RibbonGroup] {
        static GROUPS: std::sync::OnceLock<Vec<RibbonGroup>> = std::sync::OnceLock::new();
        GROUPS.get_or_init(|| {
            let tool = |id: &'static str, label: &'static str, icon| ToolDef {
                id,
                label,
                icon,
                event: ModuleEvent::Command(id.to_string()),
            };
            let symbols = symbols::iec_library()
                .into_iter()
                .map(|s| {
                    let cmd: &'static str = Box::leak(insert_command(&s).into_boxed_str());
                    RibbonItem::LabeledTool(tool(cmd, s.name, IconKind::Glyph(glyph(&s))))
                })
                .collect();
            vec![
                RibbonGroup {
                    title: "Esquema",
                    tools: vec![
                        RibbonItem::LargeTool(tool("EL_LADDER", "Escalera control", IconKind::Glyph("☰"))),
                        RibbonItem::LargeTool(tool("EL_LADDER3F", "Escalera fuerza", IconKind::Glyph("≡"))),
                        RibbonItem::LargeTool(tool("EL_WIRE", "Cable", IconKind::Glyph("⌐"))),
                        RibbonItem::LargeTool(tool("EL_RENUM", "Renumerar", IconKind::Glyph("#"))),
                        RibbonItem::LargeTool(tool("EL_XREF", "Referencias", IconKind::Glyph("⇄"))),
                        RibbonItem::LargeTool(tool("EL_REPORT", "Reportes", IconKind::Glyph("▦"))),
                    ],
                },
                RibbonGroup { title: "Símbolos IEC", tools: symbols },
                RibbonGroup {
                    title: "Tablero",
                    tools: vec![RibbonItem::LargeTool(tool("EL_PANEL", "Layout de tablero", IconKind::Glyph("▥")))],
                },
                RibbonGroup {
                    title: "PLC",
                    tools: vec![RibbonItem::LargeTool(tool("EL_PLCIO", "E/S desde CSV", IconKind::Glyph("▤")))],
                },
                RibbonGroup {
                    title: "Proyecto",
                    tools: vec![RibbonItem::LargeTool(tool(
                        "EL_ABOUT",
                        "Acerca de",
                        IconKind::Svg(include_bytes!("../assets/elec.svg")),
                    ))],
                },
            ]
        })
    }
}

/// Designación sugerida: los contactos heredan la última bobina; el resto, el siguiente número libre.
fn suggest(sym: &Symbol, devices: &[(String, Designation)]) -> Designation {
    // Bornes: la última regleta usada (o -X1).
    if sym.is_terminal_block() {
        let last = devices.iter().rev().find(|(_, d)| d.class_letters() == sym.class);
        return last.map_or_else(|| next_free(sym.class, None, None, []), |(_, d)| d.clone());
    }
    if sym.inherits_tag {
        let last_coil = devices.iter().rev().find(|(s, d)| {
            symbols::find(s).is_some_and(|x| x.kind == DeviceKind::Coil) && d.class_letters() == sym.class
        });
        if let Some((_, d)) = last_coil {
            return d.clone();
        }
    }
    next_free(sym.class, None, None, devices.iter().map(|(_, d)| d))
}

struct ElecPlugin;

impl ElecPlugin {
    fn start_insert(&self, host: &mut dyn HostApi, sym: Symbol) {
        if let Err(e) = blocks::ensure_block(host, &sym) {
            host.push_error(&format!("No se pudo crear el bloque {}: {e}", sym.block));
            return;
        }
        let scanned = scan::scan(host);
        let devices: Vec<_> = scanned.devices.iter().map(|d| (d.symbol.clone(), d.tag.clone())).collect();
        let tag = suggest(&sym, &devices).to_string();
        // El orden se resuelve con la designación final (el usuario puede cambiarla).
        let terminal_block = sym.is_terminal_block();
        let ordinal = Box::new(move |tag: &str| {
            Designation::parse(tag).map_or(1, |d| {
                let used = scanned.ordinals_of(&d);
                if terminal_block { symbols::next_number(used) } else { symbols::next_ordinal(used) }
            })
        });
        host.start_interactive(Box::new(insert::InsertSymbol::new(sym, tag, ordinal)));
    }

    fn start_ladder(&self, host: &mut dyn HostApi, rails: &[&str]) {
        blocks::ensure_layer(host, ladder_cmd::LAYER, 8);
        let next = scan::scan(host).next_sheet();
        host.start_interactive(Box::new(ladder_cmd::LadderCmd::new(next, rails)));
    }

    fn start_wire(&self, host: &mut dyn HostApi) {
        blocks::ensure_layer(host, wire_cmd::LAYER, 1);
        blocks::ensure_layer(host, wire_cmd::LABEL_LAYER, 7);
        // Antes de dibujar, un solo número por potencial.
        let mut s = scan::scan(host);
        let changes = renum::run(host, &s);
        if !changes.is_empty() {
            host.push_info(&renum::summary(&changes));
            s = scan::scan(host);
        }
        let snaps = SnapSet::new(s.terminals(), s.ladders.clone());
        let (poles, bases) = (s.poles(), s.group_bases());
        let cmd = wire_cmd::WireCmd::new(snaps, &s.wire_numbers, s.potentials).with_power(poles, bases);
        host.start_interactive(Box::new(cmd));
    }
}

impl ElecPlugin {
    fn start_plcio(&self, host: &mut dyn HostApi) {
        for (layer, color) in [
            (ladder_cmd::LAYER, 8),
            (wire_cmd::LAYER, 1),
            (wire_cmd::LABEL_LAYER, 7),
            (plc_cmd::LAYER, 5),
        ] {
            blocks::ensure_layer(host, layer, color);
        }
        for id in plc_cmd::SYMBOLS {
            let sym = symbols::find(id).expect("símbolo de la librería");
            if let Err(e) = blocks::ensure_block(host, &sym) {
                host.push_error(&format!("No se pudo crear el bloque {}: {e}", sym.block));
                return;
            }
        }
        let s = scan::scan(host);
        host.start_interactive(Box::new(plc_cmd::PlcIoCmd::new(s)));
    }
}

impl BuiltinPlugin for ElecPlugin {
    fn manifest(&self) -> &'static PluginManifest {
        &MANIFEST
    }
    fn ribbon(&self) -> Box<dyn CadModule> {
        Box::new(ElecModule)
    }
    fn dispatch(&self, host: &mut dyn HostApi, cmd: &str) -> bool {
        let cmd = cmd.trim().to_ascii_uppercase();
        if cmd == "EL_ABOUT" {
            host.push_info(&format!(
                "Eléctrico v{} — {} símbolos IEC disponibles.",
                MANIFEST.version,
                symbols::iec_library().len()
            ));
            return true;
        }
        match cmd.as_str() {
            "EL_LADDER" => {
                self.start_ladder(host, elec_engine::ladder::CONTROL_RAILS);
                return true;
            }
            "EL_LADDER3F" => {
                self.start_ladder(host, elec_engine::ladder::POWER_RAILS);
                return true;
            }
            "EL_WIRE" => {
                self.start_wire(host);
                return true;
            }
            renum::COMMAND => {
                let s = scan::scan(host);
                let changes = renum::run(host, &s);
                host.push_info(&if changes.is_empty() {
                    "Numeración de cables correcta: un número por potencial".to_string()
                } else {
                    renum::summary(&changes)
                });
                return true;
            }
            "EL_REPORT" => {
                blocks::ensure_layer(host, report::LAYER, 3);
                let s = scan::scan(host);
                report::update(host, s);
                return true;
            }
            "EL_PANEL" => {
                blocks::ensure_layer(host, panel_cmd::LAYER, 30);
                let s = scan::scan(host);
                panel_cmd::update(host, s);
                return true;
            }
            "EL_PLCIO" => {
                self.start_plcio(host);
                return true;
            }
            "EL_XREF" => {
                blocks::ensure_layer(host, xref::LAYER, 4);
                let s = scan::scan(host);
                xref::update(host, s);
                return true;
            }
            _ => {}
        }
        if let Some(rest) = cmd.strip_prefix(INS_PREFIX) {
            return match symbols::find(&format!("IEC_{rest}")) {
                Some(sym) => {
                    self.start_insert(host, sym);
                    true
                }
                None => false,
            };
        }
        false
    }
}

ocs_plugin_api::export_plugin!(ElecPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(sym: &str, tag: &str) -> (String, Designation) {
        (sym.into(), Designation::parse(tag).unwrap())
    }

    #[test]
    fn suggestions() {
        let devs = vec![dev("IEC_BOBINA", "-K1"), dev("IEC_BOBINA", "-K2"), dev("IEC_LAMPARA", "-H1")];
        let s = |id| suggest(&symbols::find(id).unwrap(), &devs).to_string();
        assert_eq!(s("IEC_BOBINA"), "-K3");
        assert_eq!(s("IEC_CONTACTO_NA"), "-K2");
        assert_eq!(s("IEC_LAMPARA"), "-H2");
        assert_eq!(s("IEC_MOTOR_3F"), "-M1");
        assert_eq!(suggest(&symbols::find("IEC_CONTACTO_NC").unwrap(), &[]).to_string(), "-K1");
    }

    #[test]
    fn every_symbol_has_a_command() {
        for s in symbols::iec_library() {
            let c = insert_command(&s);
            assert!(c.starts_with("EL_INS_"));
            assert_eq!(symbols::find(&format!("IEC_{}", &c[INS_PREFIX.len()..])).unwrap().id, s.id);
        }
    }
}
