# OCS Electrical — Definición del MVP

Plugin de Open CAD Studio para planos eléctricos profesionales.
**Host fijado:** Open CAD Studio `v2026.51` (API de plugins 66).

## Alcance general

| Área | Qué cubre el MVP | Fuera del MVP (después) |
|---|---|---|
| **Proyecto** | Proyecto de varias hojas (1 DWG por hoja), archivo `.elecproj` (JSON), carátula, índice de hojas | Revisiones/control de cambios, plantillas corporativas |
| **Designaciones** | IEC 81346 `=FUNCIÓN+UBICACIÓN-PRODUCTO`; modo simple estilo NFPA (`CR1`, `M1`) | Validación completa de clases IEC 81346‑2 |
| **Control** | Escalera (ladder) con rieles y líneas numeradas, bobinas, contactos NA/NC, botones, selectores, lámparas, temporizadores | Diagramas de bloques, lógica en rejilla libre |
| **Fuerza** | Unifilar y trifilar: interruptores, guardamotores, contactores, relés térmicos, variadores, motores, transformadores, fuentes | Cálculo de calibres y caída de tensión |
| **PLC** | Módulos de E/S generados desde una tabla (CSV/Excel): dirección, descripción, dispositivo de campo | Importar/exportar a TIA Portal / Studio 5000 |
| **Tableros** | Layout 2D del gabinete: footprints de equipos, riel DIN, canaleta, lista de bornes por regleta | 3D del gabinete, ruteo de cables |
| **Cables** | Dibujo de cables con conexión a terminales del símbolo, numeración automática (secuencial o por línea `312`, `312A`) | Cables multiconductor con colores/calibres |
| **Referencias cruzadas** | Bobina ↔ contactos (hoja.línea) con tabla de contactos bajo la bobina; flechas de continuación entre hojas | Referencias gráficas tipo "espejo" de EPLAN |
| **Reportes** | BOM, lista de cables, plano de bornes, lista de E/S, verificación (contactos huérfanos, números duplicados); salida CSV + tabla en DWG | Reportes en PDF con plantilla, ERP |
| **Catálogo** | Catálogo local de partes (fabricante, número de parte, descripción) asignable a dispositivos | Descarga de datos de fabricantes |
| **Símbolos** | Librería base IEC 60617 (bloques DWG con atributos y puntos de conexión) | Librería NFPA/JIC, editor de símbolos con asistente |

## Arquitectura

```
ocs-electrical/
├── crates/elec_engine/   Motor: solo std + serde. Proyecto, designaciones,
│                         cables, referencias cruzadas, reportes. Testeable sin CAD.
└── plugin/               cdylib para OCS: ribbon, comandos, interacción,
                          sincroniza motor ↔ entidades DWG vía XDATA "OCS_ELEC".
```

- **Fuente de verdad:** el archivo de proyecto + XDATA en cada DWG (redundante a propósito: el DWG sigue siendo legible sin el plugin).
- **Formato abierto:** JSON para el proyecto; DWG estándar para las hojas.

## Hitos

| # | Hito | Entregable verificable |
|---|---|---|
| M0 ✅ | Infraestructura | Plugin compila contra v2026.51, el host lo carga y responde `EL_ABOUT` |
| M1 ✅ | Núcleo del motor | Designaciones, proyecto, numeración, referencias cruzadas (con tests) |
| M2 ✅ | Símbolos + inserción | Comandos `EL_INS_*`: insertan símbolo, piden designación, guardan XDATA |
| M3 ✅ | Escalera + cables | `EL_LADDER` (rieles y columnas numeradas), `EL_WIRE` con enganche a bornes/rieles y numeración por potencial |
| M4 ✅ | Referencias cruzadas | `EL_XREF`: tablas bajo bobinas y referencia en contactos, avisos de huérfanos/duplicados |
| M5 ✅ | Fuerza | `EL_LADDER3F` (L1/L2/L3/PE), interruptor, guardamotor y relé térmico trifilares, numeración por fase (`201L1`) a través de los polos, contacto 95-96 referenciado. Unifilar pendiente |
| M6 ✅ | PLC | `EL_PLCIO`: hojas de E/S desde CSV (DI/DO/AI/AO), dispositivos de campo y cables generados. Excel y lazos analógicos de 2 hilos pendientes |
| M7 ✅ | Reportes | `EL_REPORT`: materiales, cables, E/S y verificación, en tablas DWG y CSV. Plano de bornes pasa a M8 (requiere regletas); fabricante/referencia quedan vacíos hasta el catálogo |
| M8 ✅ | Tableros | Bornes y regletas (`EL_INS_BORNE`), plano de bornes, `EL_PANEL`: gabinete estándar, riel DIN, canaletas, huellas y puerta |

**V1 completa (M0–M8).**

## Decisiones tomadas

- **Norma inicial: IEC** (símbolos IEC 60617, designaciones IEC 81346). El motor no impide agregar NFPA/JIC después.

- **Cables a rieles: llevan el nombre del riel** (`L+`, `M`, `L1`…), no un número.
- **Fuerza: número de cable = base + fase** (`201L1`); los tres polos de un aparato comparten la base.

## Después de la V1 (retoques acordados)

- Módulos PLC y hojas de E/S: diseño de los módulos y de la distribución de entradas/salidas.
- `EL_PLCIO`: no duplicar un aparato que ya existe en el esquema (hoy la verificación lo marca como designación repetida).
- `EL_WIRE`: renumerar el potencial cuando un cable posterior lo une a un riel (hoy la verificación avisa «potencial con varios números»).
- Tablero: medidas de huella desde el catálogo (hoy son genéricas por tipo de símbolo).
- Unifilar de fuerza; Excel directo en `EL_PLCIO`; número de cable sin encimarse con los bornes en tramos cortos.

## Decisiones abiertas

- Tamaño de hoja y cuadro de referencia (columnas/filas) por defecto.
