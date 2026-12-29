//! Which types TypeScript may use, and how their values cross: JSON made from
//! reflection.
//!
//! JSON can't hold everything, so some values are strings that start with
//! [`MARK`] (`js/src/ecs/values.ts` has the other side):
//!
//! | Value | JSON |
//! |---|---|
//! | `Entity`, and integers of 64 bits or more | the mark and the decimal digits; `Entity` as its bits |
//! | `NaN`, `inf`, `-inf` | the mark and `NaN`, `Infinity`, `-Infinity` |
//! | Text that starts with the mark | the text, with one more in front |
//!
//! A map is an object with one key, the mark and `map`, that has its entries, and
//! a set likewise. If the keys would be objects in JavaScript, which its `Map`
//! can't look up, they are arrays instead.

use std::any::TypeId;
use std::borrow::Cow;
use std::collections::HashMap;

use bevy::ecs::component::ComponentId;
use bevy::prelude::*;
use bevy::reflect::array::DynamicArray;
use bevy::reflect::enums::{DynamicEnum, DynamicVariant, EnumInfo, VariantInfo, VariantType};
use bevy::reflect::list::DynamicList;
use bevy::reflect::map::{DynamicMap, Map};
use bevy::reflect::set::{DynamicSet, Set};
use bevy::reflect::structs::DynamicStruct;
use bevy::reflect::tuple::DynamicTuple;
use bevy::reflect::tuple_struct::DynamicTupleStruct;
use bevy::reflect::{
    FromReflect, GetTypeRegistration, NamedField, PartialReflect, ReflectRef, TypeInfo,
    TypeRegistry, Typed, UnnamedField,
};
use serde_json::Value;
use smol_str::SmolStr;

use super::ReactValue;
use super::watch::Inbox;

/// Starts a string that stands for something else.
pub(crate) const MARK: char = '\u{1}';
const MAP: &str = "\u{1}map";
const SET: &str = "\u{1}set";

pub(crate) type ReadFn = for<'w> fn(EntityRef<'w>) -> Option<&'w dyn PartialReflect>;
/// Gives an event or a message to the world, or says why it can't.
pub(crate) type SendFn = fn(&mut World, Box<dyn PartialReflect>) -> Result<(), String>;

type Converted = Result<Box<dyn PartialReflect>, String>;

/// What TypeScript may do with a type.
#[derive(Clone, Copy)]
pub(crate) enum Use {
    Component(ComponentId, ReadFn),
    Resource(ComponentId, ReadFn),
    Event(SendFn),
    Message {
        write: SendFn,
        /// Starts collecting them for JS.
        inbox: fn(&World) -> Inbox,
    },
}

impl Use {
    /// The function that `bevy.ts` makes the type's descriptor with.
    pub fn name(&self) -> &'static str {
        match self {
            Use::Component(..) => "component",
            Use::Resource(..) => "resource",
            Use::Event(_) => "event",
            Use::Message { .. } => "message",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Entry {
    pub info: &'static TypeInfo,
    pub used: Use,
}

/// A [`ReactValue`], for its type erased.
#[derive(Clone, Copy)]
pub(crate) struct ValueType {
    pub info: &'static TypeInfo,
    pub as_info: &'static TypeInfo,
    pub docs: Option<&'static str>,
    to: fn(&dyn PartialReflect) -> Option<Box<dyn PartialReflect>>,
    from: fn(Box<dyn PartialReflect>) -> Converted,
}

/// The types that TypeScript may use.
#[derive(Resource, Clone, Default)]
pub(crate) struct ReactTypeRegistry {
    /// By type path, which is what TypeScript names them by.
    entries: HashMap<&'static str, Entry>,
    values: HashMap<TypeId, ValueType>,
    /// The types inside the others. Bevy's description of a set only names the
    /// type of its items.
    infos: HashMap<TypeId, &'static TypeInfo>,
}

impl ReactTypeRegistry {
    pub fn add(&mut self, info: &'static TypeInfo, used: Use) {
        let entry = self
            .entries
            .entry(info.type_path())
            .or_insert(Entry { info, used });
        let (was, is) = (entry.used.name(), used.name());
        assert!(
            was == is,
            "{} is already registered as {} {was}, so it can't also be {} {is}",
            info.type_path(),
            article(was),
            article(is),
        );
    }

    /// Keeps the descriptions of `T` and of the types inside it.
    pub fn learn<T: GetTypeRegistration>(&mut self) {
        let mut types = TypeRegistry::empty();
        types.register::<T>();
        self.infos
            .extend(types.iter().map(|ty| (ty.type_id(), ty.type_info())));
    }

    pub fn info(&self, id: TypeId) -> Option<&'static TypeInfo> {
        self.infos.get(&id).copied()
    }

    /// Whether JavaScript finds a value of this type again in a `Map` or a
    /// `Set`, as it doesn't with an object.
    pub fn is_key(&self, info: Option<&'static TypeInfo>) -> bool {
        let Some(info) = info else {
            return false;
        };
        if let Some(value) = self.value(info.type_id()) {
            return self.is_key(Some(value.as_info));
        }
        if Scalar::of(info.type_id()).is_some() {
            return true;
        }
        match info {
            TypeInfo::Struct(fields) => fields.field_len() == 0,
            TypeInfo::TupleStruct(fields) => match fields.field_len() {
                0 => true,
                1 => self.is_key(fields.field_at(0).and_then(UnnamedField::type_info)),
                _ => false,
            },
            TypeInfo::Enum(variants) if is_option(info) => {
                self.is_key(option_field(variants).type_info())
            }
            TypeInfo::Enum(variants) => has_no_data(variants),
            _ => false,
        }
    }

    pub fn add_value<T: ReactValue>(&mut self) {
        self.learn::<T::As>();
        self.values.insert(
            TypeId::of::<T>(),
            ValueType {
                info: T::type_info(),
                as_info: <T::As as Typed>::type_info(),
                docs: T::DOCS.or(T::type_info().docs()),
                to: |value| {
                    let value = value.try_downcast_ref::<T>()?;
                    Some(Box::new(value.to_react()))
                },
                from: |value| {
                    let value = T::As::from_reflect(&*value).ok_or("it has the wrong shape")?;
                    Ok(Box::new(T::from_react(value)?))
                },
            },
        );
    }

    pub fn get(&self, path: &str) -> Option<&Entry> {
        self.entries.get(path)
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }

    pub fn extend(&mut self, other: &Self) {
        self.entries.extend(&other.entries);
        self.values.extend(&other.values);
        self.infos.extend(&other.infos);
    }

    /// What `other` lacks.
    pub fn without(&self, other: &Self) -> Self {
        let mut own = self.clone();
        own.entries
            .retain(|path, _| !other.entries.contains_key(path));
        own.values.retain(|id, _| !other.values.contains_key(id));
        own
    }

    pub fn values(&self) -> impl Iterator<Item = &ValueType> {
        self.values.values()
    }

    pub fn value(&self, id: TypeId) -> Option<&ValueType> {
        self.values.get(&id)
    }
}

fn article(word: &str) -> &'static str {
    if word.starts_with('e') { "an" } else { "a" }
}

/// Types whose values are one JSON value, without looking inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scalar {
    Bool,
    Number,
    BigInt,
    Text,
    Entity,
}

impl Scalar {
    pub fn of(id: TypeId) -> Option<Self> {
        macro_rules! any {
            ($($ty:ty),*) => { [$(TypeId::of::<$ty>()),*].contains(&id) };
        }
        Some(if any!(bool) {
            Self::Bool
        } else if any!(f32, f64, i8, i16, i32, u8, u16, u32) {
            Self::Number
        } else if any!(i64, u64, i128, u128, isize, usize) {
            Self::BigInt
        } else if any!(String, Cow<'static, str>, &'static str, char, Name, SmolStr) {
            Self::Text
        } else if any!(Entity) {
            Self::Entity
        } else {
            return None;
        })
    }
}

/// Whether the type is `Option`, which crosses as the value or `null`.
pub(crate) fn is_option(info: &TypeInfo) -> bool {
    let path = info.type_path_table();
    path.module_path() == Some("core::option") && path.ident() == Some("Option")
}

/// What `Some` holds.
pub(crate) fn option_field(info: &'static EnumInfo) -> &'static UnnamedField {
    match info.variant("Some") {
        Some(VariantInfo::Tuple(some)) => some.field_at(0).unwrap(),
        _ => unreachable!("an Option has Some"),
    }
}

/// `rope_length` or `RopeLength` as `ropeLength`.
pub(crate) fn camel_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper = false;
    for c in name.chars() {
        match c {
            '_' => upper = !out.is_empty(),
            _ if out.is_empty() => out.extend(c.to_lowercase()),
            _ if upper => {
                out.extend(c.to_uppercase());
                upper = false;
            }
            _ => out.push(c),
        }
    }
    out
}

/// The name to start a path with.
pub(crate) fn short_name(info: &TypeInfo) -> &'static str {
    let path = info.type_path_table();
    path.ident().unwrap_or(path.short_path())
}

pub(crate) fn no_type(path: &str, type_path: &str) -> String {
    format!("{path}: {type_path} has no TypeScript type")
}

/// `value` as JSON. The error names the field that can't cross.
pub(crate) fn to_json(
    value: &dyn PartialReflect,
    registry: &ReactTypeRegistry,
) -> Result<String, String> {
    let mut writer = Writer {
        out: String::new(),
        path: value
            .get_represented_type_info()
            .map_or("value", short_name)
            .into(),
        registry,
    };
    writer.value(value)?;
    Ok(writer.out)
}

struct Writer<'a> {
    out: String,
    /// Where the value being written is, for errors.
    path: String,
    registry: &'a ReactTypeRegistry,
}

type Written = Result<(), String>;

impl Writer<'_> {
    fn value(&mut self, value: &dyn PartialReflect) -> Written {
        let info = value
            .get_represented_type_info()
            .ok_or_else(|| no_type(&self.path, value.reflect_type_path()))?;
        if let Some(convert) = self.registry.value(info.type_id()) {
            let value = (convert.to)(value).ok_or_else(|| no_type(&self.path, info.type_path()))?;
            return self.value(&*value);
        }
        if let Some(scalar) = scalar_json(value) {
            self.out.push_str(&scalar);
            return Ok(());
        }
        match value.reflect_ref() {
            ReflectRef::Struct(fields) if fields.field_len() == 0 => self.out.push_str("true"),
            ReflectRef::Struct(fields) => {
                self.out.push('{');
                for i in 0..fields.field_len() {
                    self.comma(i);
                    self.field(fields.name_at(i).unwrap(), fields.field_at(i).unwrap())?;
                }
                self.out.push('}');
            }
            ReflectRef::TupleStruct(fields) => match fields.field_len() {
                0 => self.out.push_str("true"),
                1 => self.value(fields.field(0).unwrap())?,
                _ => self.items(fields.iter_fields())?,
            },
            ReflectRef::Tuple(fields) => self.items(fields.iter_fields())?,
            ReflectRef::List(items) => self.items(items.iter())?,
            ReflectRef::Array(items) => self.items(items.iter())?,
            ReflectRef::Map(map) => {
                let key = map
                    .get_represented_map_info()
                    .and_then(|map| map.key_info());
                let mut entries = Vec::with_capacity(map.len());
                for (i, (key, value)) in map.iter().enumerate() {
                    entries.push(self.apart(|writer| {
                        writer.inside(&format!("[{i}]"), &|writer| {
                            writer.items([key, value].into_iter())
                        })
                    })?);
                }
                self.collection(entries, info, self.registry.is_key(key).then_some(MAP));
            }
            ReflectRef::Set(set) => {
                let item = match info {
                    TypeInfo::Set(set) => self.registry.info(set.value_ty().id()),
                    _ => None,
                };
                let mut items = Vec::with_capacity(set.len());
                for (i, item) in set.iter().enumerate() {
                    let write = |writer: &mut Self| writer.value(item);
                    items.push(self.apart(|writer| writer.inside(&format!("[{i}]"), &write))?);
                }
                self.collection(items, info, self.registry.is_key(item).then_some(SET));
            }
            ReflectRef::Enum(variant) if is_option(info) => match variant.field_at(0) {
                Some(value) => self.value(value)?,
                None => self.out.push_str("null"),
            },
            ReflectRef::Enum(variant) => {
                let name = json_text(&camel_case(variant.variant_name()));
                if info.as_enum().is_ok_and(has_no_data) {
                    self.out.push_str(&name);
                    return Ok(());
                }
                self.out.push_str("{\"kind\":");
                self.out.push_str(&name);
                match (variant.variant_type(), variant.field_len()) {
                    (VariantType::Struct, len) => {
                        for i in 0..len {
                            self.out.push(',');
                            self.field(variant.name_at(i).unwrap(), variant.field_at(i).unwrap())?;
                        }
                    }
                    (_, 0) => {}
                    (_, 1) => {
                        self.out.push_str(",\"value\":");
                        self.value(variant.field_at(0).unwrap())?;
                    }
                    (_, len) => {
                        self.out.push_str(",\"value\":");
                        self.items((0..len).map(|i| variant.field_at(i).unwrap()))?;
                    }
                }
                self.out.push('}');
            }
            _ => return Err(no_type(&self.path, info.type_path())),
        }
        Ok(())
    }

    /// What `write` writes, by itself.
    fn apart(&mut self, write: impl FnOnce(&mut Self) -> Written) -> Result<String, String> {
        let before = std::mem::take(&mut self.out);
        write(self)?;
        Ok(std::mem::replace(&mut self.out, before))
    }

    /// The items of a map or a set. `kind` is the key of the object that they go
    /// in, if any.
    fn collection(&mut self, mut items: Vec<String>, info: &TypeInfo, kind: Option<&str>) {
        // A hash map's order says nothing, and may differ for the same content.
        if matches!(info.type_path_table().ident(), Some("HashMap" | "HashSet")) {
            items.sort_unstable();
        }
        let items = format!("[{}]", items.join(","));
        match kind {
            Some(kind) => {
                let object = format!("{{{}:{items}}}", json_text(kind));
                self.out.push_str(&object);
            }
            None => self.out.push_str(&items),
        }
    }

    fn comma(&mut self, index: usize) {
        if index > 0 {
            self.out.push(',');
        }
    }

    fn field(&mut self, name: &str, value: &dyn PartialReflect) -> Written {
        let name = camel_case(name);
        self.out.push_str(&json_text(&name));
        self.out.push(':');
        self.inside(&format!(".{name}"), &|writer| writer.value(value))
    }

    fn items<'v>(&mut self, items: impl Iterator<Item = &'v dyn PartialReflect>) -> Written {
        self.out.push('[');
        for (i, item) in items.enumerate() {
            self.comma(i);
            self.inside(&format!("[{i}]"), &|writer| writer.value(item))?;
        }
        self.out.push(']');
        Ok(())
    }

    fn inside(&mut self, step: &str, write: &dyn Fn(&mut Self) -> Written) -> Written {
        let len = self.path.len();
        self.path.push_str(step);
        write(self)?;
        self.path.truncate(len);
        Ok(())
    }
}

fn json_text(text: &str) -> String {
    Value::from(text).to_string()
}

fn scalar_json(value: &dyn PartialReflect) -> Option<String> {
    macro_rules! first {
        ($($ty:ty => $json:expr),* $(,)?) => {
            $(if let Some(value) = value.try_downcast_ref::<$ty>() {
                let json: fn(&$ty) -> String = $json;
                return Some(json(value));
            })*
        };
    }
    fn marked(value: impl std::fmt::Display) -> String {
        format!("\"\\u0001{value}\"")
    }
    fn text(value: &str) -> String {
        if value.starts_with(MARK) {
            json_text(&format!("{MARK}{value}"))
        } else {
            json_text(value)
        }
    }
    fn float(json: Result<String, serde_json::Error>, value: f64) -> String {
        match json {
            Ok(json) if value.is_finite() => json,
            _ if value.is_nan() => marked("NaN"),
            _ if value > 0.0 => marked("Infinity"),
            _ => marked("-Infinity"),
        }
    }
    first! {
        Entity => |v| marked(v.to_bits()),
        f64 => |v| float(serde_json::to_string(v), *v),
        // As the shortest number that gives the same `f32`.
        f32 => |v| float(serde_json::to_string(v), (*v).into()),
        bool => |v| v.to_string(),
        u8 => |v| v.to_string(),
        u16 => |v| v.to_string(),
        u32 => |v| v.to_string(),
        i8 => |v| v.to_string(),
        i16 => |v| v.to_string(),
        i32 => |v| v.to_string(),
        u64 => |v| marked(v),
        i64 => |v| marked(v),
        usize => |v| marked(v),
        isize => |v| marked(v),
        u128 => |v| marked(v),
        i128 => |v| marked(v),
        String => |v| text(v),
        Cow<'static, str> => |v| text(v),
        &'static str => |v| text(v),
        Name => |v| text(v.as_str()),
        SmolStr => |v| text(v.as_str()),
        char => |v| text(v.encode_utf8(&mut [0; 4])),
    }
    None
}

/// An enum of names only, which crosses as text.
pub(crate) fn has_no_data(info: &EnumInfo) -> bool {
    info.iter()
        .all(|variant| matches!(variant, VariantInfo::Unit(_)))
}

/// A value of type `info` from `json`, for `FromReflect`. `path` is the name
/// that errors give it.
pub(crate) fn from_json(
    info: &'static TypeInfo,
    json: &Value,
    registry: &ReactTypeRegistry,
    path: &str,
) -> Converted {
    if let Some(convert) = registry.value(info.type_id()) {
        let value = from_json(convert.as_info, json, registry, path)?;
        return (convert.from)(value).map_err(|error| format!("{path}: {error}"));
    }
    if Scalar::of(info.type_id()).is_some() {
        return scalar_from_json(info, json).map_err(|error| format!("{path}: {error}"));
    }
    let expected = |what: &str| format!("{path}: {json} is not {what}");
    let item = |ty: Option<&'static TypeInfo>, type_path: &str, json: &Value, path: String| {
        let info = ty.ok_or_else(|| no_type(&path, type_path))?;
        from_json(info, json, registry, &path)
    };
    let unnamed = |field: &UnnamedField, json: &Value, path: String| {
        item(field.type_info(), field.type_path(), json, path)
    };
    let named = |field: &NamedField, json: &Value| {
        let name = camel_case(field.name());
        let path = format!("{path}.{name}");
        let Some(json) = json.get(&name) else {
            return Err(format!("{path}: missing"));
        };
        item(field.type_info(), field.type_path(), json, path)
    };
    let tuple = |fields: &mut dyn ExactSizeIterator<Item = &UnnamedField>, json: &Value| {
        let len = fields.len();
        let items = json
            .as_array()
            .filter(|items| items.len() == len)
            .ok_or_else(|| format!("{path}: {json} is not an array of {len}"))?;
        fields
            .zip(items)
            .enumerate()
            .map(|(i, (field, json))| unnamed(field, json, format!("{path}[{i}]")))
            .collect::<Result<Vec<_>, _>>()
    };
    let marker = || match json {
        Value::Bool(true) => Ok(()),
        _ => Err(expected("true")),
    };
    Ok(match info {
        TypeInfo::Struct(info) => {
            let mut value = DynamicStruct::default();
            if info.field_len() == 0 {
                marker()?;
            } else if !json.is_object() {
                return Err(expected("an object"));
            }
            for field in info.iter() {
                value.insert_boxed(field.name(), named(field, json)?);
            }
            Box::new(value)
        }
        TypeInfo::TupleStruct(info) => {
            let mut value = DynamicTupleStruct::default();
            match info.field_len() {
                0 => marker()?,
                1 => value.insert_boxed(unnamed(info.field_at(0).unwrap(), json, path.into())?),
                _ => {
                    for field in tuple(&mut info.iter(), json)? {
                        value.insert_boxed(field);
                    }
                }
            }
            Box::new(value)
        }
        TypeInfo::Tuple(info) => {
            let mut value = DynamicTuple::default();
            for field in tuple(&mut info.iter(), json)? {
                value.insert_boxed(field);
            }
            Box::new(value)
        }
        TypeInfo::List(_) | TypeInfo::Array(_) => {
            let (ty, type_path, len) = match info {
                TypeInfo::List(info) => (info.item_info(), info.item_ty().path(), None),
                TypeInfo::Array(info) => {
                    let len = Some(info.capacity());
                    (info.item_info(), info.item_ty().path(), len)
                }
                _ => unreachable!(),
            };
            let items = json.as_array().ok_or_else(|| expected("an array"))?;
            if let Some(len) = len.filter(|len| *len != items.len()) {
                return Err(expected(&format!("an array of {len}")));
            }
            let items = items
                .iter()
                .enumerate()
                .map(|(i, json)| item(ty, type_path, json, format!("{path}[{i}]")))
                .collect::<Result<Vec<_>, _>>()?;
            if len.is_some() {
                Box::new(DynamicArray::new(items.into()))
            } else {
                Box::new(items.into_iter().collect::<DynamicList>())
            }
        }
        TypeInfo::Map(map) => {
            let kind = registry.is_key(map.key_info()).then_some(MAP);
            let mut value = DynamicMap::default();
            for (i, entry) in entries(json, kind)
                .ok_or_else(|| expected("a map"))?
                .iter()
                .enumerate()
            {
                let path = format!("{path}[{i}]");
                let Some([key, of_key]) = entry.as_array().map(Vec::as_slice) else {
                    return Err(format!("{path}: {entry} is not a key and a value"));
                };
                let key = item(
                    map.key_info(),
                    map.key_ty().path(),
                    key,
                    format!("{path}[0]"),
                )?;
                let of_key = item(
                    map.value_info(),
                    map.value_ty().path(),
                    of_key,
                    format!("{path}[1]"),
                )?;
                can_be_key(&*key, map.key_ty().path(), &path)?;
                value.insert_boxed(key, of_key);
            }
            Box::new(value)
        }
        TypeInfo::Set(set) => {
            let ty = registry.info(set.value_ty().id());
            let kind = registry.is_key(ty).then_some(SET);
            let mut value = DynamicSet::default();
            for (i, json) in entries(json, kind)
                .ok_or_else(|| expected("a set"))?
                .iter()
                .enumerate()
            {
                let path = format!("{path}[{i}]");
                let key = item(ty, set.value_ty().path(), json, path.clone())?;
                can_be_key(&*key, set.value_ty().path(), &path)?;
                value.insert_boxed(key);
            }
            Box::new(value)
        }
        TypeInfo::Enum(variants) if is_option(info) => {
            if json.is_null() {
                Box::new(DynamicEnum::new("None", DynamicVariant::Unit))
            } else {
                let mut value = DynamicTuple::default();
                value.insert_boxed(unnamed(option_field(variants), json, path.into())?);
                Box::new(DynamicEnum::new("Some", value))
            }
        }
        TypeInfo::Enum(info) => {
            let plain = has_no_data(info);
            let name = if plain { Some(json) } else { json.get("kind") };
            let Some(name) = name.and_then(Value::as_str) else {
                return Err(expected(if plain {
                    "text"
                } else {
                    "an object with a kind"
                }));
            };
            let Some(variant) = info.iter().find(|v| camel_case(v.name()) == name) else {
                let names: Vec<_> = info.iter().map(|v| camel_case(v.name())).collect();
                return Err(format!(
                    "{path}: {name:?} is not one of {}",
                    names.join(", ")
                ));
            };
            let fields = match variant {
                VariantInfo::Unit(_) => DynamicVariant::Unit,
                VariantInfo::Struct(info) => {
                    let mut value = DynamicStruct::default();
                    for field in info.iter() {
                        value.insert_boxed(field.name(), named(field, json)?);
                    }
                    value.into()
                }
                VariantInfo::Tuple(info) => {
                    let json = json
                        .get("value")
                        .ok_or_else(|| format!("{path}.value: missing"))?;
                    let mut value = DynamicTuple::default();
                    if info.field_len() == 1 {
                        let field = info.field_at(0).unwrap();
                        value.insert_boxed(unnamed(field, json, format!("{path}.value"))?);
                    } else {
                        for field in tuple(&mut info.iter(), json)? {
                            value.insert_boxed(field);
                        }
                    }
                    value.into()
                }
            };
            Box::new(DynamicEnum::new(variant.name(), fields))
        }
        _ => return Err(no_type(path, info.type_path())),
    })
}

/// The items of a map or a set, see [`Writer::collection`].
fn entries<'j>(json: &'j Value, kind: Option<&str>) -> Option<&'j Vec<Value>> {
    match kind {
        Some(kind) => json.get(kind)?.as_array(),
        None => json.as_array(),
    }
}

/// Bevy panics on a key that it can't hash.
fn can_be_key(key: &dyn PartialReflect, type_path: &str, path: &str) -> Result<(), String> {
    if key.reflect_hash().is_some() && key.reflect_partial_eq(key) == Some(true) {
        Ok(())
    } else {
        Err(format!(
            "{path}: a key of type {type_path} can't be sent from TypeScript"
        ))
    }
}

fn scalar_from_json(info: &TypeInfo, json: &Value) -> Converted {
    let id = info.type_id();
    let marked = json.as_str().and_then(|text| text.strip_prefix(MARK));

    let text = || match (json.as_str(), marked) {
        (Some(_), Some(rest)) if rest.starts_with(MARK) => Ok(rest.to_owned()),
        (Some(text), None) => Ok(text.to_owned()),
        _ => Err(format!("{json} is not text")),
    };
    let float = || match (json, marked) {
        (Value::Number(n), _) => n.as_f64().ok_or_else(|| format!("{n} is not a number")),
        (_, Some("NaN")) => Ok(f64::NAN),
        (_, Some("Infinity")) => Ok(f64::INFINITY),
        (_, Some("-Infinity")) => Ok(f64::NEG_INFINITY),
        _ => Err(format!("{json} is not a number")),
    };
    macro_rules! read {
        ($($ty:ty => $read:expr),* $(,)?) => {
            $(if id == TypeId::of::<$ty>() {
                let value: Result<$ty, String> = $read;
                return Ok(Box::new(value?));
            })*
        };
    }
    macro_rules! whole {
        ($ty:ty) => {
            float().and_then(|n| {
                if n.fract() != 0.0 {
                    Err(format!("{n} is not a whole number"))
                } else if n < f64::from(<$ty>::MIN) || n > f64::from(<$ty>::MAX) {
                    Err(format!("{n} does not fit in a {}", stringify!($ty)))
                } else {
                    Ok(n as $ty)
                }
            })
        };
    }
    macro_rules! big {
        ($ty:ty) => {{
            let digits = marked.filter(|rest| {
                let digits = rest.strip_prefix('-').unwrap_or(rest);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            });
            match digits {
                None => Err(format!("{json} is not a bigint")),
                Some(digits) => digits
                    .parse::<$ty>()
                    .map_err(|_| format!("{digits} does not fit in a {}", stringify!($ty))),
            }
        }};
    }
    read! {
        bool => json.as_bool().ok_or_else(|| format!("{json} is not a boolean")),
        f64 => float(),
        f32 => float().map(|n| n as f32),
        u8 => whole!(u8),
        u16 => whole!(u16),
        u32 => whole!(u32),
        i8 => whole!(i8),
        i16 => whole!(i16),
        i32 => whole!(i32),
        u64 => big!(u64),
        i64 => big!(i64),
        usize => big!(usize),
        isize => big!(isize),
        u128 => big!(u128),
        i128 => big!(i128),
        Entity => big!(u64).and_then(|bits| {
            Entity::try_from_bits(bits).ok_or_else(|| format!("{bits} is not an entity"))
        }),
        String => text(),
        Cow<'static, str> => text().map(Cow::Owned),
        Name => text().map(Name::new),
        SmolStr => text().map(SmolStr::new),
        char => text().and_then(|text| {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(only), None) => Ok(only),
                _ => Err(format!("{text:?} is not one character")),
            }
        }),
    }
    Err(no_type_here(info))
}

/// A type that can be read but not sent, such as `&'static str`.
fn no_type_here(info: &TypeInfo) -> String {
    format!("{} can't be sent from TypeScript", info.type_path())
}

#[cfg(test)]
mod tests {
    use std::any::TypeId;
    use std::borrow::Cow;
    use std::collections::{BTreeMap, HashSet};

    use serde_json::json;

    use super::*;
    use crate::ecs::{ReactEcsAppExt, ReactValue};

    /// A weight, which can't be negative.
    #[derive(Reflect, Clone, Debug, PartialEq)]
    #[reflect(opaque)]
    struct Weight(f64);

    impl ReactValue for Weight {
        type As = f64;

        fn to_react(&self) -> f64 {
            self.0
        }

        fn from_react(n: f64) -> Result<Self, String> {
            if n.is_finite() && n >= 0.0 {
                Ok(Self(n))
            } else {
                Err(format!("{n} is not a weight"))
            }
        }
    }

    #[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Edge {
        Start,
        End,
    }

    #[derive(Reflect, Debug, PartialEq)]
    enum Fixing {
        None,
        Glued(f32),
        Pair(Edge, u8),
        Tied { with: Entity, rope_length: f64 },
    }

    #[derive(Reflect, Debug, PartialEq)]
    struct Marker;

    #[derive(Reflect, Debug, PartialEq)]
    struct Everything {
        weight: Weight,
        one_field: Newtype,
        two_fields: Two,
        tuple: (u8, String),
        marker: Marker,
        edge: Edge,
        fixings: Vec<Fixing>,
        some: Option<u32>,
        none: Option<u32>,
        entity: Entity,
        entities: Vec<Entity>,
        array: [i16; 3],
        small: (i8, u8, i16, u16, i32, u32),
        large: (u64, i64, usize, isize, u128, i128),
        single: f32,
        double: f64,
        infinities: [f64; 2],
        nan: f64,
        yes: bool,
        string: String,
        awkward: String,
        cow: Cow<'static, str>,
        letter: char,
        name: Name,
    }

    #[derive(Reflect, Debug, PartialEq)]
    struct Newtype(Weight);

    #[derive(Reflect, Debug, PartialEq)]
    struct Two(f64, bool);

    #[derive(Reflect, Debug, PartialEq)]
    struct ItemMove {
        item: Entity,
        start: Weight,
    }

    #[derive(Event, Reflect, Debug, PartialEq)]
    struct MoveItems(Vec<ItemMove>);

    #[derive(Reflect, Debug, PartialEq)]
    struct Counts {
        count: u32,
        small: u8,
    }

    fn registry() -> ReactTypeRegistry {
        let mut app = App::new();
        app.register_react_type::<Weight>();
        crate::plugin::register_builtin_bindings(&mut app);
        app.world_mut()
            .remove_resource::<ReactTypeRegistry>()
            .unwrap()
    }

    #[test]
    fn vectors_are_arrays() {
        let at = Transform::from_xyz(1.0, 2.5, -3.0);
        let json = write(&at);
        assert!(json.contains("[1.0,2.5,-3.0]"), "{json}");
        assert_eq!(read::<Transform>(&json).unwrap(), at);
        assert_eq!(read::<IVec2>("[4, -5]").unwrap(), IVec2::new(4, -5));
        assert!(read::<Vec3>("[1, 2]").is_err());
    }

    /// Past 2^53, where a JavaScript number is no longer exact.
    fn far_entity() -> Entity {
        let entity = Entity::from_bits((3 << 60) | 12_345);
        assert!(entity.to_bits() > 1 << 53);
        entity
    }

    fn write(value: &impl PartialReflect) -> String {
        to_json(value, &registry()).unwrap()
    }

    fn read<T: FromReflect + Typed>(json: &str) -> Result<T, String> {
        let json = serde_json::from_str(json).unwrap();
        let name = T::type_info().type_path_table().ident().unwrap_or("value");
        let value = from_json(T::type_info(), &json, &registry(), name)?;
        Ok(T::from_reflect(&*value).expect("the value has the type's shape"))
    }

    #[test]
    fn every_supported_shape_survives_a_round_trip() {
        let everything = Everything {
            weight: Weight(1.25),
            one_field: Newtype(Weight(0.1)),
            two_fields: Two(-0.5, false),
            tuple: (7, "x".into()),
            marker: Marker,
            edge: Edge::End,
            fixings: vec![
                Fixing::None,
                Fixing::Glued(0.1),
                Fixing::Pair(Edge::Start, 3),
                Fixing::Tied {
                    with: far_entity(),
                    rope_length: 1.0 / 3.0,
                },
            ],
            some: Some(u32::MAX),
            none: None,
            entity: far_entity(),
            entities: vec![far_entity(), Entity::from_bits(1)],
            array: [i16::MIN, 0, i16::MAX],
            small: (i8::MIN, u8::MAX, i16::MIN, u16::MAX, i32::MIN, u32::MAX),
            large: (
                u64::MAX,
                i64::MIN,
                usize::MAX,
                isize::MIN,
                u128::MAX,
                i128::MIN,
            ),
            single: 0.1,
            double: f64::MIN_POSITIVE,
            infinities: [f64::INFINITY, f64::NEG_INFINITY],
            nan: f64::NAN,
            yes: true,
            string: "\"quoted\"\n é 🗡".into(),
            awkward: "\u{1}5".into(),
            cow: "\u{1}\u{1}".into(),
            letter: '\u{1}',
            name: Name::new("Backpack"),
        };
        let back: Everything = read(&write(&everything)).unwrap();
        assert!(back.nan.is_nan());
        // NaN isn't equal to itself, so it is taken out of the comparison.
        let without_nan = |value: Everything| Everything { nan: 0.0, ..value };
        assert_eq!(without_nan(back), without_nan(everything));
    }

    #[test]
    fn names_are_as_typescript_writes_them() {
        let with = far_entity();
        let bits = with.to_bits();
        assert_eq!(
            write(&Fixing::Tied {
                with,
                rope_length: 0.25
            }),
            format!(r#"{{"kind":"tied","with":"\u0001{bits}","ropeLength":0.25}}"#)
        );
        assert_eq!(write(&Fixing::None), r#"{"kind":"none"}"#);
        assert_eq!(
            write(&Fixing::Glued(0.1)),
            r#"{"kind":"glued","value":0.1}"#
        );
        assert_eq!(
            write(&Fixing::Pair(Edge::End, 2)),
            r#"{"kind":"pair","value":["end",2]}"#
        );
        assert_eq!(write(&Edge::Start), r#""start""#);
        assert_eq!(write(&Marker), "true");
        assert_eq!(write(&Newtype(Weight(2.0))), "2.0");
        assert_eq!(write(&Two(1.5, true)), "[1.5,true]");
        assert_eq!(write(&f64::NAN), r#""\u0001NaN""#);
        assert_eq!(write(&String::from("\u{1}5")), r#""\u0001\u00015""#);
    }

    #[test]
    fn bad_values_are_refused_by_name() {
        let item = format!("\\u0001{}", far_entity().to_bits());
        let moves = |start: &str| {
            read::<MoveItems>(&format!(r#"[{{"item":"{item}"{start}}}]"#)).unwrap_err()
        };
        assert_eq!(
            moves(r#","start":-1"#),
            "MoveItems[0].start: -1 is not a weight"
        );
        assert_eq!(moves(""), "MoveItems[0].start: missing");
        assert_eq!(
            moves(r#","start":null"#),
            "MoveItems[0].start: null is not a number"
        );

        let counts = |json| read::<Counts>(json).unwrap_err();
        assert_eq!(
            counts(r#"{"count":3.5,"small":0}"#),
            "Counts.count: 3.5 is not a whole number"
        );
        assert_eq!(
            counts(r#"{"count":-1,"small":0}"#),
            "Counts.count: -1 does not fit in a u32"
        );
        assert_eq!(
            counts(r#"{"count":0,"small":300}"#),
            "Counts.small: 300 does not fit in a u8"
        );
        assert_eq!(
            read::<Edge>(r#""middle""#).unwrap_err(),
            "Edge: \"middle\" is not one of start, end"
        );
        assert_eq!(
            read::<Fixing>(r#"{"kind":"nailed"}"#).unwrap_err(),
            "Fixing: \"nailed\" is not one of none, glued, pair, tied"
        );
        assert_eq!(
            read::<Fixing>(r#"{"kind":"tied","with":5,"ropeLength":0}"#).unwrap_err(),
            "Fixing.with: 5 is not a bigint"
        );
        assert!(read::<Marker>("false").is_err());
        assert!(read::<[i16; 3]>("[1,2]").is_err());
    }

    #[derive(Reflect, Debug, PartialEq, Default)]
    struct Collections {
        prices: HashMap<String, u32>,
        owners: HashMap<Entity, Vec<Option<i64>>>,
        edges: HashSet<Edge>,
        sorted: BTreeMap<u32, bool>,
        empty: HashSet<Entity>,
        /// Its keys are objects in TypeScript, which a `Map` can't look up.
        places: HashMap<Place, f32>,
        visited: HashSet<Place>,
        nothing: HashSet<Place>,
    }

    #[derive(Reflect, Clone, Debug, PartialEq, Eq, Hash)]
    #[reflect(Hash, PartialEq)]
    enum Place {
        Town(u8),
    }

    fn collections() -> ReactTypeRegistry {
        let mut registry = registry();
        registry.learn::<Collections>();
        registry
    }

    #[test]
    fn maps_and_sets_cross_both_ways() {
        let entity = far_entity();
        let value = Collections {
            prices: [("sword".into(), 30), ("\u{1}map".into(), 5)].into(),
            owners: [(entity, vec![Some(i64::MIN), None])].into(),
            edges: [Edge::End, Edge::Start].into(),
            sorted: [(10, true), (9, false)].into(),
            ..default()
        };
        let json = to_json(&value, &collections()).unwrap();
        for part in [
            r#""prices":{"\u0001map":[["\u0001\u0001map",5],["sword",30]]}"#,
            r#""edges":{"\u0001set":["end","start"]}"#,
            r#""sorted":{"\u0001map":[[9,false],[10,true]]}"#,
            r#""empty":{"\u0001set":[]}"#,
            r#""places":[],"visited":[],"nothing":[]"#,
        ] {
            assert!(json.contains(part), "{part} in {json}");
        }
        let json = serde_json::from_str(&json).unwrap();
        let back = from_json(Collections::type_info(), &json, &collections(), "it").unwrap();
        assert_eq!(Collections::from_reflect(&*back).unwrap(), value);
    }

    #[test]
    fn keys_that_are_objects_cross_as_arrays() {
        let value = Collections {
            places: [(Place::Town(2), 0.5)].into(),
            visited: [Place::Town(2), Place::Town(1)].into(),
            ..default()
        };
        let json = to_json(&value, &collections()).unwrap();
        let town = |n| format!(r#"{{"kind":"town","value":{n}}}"#);
        let part = format!(
            r#""places":[[{},0.5]],"visited":[{},{}]"#,
            town(2),
            town(1),
            town(2)
        );
        assert!(json.contains(&part), "{part} in {json}");
        let json = serde_json::from_str(&json).unwrap();
        let back = from_json(Collections::type_info(), &json, &collections(), "it").unwrap();
        assert_eq!(Collections::from_reflect(&*back).unwrap(), value);
    }

    #[test]
    fn bevys_gamepad_crosses() {
        let mut registry = registry();
        registry.learn::<Gamepad>();
        let mut pad = Gamepad::default();
        pad.digital_mut().press(GamepadButton::South);
        pad.analog_mut().set(GamepadAxis::LeftStickX, 0.5);
        let json: Value = serde_json::from_str(&to_json(&pad, &registry).unwrap()).unwrap();
        let south = json!([{ "kind": "south" }]);
        assert_eq!(json["digital"]["pressed"], south);
        let axes = json["analog"]["axisData"].as_array().unwrap();
        let stick = json!({ "kind": "axis", "value": { "kind": "leftStickX" } });
        assert!(axes.contains(&json!([stick, 0.5])), "{axes:?}");
    }

    #[test]
    fn a_bad_map_is_refused_by_name() {
        let read = |json: &str| {
            let json = serde_json::from_str(json).unwrap();
            let info = <HashMap<String, u32>>::type_info();
            from_json(info, &json, &collections(), "Prices").unwrap_err()
        };
        assert_eq!(read("5"), "Prices: 5 is not a map");
        assert_eq!(
            read(r#"{"\u0001map":[["sword",-1]]}"#),
            "Prices[0][1]: -1 does not fit in a u32"
        );
        // A key that Bevy can't hash.
        #[derive(Reflect, PartialEq, Eq, Hash)]
        struct Id(u8);
        let info = <HashSet<Id>>::type_info();
        let mut registry = registry();
        registry.learn::<HashSet<Id>>();
        let json = serde_json::from_str(r#"{"\u0001set":[1]}"#).unwrap();
        let error = from_json(info, &json, &registry, "Ids").unwrap_err();
        assert!(
            error.starts_with("Ids[0]: ") && error.contains("key"),
            "{error}"
        );
    }

    #[test]
    fn whole_numbers_are_read_however_javascript_writes_them() {
        let counts: Counts = read(r#"{"count":4e2,"small":1.0}"#).unwrap();
        assert_eq!(
            counts,
            Counts {
                count: 400,
                small: 1
            }
        );
    }

    #[test]
    fn an_unsupported_field_is_named() {
        #[derive(Reflect, Clone)]
        #[reflect(opaque)]
        struct Mystery;
        #[derive(Reflect)]
        struct Broken {
            inner: Mystery,
        }
        let error = to_json(&Broken { inner: Mystery }, &registry()).unwrap_err();
        assert!(error.starts_with("Broken.inner: "), "{error}");
        assert!(error.ends_with("Mystery has no TypeScript type"), "{error}");
    }

    #[test]
    #[should_panic(expected = "MoveItems is already registered as an event")]
    fn a_type_cannot_be_registered_as_two_kinds() {
        use bevy::input::mouse::MouseWheel;
        let mut registry = ReactTypeRegistry::default();
        let info = MoveItems::type_info();
        assert_eq!(info.type_id(), TypeId::of::<MoveItems>());
        let nothing = |_: &mut World, _: Box<dyn PartialReflect>| Ok(());
        registry.add(info, Use::Event(nothing));
        registry.add(info, Use::Event(nothing));
        registry.add(
            info,
            Use::Message {
                write: nothing,
                inbox: Inbox::new::<MouseWheel>,
            },
        );
    }
}
