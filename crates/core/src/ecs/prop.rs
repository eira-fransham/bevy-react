//! Entities in props.

use std::fmt;

use bevy::prelude::Entity;
use serde::de::{Deserializer, Error, Unexpected, Visitor};
use ts_rs::TS;

use super::value::MARK;

/// An `Entity` as an attribute's value: `Attribute<PropEntity>`.
///
/// `JSON` has no `bigint`, so props carry one as a number while that is exact,
/// up to 2^53, and past it as text (`bigintProp` in `js/src/ecs/values.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PropEntity(pub Entity);

/// The `bevy-react` package's `Entity`, so there is nothing to declare.
impl TS for PropEntity {
    type WithoutGenerics = Self;

    fn name() -> String {
        "Entity".into()
    }

    fn inline() -> String {
        Self::name()
    }

    fn inline_flattened() -> String {
        panic!("an entity cannot be flattened")
    }

    fn decl() -> String {
        panic!("`bevy-react` declares `Entity`")
    }

    fn decl_concrete() -> String {
        Self::decl()
    }
}

impl<'de> serde::Deserialize<'de> for PropEntity {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(EntityVisitor)
    }
}

struct EntityVisitor;

impl Visitor<'_> for EntityVisitor {
    type Value = PropEntity;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an entity")
    }

    fn visit_u64<E: Error>(self, bits: u64) -> Result<PropEntity, E> {
        Entity::try_from_bits(bits)
            .map(PropEntity)
            .ok_or_else(|| E::invalid_value(Unexpected::Unsigned(bits), &self))
    }

    // Some engines give every number as one.
    fn visit_f64<E: Error>(self, bits: f64) -> Result<PropEntity, E> {
        const MAX_SAFE: f64 = ((1u64 << 53) - 1) as f64;
        if bits.fract() != 0.0 || !(0.0..=MAX_SAFE).contains(&bits) {
            return Err(E::invalid_value(Unexpected::Float(bits), &self));
        }
        self.visit_u64(bits as u64)
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<PropEntity, E> {
        let bits = text.strip_prefix(MARK).and_then(|bits| bits.parse().ok());
        match bits {
            Some(bits) => self.visit_u64(bits),
            None => Err(E::invalid_value(Unexpected::Str(text), &self)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prop_entity_reads_both_forms() {
        let read = |json: &str| serde_json::from_str::<PropEntity>(json);
        let near = Entity::from_bits(5);
        let far = Entity::from_bits((3 << 60) | 12_345);
        assert_eq!(read("5").unwrap(), PropEntity(near));
        assert_eq!(read("5.0").unwrap(), PropEntity(near));
        let text = format!("\"\\u0001{}\"", far.to_bits());
        assert_eq!(read(&text).unwrap(), PropEntity(far));
        for bad in ["-1", "5.5", "1e300", "\"5\"", "\"\\u0001x\"", "true"] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
