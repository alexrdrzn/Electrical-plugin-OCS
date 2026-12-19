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

/// Entidades de la definición del bloque (coordenadas locales).
pub fn block_entities(sym: &Symbol) -> Vec<EntityType> {
    let mut out: Vec<EntityType> = sym
        .prims
        .iter()
        .map(|p| match *p {
            Prim::Line { a, b } => EntityType::Line(Line::from_points(v(a), v(b))),
            Prim::Circle { c, r } => EntityType::Circle(Circle::from_center_radius(v(c), r)),
            Prim::Arc { c, r, start, end } => EntityType::Arc(Arc::from_center_radius_angles(
                v(c),
                r,
                start.to_radians(),
                end.to_radians(),
            )),
            Prim::Text { at, height, value } => {
                EntityType::Text(Text::with_value(value, v(at)).with_height(height))
            }
        })
        .collect();
    for a in &sym.attrs {
        let mut def = AttributeDefinition::new(a.tag.into(), "Designación".into(), String::new());
        def.insertion_point = v(a.at);
        def.height = a.height;
        out.push(EntityType::AttributeDefinition(def));
    }
    out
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

/// Referencia de bloque con su atributo TAG y XDATA, lista para insertar en `at`.
pub fn make_insert(sym: &Symbol, at: [f64; 3], tag: &str) -> Insert {
    let mut ins = Insert::new(sym.block, Vector3::new(at[0], at[1], at[2]));
    for a in &sym.attrs {
        let mut att = AttributeEntity::new(a.tag.into(), tag.into());
        att.insertion_point = Vector3::new(at[0] + a.at[0], at[1] + a.at[1], at[2]);
        att.height = a.height;
        ins.attributes.push(att);
    }
    ins.common.extended_data.upsert_record(crate::xdata::device_record(sym.id, tag));
    ins
}
