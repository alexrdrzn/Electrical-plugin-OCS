//! Formato de los datos eléctricos guardados en el DWG (XDATA, app `OCS_ELEC`).
//!
//! Registro v1: pares `clave=valor` como cadenas, legibles con cualquier
//! herramienta DXF:
//!   `V=1`, `SYM=<id de símbolo>`, `TAG=<designación>`

use ocs_plugin_api::host::{ExtendedDataRecord, XDataValue};

pub const APP: &str = "OCS_ELEC";

pub fn device_record(symbol_id: &str, tag: &str) -> ExtendedDataRecord {
    let mut r = ExtendedDataRecord::new(APP);
    r.values = vec![
        XDataValue::String("V=1".into()),
        XDataValue::String(format!("SYM={symbol_id}")),
        XDataValue::String(format!("TAG={tag}")),
    ];
    r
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
        let r = device_record("IEC_BOBINA", "+TC1-K1");
        assert_eq!(r.application_name, APP);
        assert_eq!(get(&r, "SYM"), Some("IEC_BOBINA"));
        assert_eq!(get(&r, "TAG"), Some("+TC1-K1"));
        assert_eq!(get(&r, "X"), None);
    }
}
