//! Formato de los datos eléctricos guardados en el DWG (XDATA, app `OCS_ELEC`).
//!
//! Registro v1: pares `clave=valor` como cadenas, legibles con cualquier
//! herramienta DXF:
//!   - dispositivo (Insert):  `SYM=<id>`, `TAG=<designación>`, `POS=<orden>` (contactos),
//!                            `TERMS=<b1,b2…>` (bornes con nombre propio: módulos PLC),
//!                            `IO=<dirección|descripción|dispositivo>` (uno por canal usado)
//!   - escalera (riel sup.):  `LADDER=1`, `SHEET`, `X0`, `Y0`, `N`, `DX`, `H`, `RAILS`
//!   - cable (LwPolyline):    `WIRE=<número>`, `A=<extremo>`, `B=<extremo>`
//!   - número de cable (Text): `WIRENUM=<número>`
//!   - referencia cruzada (Text): `XREF=<designación>` (generado, se regenera)
//!   - texto de E/S PLC (Text): `PLCTXT=<módulo>` (descripción de canal, título)
//!   - tabla de reporte (Text/Line): `REPORT=<archivo>` (generado, se regenera)
//!   - layout de tablero: `PANEL=0`; el marco del gabinete `PANEL=1`, `W`, `H`, `RAIL`, `DUCT` (mm)
//!
//!   Todos empiezan con `V=1`.

use ocs_plugin_api::host::{ExtendedDataRecord, XDataValue};

pub const APP: &str = "OCS_ELEC";

pub fn device_record(symbol_id: &str, tag: &str, ordinal: u32) -> ExtendedDataRecord {
    let mut pairs = vec![format!("SYM={symbol_id}"), format!("TAG={tag}")];
    if ordinal > 0 {
        pairs.push(format!("POS={ordinal}"));
    }
    record(pairs)
}

/// Registro a partir de pares `clave=valor` (se antepone `V=1`).
pub fn record(pairs: impl IntoIterator<Item = String>) -> ExtendedDataRecord {
    let mut r = ExtendedDataRecord::new(APP);
    r.values = std::iter::once("V=1".to_string()).chain(pairs).map(XDataValue::String).collect();
    r
}

/// Todas las cadenas del registro.
pub fn pairs(rec: &ExtendedDataRecord) -> Vec<&str> {
    rec.values
        .iter()
        .filter_map(|v| match v {
            XDataValue::String(s) => Some(s.as_str()),
            _ => None,
        })
        .collect()
}

/// Valor de una clave del registro, si existe.
pub fn get<'a>(rec: &'a ExtendedDataRecord, key: &str) -> Option<&'a str> {
    rec.values.iter().find_map(|v| match v {
        XDataValue::String(s) => s.strip_prefix(key)?.strip_prefix('='),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_roundtrip() {
        let r = device_record("IEC_BOBINA", "+TC1-K1", 0);
        assert_eq!(get(&device_record("IEC_CONTACTO_NA", "-K1", 2), "POS"), Some("2"));
        assert_eq!(r.application_name, APP);
        assert_eq!(get(&r, "SYM"), Some("IEC_BOBINA"));
        assert_eq!(get(&r, "TAG"), Some("+TC1-K1"));
        assert_eq!(get(&r, "X"), None);
    }
}
