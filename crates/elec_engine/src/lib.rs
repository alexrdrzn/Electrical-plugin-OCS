//! Motor de dominio eléctrico.
//!
//! Regla de arquitectura: este crate solo depende de `std` + `serde`.
//! No conoce a Open CAD Studio; el plugin traduce entre este modelo y las
//! entidades DWG (vía XDATA). Así el proyecto sobrevive a cambios de la API
//! del host o a un cambio de host.

pub mod designation;
pub mod ladder;
pub mod panel;
pub mod plc;
pub mod power;
pub mod project;
pub mod report;
pub mod symbols;
pub mod wire;
pub mod wiring;
pub mod xref;

pub use designation::{next_free, Designation};
pub use project::{Device, DeviceKind, Project, Sheet, SheetRef};
pub use wire::{WireNumbering, WireScheme};
