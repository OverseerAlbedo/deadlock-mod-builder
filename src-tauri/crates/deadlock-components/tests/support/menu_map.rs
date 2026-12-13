//! A hero selection map's entity lump built from the shape of a decoded one
//! (never its bytes): every entity's key values under
//! `m_entityKeyValues[].keyValues3Data.values`, places and angles as text.
#![allow(dead_code)]
use deadlock_resource::{binary, Kind, Value};
use std::path::Path;

/// One entity: class, model (may be empty), origin and angles ("x y z"), and any further keys.
pub struct Entity<'a> {
    pub class: &'a str,
    pub model: &'a str,
    pub origin: [f64; 3],
    pub angles: [f64; 3],
    pub more: Vec<(&'a str, Value)>,
}
pub fn entity<'a>(class: &'a str, model: &'a str, origin: [f64; 3], yaw: f64) -> Entity<'a> {
    Entity { class, model, origin, angles: [0., yaw, 0.], more: vec![] }
}
impl<'a> Entity<'a> {
    /// With all three angles (pitch, yaw, roll).
    pub fn angled(mut self, angles: [f64; 3]) -> Self {
        self.angles = angles;
        self
    }
    /// With one more key kept as text.
    pub fn with(mut self, key: &'a str, text: &str) -> Self {
        self.more.push((key, s(text)));
        self
    }
    /// With one more key kept as a number.
    pub fn with_number(mut self, key: &'a str, number: f64) -> Self {
        self.more.push((key, Value::new(Kind::F64(number))));
        self
    }
}

fn s(text: &str) -> Value {
    Value::new(Kind::String(text.into()))
}
fn obj(rows: Vec<(&str, Value)>) -> Value {
    Value::new(Kind::Object(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}
fn three(v: [f64; 3]) -> String {
    format!("{:.6} {:.6} {:.6}", v[0], v[1], v[2])
}

/// The lump's DATA root, places and angles as text (`"x y z"`).
pub fn lump(entities: &[Entity]) -> Value {
    lump_as(entities, false)
}
/// The same with places and angles as arrays of numbers (as some maps keep them).
pub fn lump_with_arrays(entities: &[Entity]) -> Value {
    lump_as(entities, true)
}
fn lump_as(entities: &[Entity], arrays: bool) -> Value {
    let place = |v: [f64; 3]| if arrays { Value::new(Kind::Array(v.iter().map(|x| Value::new(Kind::F64(*x))).collect())) } else { s(&three(v)) };
    let rows = entities
        .iter()
        .map(|e| {
            let mut values = vec![("classname", s(e.class)), ("origin", place(e.origin)), ("angles", place(e.angles))];
            if !e.model.is_empty() {
                values.push(("model", s(e.model)));
            }
            values.extend(e.more.iter().map(|(key, value)| (*key, value.clone())));
            obj(vec![("m_connections", Value::new(Kind::Array(vec![]))), ("keyValues3Data", obj(vec![("version", Value::new(Kind::I64(1))), ("values", obj(values))]))])
        })
        .collect();
    obj(vec![("m_name", s("default_ents")), ("m_entityKeyValues", Value::new(Kind::Array(rows)))])
}

/// A resource file holding only `data` as its DATA block.
pub fn resource(data: &Value) -> Vec<u8> {
    let bytes = binary::encode(data, [7; 16]).unwrap();
    let mut out = vec![0u8; 16 + 12];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&1u32.to_le_bytes());
    out.resize((out.len() + 15) & !15, 0);
    let start = out.len();
    out.extend_from_slice(&bytes);
    out[16..20].copy_from_slice(b"DATA");
    out[20..24].copy_from_slice(&((start - 20) as u32).to_le_bytes());
    out[24..28].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    let total = out.len() as u32;
    out[0..4].copy_from_slice(&total.to_le_bytes());
    out
}

/// Writes the map `name` beside the game archive in `game_dir`, as the game
/// keeps them: `maps/ui/hero_prefabs/<name>.vpk`, holding
/// `maps/ui/hero_prefabs/<name>/entities/default_ents.vents_c`.
pub fn write_map(game_dir: &Path, name: &str, entities: &[Entity]) {
    let inner = format!("maps/ui/hero_prefabs/{name}/entities/default_ents.vents_c");
    let folder = game_dir.join(format!("map-{name}"));
    let place = folder.join(&inner);
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(&place, resource(&lump(entities))).unwrap();
    let maps = game_dir.join("maps/ui/hero_prefabs");
    std::fs::create_dir_all(&maps).unwrap();
    deadlock_vpk::write_vpk(&folder, &[inner], &maps.join(format!("{name}.vpk")), None, 2, &mut || Ok(())).unwrap();
}
