//! Plugin de Open CAD Studio: capa delgada sobre `elec_engine`.
//!
//! Solo traduce comandos/ribbon del host al motor. Toda la lógica
//! eléctrica vive en `elec_engine` (independiente del CAD).

mod blocks;
mod insert;
mod xdata;

use elec_engine::symbols::{self, Symbol};
use elec_engine::{next_free, Designation, DeviceKind};
use ocs_plugin_api::host::{BuiltinPlugin, EntityType, HostApi};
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
                RibbonGroup { title: "Símbolos IEC", tools: symbols },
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

/// Designaciones de todos los dispositivos eléctricos del dibujo, con su símbolo.
fn existing_devices(host: &mut dyn HostApi) -> Vec<(String, Designation)> {
    let mut out = Vec::new();
    let mut offset = 0u64;
    loop {
        let q = format!(
            r#"{{"type":"INSERT","xdata_app":"{}","offset":{offset},"limit":2000}}"#,
            xdata::APP
        );
        let Ok(page) = host.query_entities(&q) else { break };
        for e in &page.entities {
            let EntityType::Insert(ins) = e else { continue };
            let Some(rec) = ins.common.extended_data.get_record(xdata::APP) else { continue };
            if let (Some(sym), Some(tag)) = (xdata::get(rec, "SYM"), xdata::get(rec, "TAG")) {
                if let Ok(d) = Designation::parse(tag) {
                    out.push((sym.to_string(), d));
                }
            }
        }
        match page.next_offset {
            Some(n) => offset = n,
            None => break,
        }
    }
    out
}

/// Designación sugerida: los contactos heredan la última bobina; el resto, el siguiente número libre.
fn suggest(sym: &Symbol, devices: &[(String, Designation)]) -> Designation {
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
        let devices = existing_devices(host);
        let tag = suggest(&sym, &devices).to_string();
        host.start_interactive(Box::new(insert::InsertSymbol::new(sym, tag)));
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
