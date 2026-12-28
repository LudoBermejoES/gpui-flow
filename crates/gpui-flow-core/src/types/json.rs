//! The JSON of a saved flow. What is read is written back as it was.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use serde_json::{Map, Value};

use super::{CoordinateExtent, EdgeBase, EdgeMarker, NodeBase, NodeHandle};

/// Fields of the JSON that a type does not have.
pub type ExtraFields = Map<String, Value>;

/// `JSON.stringify` writes a whole number without a fraction.
fn whole_numbers(value: &mut Value) {
    match value {
        Value::Number(number) if number.is_f64() => {
            let float = number.as_f64().unwrap_or_default();
            // up to 2^53 every whole number is exact
            if float.fract() == 0.0 && float.abs() <= 9_007_199_254_740_992.0 {
                *value = Value::from(float as i64);
            }
        }
        Value::Array(values) => values.iter_mut().for_each(whole_numbers),
        Value::Object(map) => map.values_mut().for_each(whole_numbers),
        _ => {}
    }
}

pub(super) fn as_javascript<S: Serializer>(
    value: &impl Serialize,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut value = serde_json::to_value(value).map_err(serde::ser::Error::custom)?;
    whole_numbers(&mut value);
    value.serialize(serializer)
}

/// Infinity has no JSON, `JSON.stringify` writes `null`: the first corner of an extent is then
/// without a lower limit, the second without an upper one.
pub(super) fn read_extent<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<CoordinateExtent, D::Error> {
    let [min, max] = <[[Option<f64>; 2]; 2]>::deserialize(deserializer)?;
    Ok([
        min.map(|value| value.unwrap_or(f64::NEG_INFINITY)),
        max.map(|value| value.unwrap_or(f64::INFINITY)),
    ])
}

/// The fields of the typed objects in a field, all numbers.
const PATH_OPTIONS: [&str; 4] = ["curvature", "offset", "borderRadius", "stepPosition"];
const POSITION: [&str; 2] = ["x", "y"];
const MEASURED: [&str; 2] = ["width", "height"];

type Fits = fn(&Value) -> bool;

/// Moves what a field cannot hold to `kept`: React's `label` can be a number, `zIndex` a
/// fraction, `pathOptions` of a custom edge anything.
fn set_aside(fields: &mut ExtraFields, kept: &mut ExtraFields) {
    let typed: [(&str, Fits); 3] = [
        ("label", Value::is_string),
        ("zIndex", Value::is_i64),
        ("pathOptions", Value::is_object),
    ];
    for (key, fits) in typed {
        if fields.get(key).is_some_and(|value| !fits(value))
            && let Some(value) = fields.remove(key)
        {
            kept.insert(key.into(), value);
        }
    }
}

/// Moves what the typed object of `field` cannot hold to `kept`.
fn set_aside_in(fields: &mut ExtraFields, kept: &mut ExtraFields, field: &str, known: &[&str]) {
    if let Some(Value::Object(object)) = fields.get_mut(field) {
        let mut rest = ExtraFields::new();
        object.retain(|key, value| {
            let fits = known.contains(&key.as_str()) && value.is_number();
            if !fits {
                rest.insert(key.clone(), value.take());
            }
            fits
        });
        if !rest.is_empty() {
            kept.insert(field.into(), rest.into());
        }
    }
}

/// What a node has of its own: `position`, `measured` and data that can be left out.
fn set_aside_of_node(fields: &mut ExtraFields, kept: &mut ExtraFields) {
    set_aside_in(fields, kept, "position", &POSITION);
    set_aside_in(fields, kept, "measured", &MEASURED);
    // `JSON.stringify` drops `data: undefined`
    fields.entry("data").or_insert(Value::Null);
}

/// What an edge has of its own: data that can be `null`, and `pathOptions`.
fn set_aside_of_edge(fields: &mut ExtraFields, kept: &mut ExtraFields) {
    // `data: null` reads as the default, a struct has no other way to take it
    if fields.get("data") == Some(&Value::Null) {
        fields.remove("data");
    }
    set_aside_in(fields, kept, "pathOptions", &PATH_OPTIONS);
}

/// The derived code of a type with `extra` fields, plus what it cannot do: a field that was
/// `null` stays one, and in a node or an edge no data stays none.
macro_rules! object {
    ($name:ident $(<$data:ident $(: $default:ident)?>)? $(, $set_aside_own:ident)?) => {
        impl<$($data: Serialize)?> Serialize for $name $(<$data>)? {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let mut value = $name::serialize(self, serde_json::value::Serializer)
                    .map_err(serde::ser::Error::custom)?;
                if let Value::Object(fields) = &mut value {
                    // `NodeHandle` and `EdgeMarker` have neither `data` nor typed objects
                    if fields.get("data") == Some(&Value::Null) {
                        fields.remove("data");
                    }
                    // what was set aside goes back under the fields that are set
                    for field in ["pathOptions", "position", "measured"] {
                        if let Some(Value::Object(rest)) = self.extra.get(field)
                            && let Some(Value::Object(object)) = fields.get_mut(field)
                        {
                            for (key, value) in rest {
                                object.entry(key.clone()).or_insert_with(|| value.clone());
                            }
                        }
                    }
                    for (key, _) in self.extra.iter().filter(|(_, value)| value.is_null()) {
                        fields.entry(key.clone()).or_insert(Value::Null);
                    }
                }
                whole_numbers(&mut value);
                value.serialize(serializer)
            }
        }

        impl<'de, $($data: Deserialize<'de> $(+ $default)?)?> Deserialize<'de> for $name $(<$data>)? {
            fn deserialize<De: Deserializer<'de>>(deserializer: De) -> Result<Self, De::Error> {
                let mut value = Value::deserialize(deserializer)?;
                let mut kept = ExtraFields::new();
                if let Some(fields) = value.as_object_mut() {
                    let nulls = fields.iter().filter(|(_, value)| value.is_null());
                    kept.extend(nulls.map(|(key, value)| (key.clone(), value.clone())));
                    set_aside(fields, &mut kept);
                    $($set_aside_own(fields, &mut kept);)?
                }
                let mut object = $name::deserialize(value).map_err(De::Error::custom)?;
                object.extra.extend(kept);
                Ok(object)
            }
        }
    };
}

object!(NodeBase<D>, set_aside_of_node);
object!(EdgeBase<D: Default>, set_aside_of_edge);
object!(NodeHandle);
object!(EdgeMarker);
