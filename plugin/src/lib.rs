//! Plugin de Open CAD Studio: capa delgada sobre `elec_engine`.
//!
//! Solo traduce comandos/ribbon del host al motor. Toda la lógica
//! eléctrica vive en `elec_engine` (independiente del CAD).

use elec_engine::Designation;
use ocs_plugin_api::host::{BuiltinPlugin, HostApi};
use ocs_plugin_api::manifest::{ApiVersion, PluginManifest};
use ocs_plugin_api::ribbon::{CadModule, IconKind, ModuleEvent, RibbonGroup, RibbonItem, ToolDef};

/// Nombre de aplicación XDATA con el que se guardan los datos eléctricos en el DWG.
pub const XDATA_APP: &str = "OCS_ELEC";

static MANIFEST: PluginManifest = PluginManifest {
    id: "ocs.electrical",
    name: "Eléctrico",
    version: env!("CARGO_PKG_VERSION"),
    description: "Planos eléctricos: control, fuerza, PLC y tableros",
    api_version: ApiVersion::CURRENT,
    ribbon_order: 60,
    xdata_apps: &[XDATA_APP],
    command_prefixes: &["EL_"],
};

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
            vec![RibbonGroup {
                title: "Proyecto",
                tools: vec![RibbonItem::LargeTool(ToolDef {
                    id: "EL_ABOUT",
                    label: "Acerca de",
                    icon: IconKind::Svg(include_bytes!("../assets/elec.svg")),
                    event: ModuleEvent::Command("EL_ABOUT".to_string()),
                })],
            }]
        })
    }
}

struct ElecPlugin;

impl BuiltinPlugin for ElecPlugin {
    fn manifest(&self) -> &'static PluginManifest {
        &MANIFEST
    }
    fn ribbon(&self) -> Box<dyn CadModule> {
        Box::new(ElecModule)
    }
    fn dispatch(&self, host: &mut dyn HostApi, cmd: &str) -> bool {
        match cmd {
            "EL_ABOUT" => {
                // Prueba de humo: el motor responde desde el proceso del plugin.
                let d = Designation::parse("=M01+TC1-K3").expect("designación válida");
                host.push_info(&format!(
                    "Eléctrico v{} cargado. Motor OK: {d} (clase {}).",
                    MANIFEST.version,
                    d.class_letters()
                ));
                true
            }
            _ => false,
        }
    }
}

ocs_plugin_api::export_plugin!(ElecPlugin);
