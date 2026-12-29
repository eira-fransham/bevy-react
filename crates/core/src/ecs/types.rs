//! TypeScript for the registered types, from their [`TypeInfo`]: a type and,
//! for what TypeScript uses by name, a descriptor.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use bevy::reflect::enums::VariantInfo;
use bevy::reflect::{NamedField, TypeInfo, UnnamedField};

use super::value::{Entry, ReactTypeRegistry, Scalar, camel_case, has_no_data, is_option};
use super::value::{no_type, option_field, short_name};

/// What goes into `bevy.ts`.
#[derive(Debug, PartialEq)]
pub(crate) struct EcsTypes {
    /// The functions that make descriptors.
    pub makers: BTreeSet<&'static str>,
    /// The types from the `bevy-react` package, `Entity` included.
    pub library: BTreeSet<&'static str>,
    pub body: String,
    /// The declared types' names and their paths in Rust.
    pub names: Names,
}

pub(crate) type Names = BTreeMap<&'static str, &'static str>;

/// Longer arrays are typed without their length.
const MAX_TUPLE: usize = 16;

/// Declares every registered type and the types inside them. `taken` are the
/// names that the file already uses, and `library` are the types that the
/// `bevy-react` package declares. The error lists everything that is wrong.
pub(crate) fn render(
    registry: &ReactTypeRegistry,
    library: &Names,
    taken: &BTreeSet<String>,
) -> Result<EcsTypes, Vec<String>> {
    let mut entries: Vec<&Entry> = registry.entries().collect();
    entries.sort_by_key(|entry| entry.info.type_path());

    let mut types = Types {
        registry,
        library,
        taken,
        declared: BTreeMap::new(),
        checked: HashSet::new(),
        errors: Vec::new(),
        imported: BTreeSet::new(),
        inside: Vec::new(),
    };
    let mut descriptors = BTreeMap::new();
    let mut makers = BTreeSet::new();
    let own = |info: &TypeInfo| library.get(short_name(info)) != Some(&info.type_path());
    for entry in entries.into_iter().filter(|entry| own(entry.info)) {
        let info = entry.info;
        types.named(info);
        let (name, maker) = (short_name(info), entry.used.name());
        makers.insert(maker);
        descriptors.insert(
            name,
            format!(
                "export const {name} = {maker}<{name}>({:?});\n",
                info.type_path()
            ),
        );
    }
    let mut values: Vec<_> = registry
        .values()
        .map(|value| value.info)
        .filter(|info| own(info))
        .collect();
    values.sort_by_key(|info| info.type_path());
    for info in values {
        types.named(info);
    }
    if !types.errors.is_empty() {
        types.errors.sort();
        types.errors.dedup();
        return Err(types.errors);
    }

    let mut body = String::new();
    let mut names = Names::new();
    for (name, (path, declaration)) in &types.declared {
        if types.imported.contains(name) {
            continue;
        }
        names.insert(name, path);
        body.push('\n');
        body.push_str(declaration);
        if let Some(descriptor) = descriptors.get(name) {
            body.push_str(descriptor);
        }
    }
    Ok(EcsTypes {
        makers,
        library: types.imported,
        body,
        names,
    })
}

struct Types<'a> {
    registry: &'a ReactTypeRegistry,
    library: &'a Names,
    taken: &'a BTreeSet<String>,
    /// By name: the type's path and its declaration.
    declared: BTreeMap<&'static str, (&'static str, String)>,
    checked: HashSet<&'static str>,
    errors: Vec<String>,
    /// Those that the package declares.
    imported: BTreeSet<&'static str>,
    /// The generic types that are being written.
    inside: Vec<&'static str>,
}

/// A TypeScript type expression.
struct Expression {
    text: String,
    /// Whether it needs parentheses before a `[]`.
    compound: bool,
}

impl Expression {
    fn simple(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            compound: false,
        }
    }

    fn compound(text: String) -> Self {
        Self {
            text,
            compound: true,
        }
    }
}

impl Types<'_> {
    /// Declares `info` under its own name, with what it contains.
    fn named(&mut self, info: &'static TypeInfo) -> Expression {
        let (name, path) = (short_name(info), info.type_path());
        if !self.checked.insert(path) {
            return Expression::simple(name);
        }
        if !info.generics().is_empty() {
            self.errors
                .push(format!("{path}: a generic type has no TypeScript name"));
            return Expression::simple(name);
        }
        if self.library.get(name) == Some(&path) {
            self.imported.insert(name);
        } else if self.taken.contains(name) {
            self.errors
                .push(format!("{path}: `bevy.ts` already has a type {name}"));
        }
        // In its place before what it contains, which may contain it again.
        if let Some((other, _)) = self.declared.insert(name, (path, String::new())) {
            let mut paths = [other, path];
            paths.sort();
            self.errors.push(format!(
                "{} and {} are both called {name}",
                paths[0], paths[1]
            ));
        }
        if self.imported.contains(name) {
            return Expression::simple(name);
        }
        let (shape, text) = match self.registry.value(info.type_id()) {
            Some(value) => {
                let shape = self.expression(Some(value.as_info), path, name);
                (shape.text, value.docs)
            }
            None => (self.shape(info, name), info.docs()),
        };
        let docs = docs(text, "");
        // An enum with data starts on its own line.
        let space = if shape.starts_with('\n') { "" } else { " " };
        let declaration = format!("{docs}export type {name} ={space}{shape};\n");
        self.declared.insert(name, (path, declaration));
        Expression::simple(name)
    }

    /// The type of a field or an item. `at` is where it is, for errors.
    fn expression(
        &mut self,
        info: Option<&'static TypeInfo>,
        type_path: &str,
        at: &str,
    ) -> Expression {
        let Some(info) = info else {
            self.errors.push(no_type(at, type_path));
            return Expression::simple("never");
        };
        if self.registry.value(info.type_id()).is_some() {
            return self.named(info);
        }
        if let Some(scalar) = Scalar::of(info.type_id()) {
            return Expression::simple(match scalar {
                Scalar::Bool => "boolean",
                Scalar::Number => "number",
                Scalar::BigInt => "bigint",
                Scalar::Text => "string",
                Scalar::Entity => {
                    self.imported.insert("Entity");
                    "Entity"
                }
            });
        }
        match info {
            TypeInfo::Enum(variants) if is_option(info) => {
                let field = option_field(variants);
                if field
                    .type_info()
                    .is_some_and(|inner| self.can_be_null(inner))
                {
                    self.errors.push(format!(
                        "{at}: {} can't tell its two kinds of `null` apart",
                        info.type_path()
                    ));
                }
                let inner = self.field(field, at).text;
                Expression::compound(format!("{inner} | null"))
            }
            TypeInfo::Struct(_) | TypeInfo::TupleStruct(_) | TypeInfo::Enum(_)
                if info.generics().is_empty() =>
            {
                self.named(info)
            }
            TypeInfo::Struct(_) | TypeInfo::TupleStruct(_) | TypeInfo::Enum(_) => {
                self.generic(info, at)
            }
            TypeInfo::Tuple(tuple) => self.tuple(tuple.iter(), at),
            TypeInfo::Map(map) => {
                let at = item_at(at);
                let key = self.expression(map.key_info(), map.key_ty().path(), &at);
                let value = self.expression(map.value_info(), map.value_ty().path(), &at);
                if self.registry.is_key(map.key_info()) {
                    Expression::simple(format!("ReadonlyMap<{}, {}>", key.text, value.text))
                } else {
                    array(tuple_of(&[key.text, value.text]))
                }
            }
            TypeInfo::Set(set) => {
                let info = self.registry.info(set.value_ty().id());
                let item = self.expression(info, set.value_ty().path(), &item_at(at));
                if self.registry.is_key(info) {
                    Expression::simple(format!("ReadonlySet<{}>", item.text))
                } else {
                    array(item)
                }
            }
            TypeInfo::List(list) => {
                let item = self.expression(list.item_info(), list.item_ty().path(), &item_at(at));
                array(item)
            }
            TypeInfo::Array(items) => {
                let item = self.expression(items.item_info(), items.item_ty().path(), &item_at(at));
                match items.capacity() {
                    len @ ..=MAX_TUPLE => tuple_of(&vec![item.text; len]),
                    _ => array(item),
                }
            }
            _ => {
                self.errors.push(no_type(at, info.type_path()));
                Expression::simple("never")
            }
        }
    }

    /// A generic type has no name in TypeScript, so it is written out.
    fn generic(&mut self, info: &'static TypeInfo, at: &str) -> Expression {
        let path = info.type_path();
        if self.inside.contains(&path) {
            self.errors.push(format!(
                "{at}: {path} contains itself, which a generic type can't in TypeScript"
            ));
            return Expression::simple("never");
        }
        self.inside.push(path);
        let text = self.shape(info, at);
        self.inside.pop();
        Expression {
            compound: !text.starts_with('{'),
            text,
        }
    }

    /// What a type with its own name stands for.
    fn shape(&mut self, info: &'static TypeInfo, name: &str) -> String {
        match info {
            _ if Scalar::of(info.type_id()).is_some() => {
                self.expression(Some(info), info.type_path(), name).text
            }
            TypeInfo::Struct(fields) if fields.field_len() == 0 => "true".into(),
            TypeInfo::Struct(fields) => self.object(None, fields.iter(), name, ""),
            TypeInfo::TupleStruct(fields) => match fields.field_len() {
                0 => "true".into(),
                1 => self.field(fields.field_at(0).unwrap(), name).text,
                _ => self.tuple(fields.iter(), name).text,
            },
            TypeInfo::Enum(variants) if has_no_data(variants) => {
                let names: Vec<_> = variants.iter().map(variant_name).collect();
                names.join(" | ")
            }
            TypeInfo::Enum(variants) => {
                let mut text = String::new();
                for variant in variants.iter() {
                    text.push_str("\n  ");
                    text.push_str(&docs(variant.docs(), "  "));
                    text.push_str("| ");
                    text.push_str(&self.variant(variant, name));
                }
                text
            }
            // `register_react_*` takes any reflected type.
            _ => self.expression(Some(info), info.type_path(), name).text,
        }
    }

    fn variant(&mut self, variant: &'static VariantInfo, name: &str) -> String {
        let kind = format!("readonly kind: {}", variant_name(variant));
        let at = format!("{name}.{}", camel_case(variant.name()));
        match variant {
            VariantInfo::Unit(_) => format!("{{ {kind} }}"),
            VariantInfo::Struct(fields) => {
                if fields
                    .iter()
                    .any(|field| camel_case(field.name()) == "kind")
                {
                    self.errors
                        .push(format!("{at}.kind: `kind` already names the variant"));
                }
                self.object(Some(kind), fields.iter(), &at, "    ")
            }
            VariantInfo::Tuple(fields) => {
                let value = match fields.field_len() {
                    1 => self.field(fields.field_at(0).unwrap(), &at),
                    _ => self.tuple(fields.iter(), &at),
                };
                format!("{{ {kind}; readonly value: {} }}", value.text)
            }
        }
    }

    /// On one line, unless a field has documentation.
    fn object<'f>(
        &mut self,
        kind: Option<String>,
        fields: impl Iterator<Item = &'f NamedField>,
        at: &str,
        indent: &str,
    ) -> String {
        let mut documented = false;
        let mut members: Vec<_> = kind.map(|kind| (String::new(), kind)).into_iter().collect();
        for field in fields {
            let name = camel_case(field.name());
            let ty = self
                .expression(
                    field.type_info(),
                    field.type_path(),
                    &format!("{at}.{name}"),
                )
                .text;
            documented |= field.docs().is_some();
            let inner = format!("{indent}  ");
            // A generic type inside may span lines.
            let ty = ty.replace('\n', &format!("\n{inner}"));
            members.push((docs(field.docs(), &inner), format!("readonly {name}: {ty}")));
        }
        if !documented {
            let members: Vec<_> = members.into_iter().map(|(_, member)| member).collect();
            return format!("{{ {} }}", members.join("; "));
        }
        let mut text = String::from("{\n");
        for (docs, member) in members {
            text.push_str(&format!("{indent}  {docs}{member};\n"));
        }
        text.push_str(&format!("{indent}}}"));
        text
    }

    fn field(&mut self, field: &UnnamedField, at: &str) -> Expression {
        self.expression(field.type_info(), field.type_path(), at)
    }

    fn tuple<'f>(
        &mut self,
        fields: impl Iterator<Item = &'f UnnamedField>,
        at: &str,
    ) -> Expression {
        let items: Vec<_> = fields
            .enumerate()
            .map(|(i, field)| self.field(field, &format!("{at}[{i}]")).text)
            .collect();
        tuple_of(&items)
    }

    /// Whether `null` is one of the type's own values.
    fn can_be_null(&self, info: &'static TypeInfo) -> bool {
        if let Some(value) = self.registry.value(info.type_id()) {
            return self.can_be_null(value.as_info);
        }
        match info {
            TypeInfo::TupleStruct(fields) if fields.field_len() == 1 => fields
                .field_at(0)
                .and_then(|field| field.type_info())
                .is_some_and(|inner| self.can_be_null(inner)),
            _ => is_option(info),
        }
    }
}

fn variant_name(variant: &VariantInfo) -> String {
    format!("{:?}", camel_case(variant.name()))
}

fn item_at(at: &str) -> String {
    format!("{at}[]")
}

fn array(item: Expression) -> Expression {
    Expression::compound(if item.compound {
        format!("readonly ({})[]", item.text)
    } else {
        format!("readonly {}[]", item.text)
    })
}

fn tuple_of(items: &[String]) -> Expression {
    Expression::compound(format!("readonly [{}]", items.join(", ")))
}

/// Rust's doc comment as TypeScript's, ready to go before what it is about.
fn docs(text: Option<&str>, indent: &str) -> String {
    let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) else {
        return String::new();
    };
    let text = text.replace("*/", "*\\/");
    let lines: Vec<_> = text.lines().map(str::trim).collect();
    if let [line] = lines[..] {
        return format!("/** {line} */\n{indent}");
    }
    let mut out = String::from("/**\n");
    for line in lines {
        out.push_str(format!("{indent} * {line}").trim_end());
        out.push('\n');
    }
    out.push_str(&format!("{indent} */\n{indent}"));
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use bevy::prelude::*;
    use bevy::reflect::{FromReflect, GetTypeRegistration, Typed};

    use super::*;
    use crate::ecs::{ReactEcsAppExt, ReactValue};

    /// A slot.
    #[derive(Reflect, Clone)]
    #[reflect(opaque)]
    struct Slot(f64);

    impl ReactValue for Slot {
        type As = f64;

        fn to_react(&self) -> f64 {
            self.0
        }

        fn from_react(n: f64) -> Result<Self, String> {
            Ok(Self(n))
        }
    }

    /// An item's extent.
    #[derive(Component, Reflect)]
    struct ItemSpan {
        start: Slot,
        end: Slot,
    }

    #[derive(Reflect)]
    enum Edge {
        Start,
        End,
    }

    #[derive(Reflect)]
    enum Fixing {
        None,
        Snapped(Edge),
        Tied { with: Entity, rope_length: f32 },
    }

    #[derive(Component, Reflect)]
    struct Items(Vec<Entity>);

    #[derive(Component, Reflect)]
    struct Equipped;

    #[derive(Resource, Reflect)]
    struct Paused(bool);

    /// Moves the ends of an item.
    ///
    /// Its fixings stay.
    #[derive(EntityEvent, Reflect)]
    struct Resize {
        entity: Entity,
        /// Which end moves.
        edge: Edge,
        note: Option<String>,
        fixings: Vec<Option<Fixing>>,
    }

    #[derive(Message, Reflect)]
    struct Counted {
        total: u64,
        pair: (f32, [u8; 2]),
        rows: Vec<Vec<bool>>,
    }

    fn rendered(register: impl FnOnce(&mut App)) -> Result<EcsTypes, Vec<String>> {
        let mut app = App::new();
        app.register_react_type::<Slot>();
        register(&mut app);
        let taken = BTreeSet::from(["ReactEvents".to_string()]);
        let library = Names::from([("Vec2", Vec2::type_path())]);
        render(
            app.world().resource::<ReactTypeRegistry>(),
            &library,
            &taken,
        )
    }

    #[test]
    fn declares_types_and_descriptors() {
        let types = rendered(|app| {
            app.register_react_component::<ItemSpan>()
                .register_react_component::<Items>()
                .register_react_component::<Equipped>()
                .register_react_resource::<Paused>()
                .register_react_event::<Resize>()
                .register_react_message::<Counted>();
        })
        .unwrap();
        assert_eq!(
            types.makers,
            BTreeSet::from(["component", "event", "message", "resource"])
        );
        assert_eq!(types.library, BTreeSet::from(["Entity"]));
        let expected = r#"
export type Counted = { readonly total: bigint; readonly pair: readonly [number, readonly [number, number]]; readonly rows: readonly (readonly boolean[])[] };
export const Counted = message<Counted>("bevy_react_core::ecs::types::tests::Counted");

export type Edge = "start" | "end";

export type Equipped = true;
export const Equipped = component<Equipped>("bevy_react_core::ecs::types::tests::Equipped");

export type Fixing =
  | { readonly kind: "none" }
  | { readonly kind: "snapped"; readonly value: Edge }
  | { readonly kind: "tied"; readonly with: Entity; readonly ropeLength: number };

/** An item's extent. */
export type ItemSpan = { readonly start: Slot; readonly end: Slot };
export const ItemSpan = component<ItemSpan>("bevy_react_core::ecs::types::tests::ItemSpan");

export type Items = readonly Entity[];
export const Items = component<Items>("bevy_react_core::ecs::types::tests::Items");

export type Paused = boolean;
export const Paused = resource<Paused>("bevy_react_core::ecs::types::tests::Paused");

/**
 * Moves the ends of an item.
 *
 * Its fixings stay.
 */
export type Resize = {
  readonly entity: Entity;
  /** Which end moves. */
  readonly edge: Edge;
  readonly note: string | null;
  readonly fixings: readonly (Fixing | null)[];
};
export const Resize = event<Resize>("bevy_react_core::ecs::types::tests::Resize");

/** A slot. */
export type Slot = number;
"#;
        assert_eq!(types.body, expected, "\n{}", types.body);
    }

    #[test]
    fn maps_and_sets_have_types() {
        #[derive(Reflect, PartialEq, Eq, Hash)]
        enum Suit {
            Hearts,
            Spades,
        }
        #[derive(Component, Reflect)]
        struct Deck {
            left: HashSet<Suit>,
            owners: HashMap<Entity, Vec<u64>>,
            optional: HashMap<Option<u8>, bool>,
            pairs: HashMap<(u8, u8), Suit>,
            cards: HashSet<(Suit, u8)>,
        }
        let types = rendered(|app| {
            app.register_react_component::<Deck>();
        })
        .unwrap();
        let expected = "export type Deck = { \
            readonly left: ReadonlySet<Suit>; \
            readonly owners: ReadonlyMap<Entity, readonly bigint[]>; \
            readonly optional: ReadonlyMap<number | null, boolean>; \
            readonly pairs: readonly (readonly [readonly [number, number], Suit])[]; \
            readonly cards: readonly (readonly [Suit, number])[] };";
        assert!(types.body.contains(expected), "{}", types.body);
    }

    #[test]
    fn a_generic_type_is_written_where_it_is_used() {
        #[derive(Reflect)]
        struct Range<T> {
            low: T,
            high: T,
        }
        #[derive(Component, Reflect)]
        struct Limits {
            speed: Range<f32>,
            names: Vec<Range<String>>,
        }
        let types = rendered(|app| {
            app.register_react_component::<Limits>()
                .register_react_component::<Gamepad>();
        })
        .unwrap();
        let expected = "export type Limits = { \
            readonly speed: { readonly low: number; readonly high: number }; \
            readonly names: readonly { readonly low: string; readonly high: string }[] };";
        assert!(types.body.contains(expected), "{}", types.body);
        let nested = "  readonly digital: {
    /** A collection";
        assert!(types.body.contains(nested), "{}", types.body);
    }

    #[test]
    fn a_generic_type_that_contains_itself_is_refused() {
        #[derive(Reflect)]
        #[reflect(no_field_bounds)]
        struct Tree<T: FromReflect + Typed + GetTypeRegistration> {
            value: T,
            branches: Vec<Tree<T>>,
        }
        #[derive(Component, Reflect)]
        struct Forest(Tree<u8>);
        let errors = rendered(|app| {
            app.register_react_component::<Forest>();
        })
        .unwrap_err();
        assert!(errors[0].contains("contains itself"), "{errors:?}");
    }

    #[test]
    fn output_does_not_depend_on_registration_order() {
        let one = rendered(|app| {
            app.register_react_component::<ItemSpan>()
                .register_react_event::<Resize>();
        });
        let other = rendered(|app| {
            app.register_react_event::<Resize>()
                .register_react_component::<ItemSpan>();
        });
        assert_eq!(one, other);
    }

    #[test]
    fn a_component_of_text_is_a_string() {
        let types = rendered(|app| {
            app.register_react_component::<Name>();
        })
        .unwrap();
        assert!(types.body.contains("export type Name = string;\n"));
    }

    #[test]
    fn a_registered_type_is_declared_without_a_use() {
        let types = rendered(|_| {}).unwrap();
        assert!(types.makers.is_empty() && types.library.is_empty());
        assert_eq!(types.body, "\n/** A slot. */\nexport type Slot = number;\n");
    }

    #[test]
    fn a_library_type_is_imported() {
        #[derive(Component, Reflect)]
        struct Velocity(Vec2);

        let types = rendered(|app| {
            app.register_react_type::<Vec2>()
                .register_react_component::<Velocity>();
        })
        .unwrap();
        assert_eq!(types.library, BTreeSet::from(["Vec2"]));
        assert!(types.body.contains("type Velocity = Vec2;"));
        assert!(!types.body.contains("type Vec2"), "{}", types.body);
        assert!(!types.names.contains_key("Vec2"));

        #[derive(Component, Reflect)]
        #[type_path = "mine"]
        #[type_name = "Vec2"]
        struct OwnVec2(Velocity);
        let errors = rendered(|app| {
            app.register_react_type::<Vec2>()
                .register_react_component::<OwnVec2>();
        })
        .unwrap_err();
        assert!(errors[0].contains("both called Vec2"), "{errors:?}");
    }

    mod other {
        use bevy::prelude::*;

        #[derive(Component, Reflect)]
        pub struct Equipped(pub f32);
    }

    #[test]
    fn all_problems_are_reported_together() {
        #[derive(Component, Reflect)]
        struct Picture {
            image: Handle<Image>,
        }
        #[derive(Component, Reflect)]
        struct Holder<T: Reflect + TypePath>(T);
        #[derive(Resource, Reflect)]
        struct ReactEvents(bool);
        #[derive(Component, Reflect)]
        struct Twice(Option<Option<u8>>);
        #[derive(Component, Reflect)]
        enum Kinds {
            One { kind: u8 },
        }

        let errors = rendered(|app| {
            app.register_react_component::<Picture>()
                .register_react_component::<Holder<u8>>()
                .register_react_resource::<ReactEvents>()
                .register_react_component::<Twice>()
                .register_react_component::<Kinds>()
                .register_react_component::<Equipped>()
                .register_react_component::<other::Equipped>();
        })
        .unwrap_err();
        let has = |parts: &[&str]| {
            assert!(
                errors.iter().any(|e| parts.iter().all(|p| e.contains(p))),
                "{parts:?} in {errors:#?}"
            );
        };
        has(&["Picture.image.strong: ", "has no TypeScript type"]);
        has(&["Picture.image.uuid: ", "has no TypeScript type"]);
        has(&["Holder<u8>: a generic type"]);
        has(&["`bevy.ts` already has a type ReactEvents"]);
        has(&["Twice: ", "`null`"]);
        has(&["Kinds.one.kind: "]);
        has(&["tests::Equipped", "other::Equipped", "both called Equipped"]);
        assert_eq!(errors.len(), 7, "{errors:#?}");
    }
}
