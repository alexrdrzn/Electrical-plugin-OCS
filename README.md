# Electrical-plugin-OCS

Plugin de [Open CAD Studio](https://github.com/HakanSeven12/OpenCADStudio) para planos eléctricos
profesionales: control, fuerza, PLC y tableros. Licencia GPL-3.0-or-later.

- `crates/elec_engine` — motor eléctrico independiente del CAD (std + serde).
- `plugin` — cdylib que se carga en OCS (API 66, host `v2026.51`).
- `docs/MVP.md` — alcance e hitos.

## Comandos

| Comando | Qué hace |
|---|---|
| `EL_ABOUT` | Verifica la carga del plugin |
| `EL_LADDER` | Escalera IEC: pide hoja, columnas y esquina; dibuja rieles `L+`/`M` y la banda de columnas |
| `EL_WIRE` | Cable ortogonal: se engancha a bornes y rieles, se cierra solo al llegar a uno y se numera por potencial: los cables a un riel llevan su nombre (`L+`, `M`); el resto `hoja`+`columna` (`101`, `101A`…); fuera de una escalera, `W1`, `W2`… |
| `EL_XREF` | Regenera las referencias cruzadas: tabla de contactos bajo cada bobina (`13-14 /1.2`, polos de potencia, NA, NC) y posición de la bobina bajo cada contacto (`/1.1`); avisa de contactos sin bobina y bobinas duplicadas. Repetible: borra y recrea sus textos (capa `EL_REFERENCIAS`) en un solo deshacer |
| `EL_INS_BOBINA` | Bobina de contactor/relé (`-K`) |
| `EL_INS_CONTACTO_NA` / `EL_INS_CONTACTO_NC` | Contacto auxiliar; hereda la designación de la última bobina y toma el siguiente número de orden (13-14, 23-24…; NC 11-12, 21-22…) |
| `EL_INS_CONTACTOS_POTENCIA` | Contactos principales 3 polos; hereda la designación de la bobina |
| `EL_INS_PULSADOR_NA` / `EL_INS_PULSADOR_NC` | Pulsador (`-S`) |
| `EL_INS_LAMPARA` | Lámpara de señalización (`-H`) |
| `EL_INS_MOTOR_3F` | Motor trifásico (`-M`) |

Cada inserción pide la designación (Enter acepta la sugerida, p. ej. `-K3`; se puede teclear
`K5` o `+TC1-K5`) y luego el punto. El símbolo se inserta como bloque DWG `OCS_IEC_*` con
atributo `TAG` y XDATA `OCS_ELEC` (`V=1`, `SYM=…`, `TAG=…`), que sobrevive al guardar y reabrir.

![Símbolos IEC](docs/img/simbolos-iec.png)

Ejemplo (arranque/paro con autorretención y lámpara en la hoja 1; fuerza del motor en la hoja 2, con referencias cruzadas), hecho solo con los comandos del plugin:

![Escalera](docs/img/escalera-arranque-paro.png)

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

Ojo: `--mcp --headless` deja viva una sesión `OpenCADStudio --headless-session` y las siguientes
ejecuciones se reconectan a ella **con el plugin anterior cargado**. Ciérrala tras cada prueba:
`pkill -f -- --headless-session`.
