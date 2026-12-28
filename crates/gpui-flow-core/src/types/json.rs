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

/// The derived code of a type with `extra` fields, plus what it cannot do: a field that was
/// `null` stays one, and with `without_data` no data stays none.
macro_rules! object {
    ($name:ident $(<$data:ident $(: $default:ident)?>)? $(, $without_data:ident)?) => {
        impl<$($data: Serialize)?> Serialize for $name $(<$data>)? {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let mut value = $name::serialize(self, serde_json::value::Serializer)
                    .map_err(serde::ser::Error::custom)?;
                if let Value::Object(fields) = &mut value {
                    $(
                        let $without_data = "data";
                        if fields.get($without_data) == Some(&Value::Null) {
                            fields.remove($without_data);
                        }
                    )?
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
                    // a `label` of React can be a number, which is kept but not shown
                    if fields.get("label").is_some_and(|label| !label.is_string())
                        && let Some(label) = fields.remove("label")
                    {
                        kept.insert("label".into(), label);
                    }
                }
                let mut object = $name::deserialize(value).map_err(De::Error::custom)?;
                object.extra.extend(kept);
                Ok(object)
            }
        }
    };
}

object!(NodeBase<D>);
object!(EdgeBase<D: Default>, without_data);
object!(NodeHandle);
object!(EdgeMarker);
