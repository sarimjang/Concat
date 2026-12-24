// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The JSON form of wide time: `{"num":string,"den":string}`.
//!
//! concat-core has no dependencies, so its types carry no serde impls;
//! these wrappers are the wire side of them. A time and a ratio look the
//! same on the wire, and the field a value sits in says which it is.

use std::fmt;

use concat_core::wide_time::excerpt;
use concat_core::{Ratio128, Time128, WideTimeError};
use serde::de::{Error, MapAccess, Visitor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const FIELDS: &[&str] = &["num", "den"];

/// A [`Time128`] as records carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireTime(pub Time128);

/// A [`Ratio128`] as records carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireRatio(pub Ratio128);

impl Serialize for WireTime {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        write_parts(serializer, self.0.num(), self.0.den())
    }
}

impl Serialize for WireRatio {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        write_parts(serializer, self.0.num(), self.0.den())
    }
}

impl<'de> Deserialize<'de> for WireTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read_parts(deserializer, Time128::from_canonical).map(WireTime)
    }
}

impl<'de> Deserialize<'de> for WireRatio {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read_parts(deserializer, Ratio128::from_canonical).map(WireRatio)
    }
}

fn write_parts<S: Serializer>(serializer: S, num: i128, den: i128) -> Result<S::Ok, S::Error> {
    let mut object = serializer.serialize_struct("Rational128", FIELDS.len())?;
    object.serialize_field("num", &num.to_string())?;
    object.serialize_field("den", &den.to_string())?;
    object.end()
}

/// Read exactly the two string fields and hand them to `build`. Written
/// out because a derived struct would also take the array `["1","3"]`.
fn read_parts<'de, D: Deserializer<'de>, T>(
    deserializer: D,
    build: fn(&str, &str) -> Result<T, WideTimeError>,
) -> Result<T, D::Error> {
    struct Parts<T>(fn(&str, &str) -> Result<T, WideTimeError>);
    impl<'de, T> Visitor<'de> for Parts<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object with canonical decimal strings num and den")
        }
        // The default message would quote all of it.
        fn visit_str<E: Error>(self, text: &str) -> Result<T, E> {
            Err(E::custom(format_args!(
                "{} is not an object with num and den",
                excerpt(text)
            )))
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<T, A::Error> {
            let (mut num, mut den) = (None::<String>, None::<String>);
            while let Some(key) = map.next_key::<String>()? {
                let (slot, name) = match key.as_str() {
                    "num" => (&mut num, "num"),
                    "den" => (&mut den, "den"),
                    other => {
                        let other = excerpt(other);
                        return Err(A::Error::custom(format_args!("unknown field {other}")));
                    }
                };
                if slot.replace(map.next_value()?).is_some() {
                    return Err(A::Error::duplicate_field(name));
                }
            }
            let num = num.ok_or_else(|| A::Error::missing_field("num"))?;
            let den = den.ok_or_else(|| A::Error::missing_field("den"))?;
            (self.0)(&num, &den).map_err(A::Error::custom)
        }
    }
    // Not `deserialize_map`, which refuses a string before the visitor can.
    deserializer.deserialize_any(Parts(build))
}

/// Both are the same object in the schema; the field says which it is.
#[cfg(feature = "schema")]
macro_rules! wide_schema {
    ($name:ident) => {
        impl schemars::JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }
            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "type": "object",
                    "description": "num/den in lowest terms, as decimal strings; den is positive.",
                    "properties": {
                        "num": { "type": "string", "description": "A whole number in decimal digits, such as \"-3\"." },
                        "den": { "type": "string", "description": "The same, above 0; num/den is in lowest terms." },
                    },
                    "required": FIELDS,
                    "additionalProperties": false,
                })
            }
        }
    };
}
#[cfg(feature = "schema")]
wide_schema!(WireTime);
#[cfg(feature = "schema")]
wide_schema!(WireRatio);
