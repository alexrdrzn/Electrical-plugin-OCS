# Electrical-plugin-OCS

Plugin de [Open CAD Studio](https://github.com/HakanSeven12/OpenCADStudio) para planos eléctricos
profesionales: control, fuerza, PLC y tableros. Licencia GPL-3.0-or-later.

- `crates/elec_engine` — motor eléctrico independiente del CAD (std + serde).
- `plugin` — cdylib que se carga en OCS (API 66, host `v2026.51`).
- `docs/MVP.md` — alcance e hitos.

## Compilar

```bash
cargo test -p elec_engine
cargo build --release -p ocs_electrical_plugin
```

## Instalar (Linux)

```bash
P=~/.config/OpenCADStudio/plugins/ocs.electrical
mkdir -p $P && cp target/release/libocs_electrical_plugin.so plugin/plugin.toml $P/
```

En Windows la carpeta es `%APPDATA%\OpenCADStudio\plugins\ocs.electrical\` (archivo `.dll`).
Al iniciar OCS aparece la pestaña **Eléctrico**; el comando `EL_ABOUT` verifica la carga.

La primera vez que OCS encuentra el plugin (y cada vez que cambia el binario) pide consentimiento en un diálogo.

## Probar sin interfaz (desarrollo)

`--serve` no carga plugins; usar `--mcp --headless`. `OCS_BUNDLED_PLUGINS_DIR` trata el plugin como
incluido (sin diálogo de consentimiento) y un `XDG_CONFIG_HOME` vacío evita la copia instalada:

```bash
mkdir -p /tmp/ocs-dev/plugins/ocs.electrical /tmp/ocs-dev/xdg
cp target/release/libocs_electrical_plugin.so plugin/plugin.toml /tmp/ocs-dev/plugins/ocs.electrical/
XDG_CONFIG_HOME=/tmp/ocs-dev/xdg OCS_BUNDLED_PLUGINS_DIR=/tmp/ocs-dev/plugins OpenCADStudio --mcp --headless
# JSON-RPC: initialize → tools/call ocs_new → (esperar la carga) → tools/call ocs_run {"command":"EL_ABOUT"}
```
