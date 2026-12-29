//! Which page the gallery shows.

use bevy::prelude::*;
use bevy_react::prelude::*;

/// The open page, by its label in the nav (`ui/src/demos.ts`). `None` until one
/// is opened: the UI then shows the one in the URL, or else the first.
#[derive(Resource, Reflect, Default, PartialEq)]
pub struct Page(pub Option<String>);

/// Opens the page with this label.
#[derive(Event, Reflect)]
struct OpenPage(String);

/// Register the page and its event (shared by the live app and the
/// `--export-bindings` exporter).
pub fn register_bindings(app: &mut App) {
    app.init_resource::<Page>()
        .register_react_resource::<Page>()
        .register_react_event::<OpenPage>()
        .add_observer(|open: On<OpenPage>, mut page: ResMut<Page>| {
            page.set_if_neq(Page(Some(open.0.clone())));
        });
}
