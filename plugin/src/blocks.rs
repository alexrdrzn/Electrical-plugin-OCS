//! Traducción de símbolos del motor a bloques DWG.

use elec_engine::symbols::{Prim, Symbol};
use ocs_plugin_api::host::codec::entities::{
    Arc, AttributeDefinition, AttributeEntity, Circle, Insert, Line, Text,
};
use ocs_plugin_api::host::codec::types::Vector3;
use ocs_plugin_api::host::{EntityType, HostApi, TableOperation};

fn v(p: [f64; 2]) -> Vector3 {
    Vector3::new(p[0], p[1], 0.0)
}

/// Convierte primitivas del motor a entidades, desplazadas por `offset`.
pub fn prims_to_entities(prims: &[Prim], offset: [f64; 2]) -> Vec<EntityType> {
    let o = |p: [f64; 2]| v([p[0] + offset[0], p[1] + offset[1]]);
    prims
        .iter()
        .map(|p| match p {
            Prim::Line { a, b } => EntityType::Line(Line::from_points(o(*a), o(*b))),
            Prim::Circle { c, r } => EntityType::Circle(Circle::from_center_radius(o(*c), *r)),
            Prim::Arc { c, r, start, end } => EntityType::Arc(Arc::from_center_radius_angles(
                o(*c),
                *r,
                start.to_radians(),
                end.to_radians(),
            )),
            Prim::Text { at, height, value } => {
                EntityType::Text(Text::with_value(value.as_ref(), o(*at)).with_height(*height))
            }
        })
        .collect()
}

/// Entidades de la definición del bloque (coordenadas locales).
pub fn block_entities(sym: &Symbol) -> Vec<EntityType> {
    let mut out = prims_to_entities(&sym.prims, [0.0, 0.0]);
    for a in &sym.attrs {
        let mut def = AttributeDefinition::new(a.tag.into(), "Designación".into(), String::new());
        def.insertion_point = v(a.at);
        def.height = a.height;
        out.push(EntityType::AttributeDefinition(def));
    }
    for (i, name) in sym.terminal_names(0).iter().enumerate() {
        let mut def = AttributeDefinition::new(format!("T{}", i + 1), "Borne".into(), name.clone());
        def.insertion_point = v(sym.terminal_label_at(i));
        def.height = TERMINAL_TEXT;
        out.push(EntityType::AttributeDefinition(def));
    }
    out
}

/// Altura del texto de los números de borne.
pub const TERMINAL_TEXT: f64 = 1.8;

/// Crea la capa si no existe.
pub fn ensure_layer(host: &mut dyn HostApi, name: &str, color: i16) {
    if host.document().layers.get(name).is_none() {
        host.add_layer(ocs_plugin_api::host::LayerConfig {
            name: name.into(),
            color: Some(ocs_plugin_api::host::codec::types::Color::from_index(color)),
            ..Default::default()
        });
    }
}

/// Crea la definición del bloque si el dibujo aún no la tiene.
///
/// `BlockCreate` copia entidades existentes, así que se dibujan en espacio
/// modelo y se mueven al bloque (`erase_originals`).
pub fn ensure_block(host: &mut dyn HostApi, sym: &Symbol) -> Result<(), String> {
    if host.document().block_records.get(sym.block).is_some() {
        return Ok(());
    }
    let handles = host.add_entities(block_entities(sym));
    host.table_operation(TableOperation::BlockCreate {
        name: sym.block.to_string(),
        entities: handles.clone(),
        base_point: [0.0; 3],
        erase_originals: true,
        description: Some(format!("{} (IEC 60617) — OCS Electrical", sym.name)),
    })
    .map(|_| ())
    .inspect_err(|_| {
        // No dejar geometría suelta si el bloque no se creó.
        host.remove_entities(handles);
    })
}

/// Referencia de bloque con atributos (TAG y bornes) y XDATA, lista para insertar en `at`.
/// `ordinal` es el número de orden del contacto (0 si no aplica).
pub fn make_insert(sym: &Symbol, at: [f64; 3], tag: &str, ordinal: u32) -> Insert {
    let names = sym.terminal_names(ordinal);
    make_insert_named(sym, at, tag, &names, crate::xdata::device_record(sym.id, tag, ordinal))
}

/// Como `make_insert`, con nombres de borne propios (p. ej. direcciones PLC) y registro XDATA dado.
pub fn make_insert_named(
    sym: &Symbol,
    at: [f64; 3],
    tag: &str,
    names: &[String],
    record: ocs_plugin_api::host::ExtendedDataRecord,
) -> Insert {
    let mut ins = Insert::new(sym.block, Vector3::new(at[0], at[1], at[2]));
    for a in &sym.attrs {
        let mut att = AttributeEntity::new(a.tag.into(), tag.into());
        att.insertion_point = Vector3::new(at[0] + a.at[0], at[1] + a.at[1], at[2]);
        att.height = a.height;
        ins.attributes.push(att);
    }
    for (i, name) in names.iter().enumerate() {
        let p = sym.terminal_label_at(i);
        let mut att = AttributeEntity::new(format!("T{}", i + 1), name.clone());
        att.insertion_point = Vector3::new(at[0] + p[0], at[1] + p[1], at[2]);
        att.height = TERMINAL_TEXT;
        ins.attributes.push(att);
    }
    ins.common.extended_data.upsert_record(record);
    ins
}
