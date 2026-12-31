//! Direct access to the ECS from React: registered components and resources
//! are read straight from the [`World`], and registered events and messages
//! are sent by their own types.
//!
//! What TypeScript may use is chosen by registering it ([`ReactEcsAppExt`]).
//! Values cross as JSON made from Bevy's reflection (`value`).
//!
//! JS reads the world while Bevy waits, once a frame, so nothing changes while
//! a handler or a render runs. For how long is up to
//! [`ReactUiPlugin::frame_wait`](crate::ReactUiPlugin::frame_wait).

use bevy::prelude::*;
use bevy::reflect::{FromReflect, GetTypeRegistration, Typed};

mod color;
pub(crate) mod loan;
mod math;
mod prop;
mod queue;
mod rect;
pub(crate) mod types;
mod value;
mod watch;

#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub use crate::host::lend_world;
#[doc(hidden)]
pub use loan::Loan;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use loan::lend_world;
pub use prop::PropEntity;
use value::Use;
pub(crate) use value::{ReactTypeRegistry, short_name};

/// Triggered when events and messages that JS sent have been applied: once for
/// each batch, after its observers have run.
#[derive(Event, Debug, Clone, Copy)]
pub struct ReactEventsApplied;

/// A type that TypeScript sees as another, and that may refuse a value from
/// TypeScript. Register it with
/// [`register_react_type`](ReactEcsAppExt::register_react_type). `ReactUiPlugin`
/// registers Bevy's `Color`, a CSS color, and its vectors and `Quat`, which are
/// arrays.
pub trait ReactValue: Reflect + Typed + Sized {
    /// What TypeScript sees instead, such as `f64`.
    type As: FromReflect + Typed + GetTypeRegistration;

    /// The documentation of the type in TypeScript, if Rust's doesn't fit.
    const DOCS: Option<&'static str> = None;

    fn to_react(&self) -> Self::As;

    /// The error says what is wrong with the value (`-1 is not a weight`): the
    /// log puts where it was in front.
    fn from_react(value: Self::As) -> Result<Self, String>;
}

/// Lets TypeScript use components, resources, events and messages. They need
/// `#[derive(Reflect)]`, and nothing else.
///
/// Registering a type again does nothing. Registering it as something else
/// panics.
pub trait ReactEcsAppExt {
    /// Lets TypeScript read `C`.
    fn register_react_component<C: Component + Reflect + Typed + GetTypeRegistration>(
        &mut self,
    ) -> &mut Self;

    /// Lets TypeScript read `R`.
    fn register_react_resource<R: Resource + Reflect + Typed + GetTypeRegistration>(
        &mut self,
    ) -> &mut Self;

    /// Lets TypeScript trigger `E`, which may be an [`EntityEvent`].
    fn register_react_event<E>(&mut self) -> &mut Self
    where
        E: FromReflect + Typed + GetTypeRegistration + for<'a> Event<Trigger<'a>: Default>;

    /// Adds `M` to the app, and lets TypeScript write it and hear of it.
    fn register_react_message<M: Message + FromReflect + Typed + GetTypeRegistration>(
        &mut self,
    ) -> &mut Self;

    /// Lets TypeScript name `T`, which crosses as [`ReactValue::As`] wherever
    /// it is used.
    fn register_react_type<T: ReactValue>(&mut self) -> &mut Self;
}

impl ReactEcsAppExt for App {
    fn register_react_component<C: Component + Reflect + Typed + GetTypeRegistration>(
        &mut self,
    ) -> &mut Self {
        let id = self.world_mut().register_component::<C>();
        add::<C>(self, Use::Component(id, read::<C>))
    }

    fn register_react_resource<R: Resource + Reflect + Typed + GetTypeRegistration>(
        &mut self,
    ) -> &mut Self {
        let id = self.world_mut().register_component::<R>();
        add::<R>(self, Use::Resource(id, read::<R>))
    }

    fn register_react_event<E>(&mut self) -> &mut Self
    where
        E: FromReflect + Typed + GetTypeRegistration + for<'a> Event<Trigger<'a>: Default>,
    {
        let trigger = |world: &mut World, event: Box<dyn PartialReflect>| {
            world.trigger(take::<E>(event)?);
            Ok(())
        };
        add::<E>(self, Use::Event(trigger))
    }

    fn register_react_message<M: Message + FromReflect + Typed + GetTypeRegistration>(
        &mut self,
    ) -> &mut Self {
        self.add_message::<M>();
        let write = |world: &mut World, message: Box<dyn PartialReflect>| {
            world.write_message(take::<M>(message)?);
            Ok(())
        };
        let inbox = watch::Inbox::new::<M>;
        add::<M>(self, Use::Message { write, inbox })
    }

    fn register_react_type<T: ReactValue>(&mut self) -> &mut Self {
        self.world_mut()
            .get_resource_or_init::<ReactTypeRegistry>()
            .add_value::<T>();
        self
    }
}

fn add<T: Typed + GetTypeRegistration>(app: &mut App, used: Use) -> &mut App {
    let mut registry = app.world_mut().get_resource_or_init::<ReactTypeRegistry>();
    registry.learn::<T>();
    registry.add(T::type_info(), used);
    app
}

fn read<C: Component + Reflect>(entity: EntityRef<'_>) -> Option<&dyn PartialReflect> {
    entity.get::<C>().map(|value| value.as_partial_reflect())
}

fn take<T: FromReflect + Typed>(value: Box<dyn PartialReflect>) -> Result<T, String> {
    T::take_from_reflect(value).map_err(|_| {
        format!(
            "{} has a field that TypeScript can't give, and no default for it",
            T::type_path()
        )
    })
}
/// Registers the types that every app has, which the `bevy-react` package
/// exports. `ReactUiPlugin` does it; a headless `App` without it can too.
pub fn register_builtin_types(app: &mut App) {
    use crate::{keyboard, window};

    app.register_react_type::<Vec2>()
        .register_react_type::<Vec3>()
        .register_react_type::<Vec4>()
        .register_react_type::<IVec2>()
        .register_react_type::<IVec3>()
        .register_react_type::<IVec4>()
        .register_react_type::<UVec2>()
        .register_react_type::<UVec3>()
        .register_react_type::<UVec4>()
        .register_react_type::<Quat>()
        .register_react_type::<Color>()
        .init_resource::<window::UiSize>()
        .register_react_resource::<window::UiSize>()
        .register_react_message::<keyboard::KeyDown>()
        .register_react_message::<keyboard::KeyUp>();
}
