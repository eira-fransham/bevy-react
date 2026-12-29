//! Copy-to-clipboard for the docs UI: the "Copy" button on every code snippet
//! triggers [`CopyToClipboard`], which writes the text into the system
//! clipboard via Bevy's own [`Clipboard`] resource (the `system_clipboard`
//! feature is enabled workspace-wide, so `ClipboardPlugin` is already part of
//! `DefaultPlugins`).

use bevy::clipboard::Clipboard;
use bevy::prelude::*;
use bevy_react::prelude::*;

/// Puts text on the system clipboard.
#[derive(Event, Reflect)]
struct CopyToClipboard(String);

/// Register the clipboard event (shared by the live app and the
/// `--export-bindings` exporter).
pub fn register_bindings(app: &mut App) {
    app.register_react_event::<CopyToClipboard>()
        .add_observer(copy);
}

fn copy(copy: On<CopyToClipboard>, mut clipboard: ResMut<Clipboard>) {
    if let Err(err) = clipboard.set_text(copy.0.clone()) {
        warn!("copying failed: {err}");
    }
}
