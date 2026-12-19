//! Modelo de proyecto: hojas, dispositivos y referencias cruzadas.
//!
//! El proyecto es la fuente de verdad; cada hoja es un DWG.

use crate::Designation;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub sheets: Vec<Sheet>,
    pub devices: Vec<Device>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sheet {
    /// Número de hoja, p. ej. 1, 2, 3…
    pub number: u32,
    pub title: String,
    /// Archivo DWG relativo a la carpeta del proyecto.
    pub file: String,
}

/// Posición de un símbolo: hoja + línea (escalera) o columna (rejilla).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SheetRef {
    pub sheet: u32,
    pub line: u32,
}

impl std::fmt::Display for SheetRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.sheet, self.line)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    /// Bobina / elemento principal (maestro de referencias cruzadas).
    Coil,
    /// Contacto auxiliar NA.
    ContactNo,
    /// Contacto auxiliar NC.
    ContactNc,
    /// Contacto principal de potencia.
    PowerContact,
    /// Cualquier otro símbolo.
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub tag: Designation,
    pub kind: DeviceKind,
    pub at: SheetRef,
}

/// Referencias cruzadas de un dispositivo: dónde está la bobina y sus contactos.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CrossRef {
    pub coil: Option<SheetRef>,
    pub no: Vec<SheetRef>,
    pub nc: Vec<SheetRef>,
    pub power: Vec<SheetRef>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), sheets: Vec::new(), devices: Vec::new() }
    }

    /// Calcula las referencias cruzadas agrupando por designación completa.
    pub fn cross_references(&self) -> BTreeMap<String, CrossRef> {
        let mut map: BTreeMap<String, CrossRef> = BTreeMap::new();
        for d in &self.devices {
            let x = map.entry(d.tag.to_string()).or_default();
            match d.kind {
                DeviceKind::Coil => x.coil = Some(d.at),
                DeviceKind::ContactNo => x.no.push(d.at),
                DeviceKind::ContactNc => x.nc.push(d.at),
                DeviceKind::PowerContact => x.power.push(d.at),
                DeviceKind::Other => {}
            }
        }
        for x in map.values_mut() {
            x.no.sort();
            x.nc.sort();
            x.power.sort();
        }
        map
    }

    /// Contactos cuya bobina no existe en el proyecto (error típico de revisión).
    pub fn orphan_contacts(&self) -> Vec<&Device> {
        let xr = self.cross_references();
        self.devices
            .iter()
            .filter(|d| !matches!(d.kind, DeviceKind::Coil | DeviceKind::Other))
            .filter(|d| xr.get(&d.tag.to_string()).is_some_and(|x| x.coil.is_none()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(tag: &str, kind: DeviceKind, sheet: u32, line: u32) -> Device {
        Device { tag: Designation::parse(tag).unwrap(), kind, at: SheetRef { sheet, line } }
    }

    #[test]
    fn cross_refs_and_orphans() {
        let mut p = Project::new("demo");
        p.devices = vec![
            dev("-K1", DeviceKind::Coil, 3, 12),
            dev("-K1", DeviceKind::ContactNo, 3, 14),
            dev("-K1", DeviceKind::ContactNo, 5, 2),
            dev("-K1", DeviceKind::PowerContact, 2, 4),
            dev("-K2", DeviceKind::ContactNc, 4, 8),
        ];
        let xr = p.cross_references();
        let k1 = &xr["-K1"];
        assert_eq!(k1.coil, Some(SheetRef { sheet: 3, line: 12 }));
        assert_eq!(k1.no.len(), 2);
        assert_eq!(k1.power[0].to_string(), "2.4");
        let orphans = p.orphan_contacts();
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].tag.product, "K2");
    }

    #[test]
    fn project_roundtrips_as_json() {
        let mut p = Project::new("demo");
        p.devices.push(dev("=M01+TC1-K3", DeviceKind::Coil, 1, 1));
        let s = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&s).unwrap();
        assert_eq!(back.devices[0].tag.to_string(), "=M01+TC1-K3");
    }
}
