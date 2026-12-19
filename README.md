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
| `EL_LADDER` | Escalera de control IEC: pide hoja, rieles, columnas y esquina; rieles `L+`/`M` por defecto (un número en la pregunta de rieles se toma como columnas) |
| `EL_LADDER3F` | Escalera de fuerza: rieles `L1`,`L2`,`L3` arriba y `PE` abajo (editables, p. ej. `L1,L2,L3,N,PE`) |
| `EL_WIRE` | Cable ortogonal: se engancha a bornes y rieles, se cierra solo al llegar a uno y se numera por potencial: los cables a un riel llevan su nombre (`L+`, `M`); el resto `hoja`+`columna` (`101`, `101A`…); fuera de una escalera, `W1`, `W2`…. En fuerza, el cable que sale de un polo toma la fase de su entrada: `201L1`, `201L2`, `201L3`, con la misma base para los tres polos. Punto de unión al tocar un riel |
| `EL_RENUM` | Un solo número por potencial: si un cable une un potencial ya numerado con un riel (o dos potenciales numerados), renumera los cables y sus etiquetas al nombre del riel o al número más usado, en un solo deshacer. `EL_WIRE` lo lanza solo al terminar y al empezar |
| `EL_XREF` | Regenera las referencias cruzadas: tabla de contactos bajo cada bobina (`13-14 /1.2`, polos de potencia, NA, NC) y posición de la bobina bajo cada contacto (`/1.1`); avisa de contactos sin bobina y bobinas duplicadas. Repetible: borra y recrea sus textos (capa `EL_REFERENCIAS`) en un solo deshacer |
| `EL_REPORT` | Reportes: lista de materiales (por designación), lista de cables (desde/hasta), plano de bornes, lista de E/S de PLC y verificación (designaciones o bornes repetidos, contactos sin bobina, cables con extremo libre, bornes sin conectar, potencial con varios números, cortocircuito entre rieles). Si hay layout de tablero, agrega gabinete, riel DIN y canaleta a los materiales. Dibuja las tablas a la derecha de la última hoja (capa `EL_REPORTES`, se regeneran en un solo deshacer) y, si el dibujo está guardado, escribe los CSV (`;`, UTF-8 para Excel) en `<dibujo>_reportes/` |
| `EL_PANEL` | Layout de tablero 1:1 en mm, debajo de las hojas: elige el gabinete estándar más chico donde cabe todo, acomoda los equipos en riel DIN por grupos (protección, maniobra, PLC, bornes) con canaletas 40×60, y pone mando y señalización en la puerta. Se regenera (capa `EL_TABLERO`) |
| `EL_PLCIO` | Genera las hojas de E/S de PLC desde un CSV (`dirección;descripción;dispositivo`, ver `examples/es-plc.csv`): un módulo por hoja (DI/DO de 8 canales por byte, AI/AO de 4), bornes con su dirección (`-A1:I0.3`), dispositivo de campo según su clase (S → pulsador, K → contacto o bobina, H → lámpara; otros, solo su designación) y cables numerados. Direcciones `%I0.0`, `I0.0`, `%IX0.0`, `%Q…`, `%IW64`, `PIW64`, `%QW…` |
| `EL_INS_PLC_DI8` / `_DO8` / `_AI4` / `_AO4` | Módulo de E/S suelto (`-A`), bornes 0…n |
| `EL_INS_BORNE` | Borne de regleta (`-X`): propone la última regleta y el siguiente número libre; `X1:5` fija el número. Los dos lados son `-X1:5`, así los cables a cada lado comparten potencial |
| `EL_INS_BOBINA` | Bobina de contactor/relé (`-K`) |
| `EL_INS_CONTACTO_NA` / `EL_INS_CONTACTO_NC` | Contacto auxiliar; hereda la designación de la última bobina y toma el siguiente número de orden (13-14, 23-24…; NC 11-12, 21-22…) |
| `EL_INS_CONTACTOS_POTENCIA` | Contactos principales 3 polos; hereda la designación de la bobina |
| `EL_INS_PULSADOR_NA` / `EL_INS_PULSADOR_NC` | Pulsador (`-S`) |
| `EL_INS_LAMPARA` | Lámpara de señalización (`-H`) |
| `EL_INS_MOTOR_3F` | Motor trifásico (`-M`) |
| `EL_INS_INTERRUPTOR_3P` | Interruptor tripolar (`-Q`) |
| `EL_INS_GUARDAMOTOR` | Guardamotor con disparo térmico y magnético (`-Q`) |
| `EL_INS_RELE_TERMICO` | Relé térmico de 3 polos (`-F`) |
| `EL_INS_TERMICO_NC` | Contacto 95-96 del relé térmico; hereda su designación y aparece en su tabla de referencias |

Cada inserción pide la designación (Enter acepta la sugerida, p. ej. `-K3`; se puede teclear
`K5` o `+TC1-K5`) y luego el punto. El símbolo se inserta como bloque DWG `OCS_IEC_*` con
atributo `TAG` y XDATA `OCS_ELEC` (`V=1`, `SYM=…`, `TAG=…`), que sobrevive al guardar y reabrir.

![Símbolos IEC](docs/img/simbolos-iec.png)

Ejemplo (arranque/paro con autorretención y lámpara en la hoja 1; fuerza del motor en la hoja 2, con referencias cruzadas), hecho solo con los comandos del plugin:

![Escalera](docs/img/escalera-arranque-paro.png)

Arranque directo (M5): circuito de fuerza con fases numeradas y control con el contacto 95-96 del térmico.

![Arranque directo](docs/img/arranque-directo.png)

E/S de PLC (M6) generadas con `EL_PLCIO examples/es-plc.csv`: el contacto `-K1` de la entrada I0.2 queda referenciado a la bobina que maneja la salida Q0.0.

![E/S de PLC](docs/img/plc-es.png)

Reportes (M7) generados con `EL_REPORT` sobre el arranque directo y las E/S anteriores:

![Reportes](docs/img/reportes.png)

Tablero (M8) generado con `EL_PANEL` para el mismo proyecto:

![Tablero](docs/img/tablero.png)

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
