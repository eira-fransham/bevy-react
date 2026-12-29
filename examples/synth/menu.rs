//! Where the Add menu is open. Bevy knows it so that the keys which pan the
//! view step aside while the menu takes typing, and so that it can open at
//! the pointer without the UI tracking it.

use bevy::picking::pointer::{PointerId, PointerLocation};
use bevy::prelude::*;
use bevy_react::ReactEcsAppExt;

use crate::graph::Pulled;
use crate::wires::WirePointer;

/// The menu's corner in the window (logical px) while it is open. A wire
/// that was dropped there plugs into the module that is picked.
#[derive(Resource, Reflect, Clone, Copy, Default, PartialEq, Debug)]
pub struct MenuAt(pub Option<Vec2>);

/// Open the menu there, or else at the pointer.
#[derive(Event, Reflect, Clone, Debug)]
pub struct OpenAddMenu(pub Option<Vec2>);

/// Close the menu, and let go of the wire that waits for it.
#[derive(Event, Reflect, Clone, Debug)]
pub struct CloseAddMenu;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.init_resource::<MenuAt>()
            .add_observer(open)
            .add_observer(close);
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_resource::<MenuAt>()
        .register_react_event::<OpenAddMenu>()
        .register_react_event::<CloseAddMenu>();
}

fn open(
    open: On<OpenAddMenu>,
    pointers: Query<(&PointerId, &PointerLocation)>,
    which: Res<WirePointer>,
    mut menu: ResMut<MenuAt>,
) {
    let pointer = || {
        let (_, at) = pointers.iter().find(|(id, _)| **id == which.0)?;
        Some(at.location.as_ref()?.position)
    };
    let at = open.0.or_else(pointer);
    menu.0 = Some(at.unwrap_or(Vec2::new(400.0, 300.0)));
}

fn close(_: On<CloseAddMenu>, mut menu: ResMut<MenuAt>, mut pulled: ResMut<Pulled>) {
    menu.set_if_neq(MenuAt(None));
    pulled.set_if_neq(Pulled(None));
}
