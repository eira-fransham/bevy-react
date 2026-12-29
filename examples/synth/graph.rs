//! The patch: every module and every wire is an entity. The UI reads their
//! components and triggers the events below; the synth (`synth/`) plays the
//! patch and `wires/` draws it.

use std::collections::HashMap;
use std::time::Duration;

use bevy::prelude::*;
use bevy_react::ReactEcsAppExt;

/// What a module is, with its knobs (0 to 1 unless they pick from a list).
#[derive(Component, Reflect, Clone, Copy, PartialEq, Debug)]
#[require(Place, Stack)]
pub enum Module {
    Clock {
        div: u32,
        swing: f32,
    },
    /// Bit `i` of the mask is on when step `i` sounds.
    Sequencer {
        steps: [f32; 8],
        mask: u32,
    },
    /// A bar per lane, bit `i` the `i`-th sixteenth.
    Beat {
        lanes: [u32; 4],
    },
    Oscillator {
        wave: u32,
        tune: f32,
        level: f32,
        detune: f32,
    },
    Noise {
        color: u32,
        level: f32,
    },
    Lfo {
        shape: u32,
        rate: f32,
        depth: f32,
    },
    Drum {
        voice: u32,
        tune: f32,
        decay: f32,
        level: f32,
    },
    Envelope {
        attack: f32,
        decay: f32,
        sustain: f32,
        release: f32,
    },
    Filter {
        mode: u32,
        cutoff: f32,
        res: f32,
        sweep: f32,
    },
    Vca {
        gain: f32,
        curve: u32,
    },
    Glide {
        time: f32,
    },
    Mixer {
        levels: [f32; 4],
    },
    Delay {
        time: f32,
        feedback: f32,
        mix: f32,
        sync: bool,
    },
    Reverb {
        size: f32,
        damp: f32,
        mix: f32,
    },
    Output {
        volume: f32,
    },
}

/// A card's top-left corner, in logical px at zoom 1.
#[derive(Component, Reflect, Clone, Copy, Default, PartialEq, Debug)]
pub struct Place(pub Vec2);

/// The stacking order: the last card pressed is on top.
#[derive(Component, Reflect, Clone, Copy, Default, PartialEq, Debug)]
pub struct Stack(pub i32);

/// How long a card waits before it pops in, ms.
#[derive(Component, Reflect, Clone, Copy, Debug)]
pub struct Entrance(pub f32);

#[derive(Component, Reflect, Clone, Copy, Debug)]
pub struct Selected;

/// Deleted, and shrinking away until the UI triggers [`Gone`].
#[derive(Component, Reflect, Clone, Copy, Debug)]
pub struct Leaving;

/// What a wire carries.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signal {
    Audio,
    Cv,
    Gate,
}

/// One of a module's sockets.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Socket {
    pub module: Entity,
    /// Whether it is an output.
    pub output: bool,
    pub port: u32,
}

/// A wire, from an output to an input.
#[derive(Component, Reflect, Clone, Copy, PartialEq, Debug)]
pub struct Wire {
    pub from: Socket,
    pub to: Socket,
    pub signal: Signal,
}

/// The wire being pulled out of a socket.
#[derive(Reflect, Clone, Copy, PartialEq, Debug)]
pub struct Pull {
    pub from: Socket,
    /// The socket the free end snapped to.
    pub to: Option<Socket>,
    /// Where the free end rests, while a menu picks what to connect it to.
    /// It follows the pointer otherwise.
    pub at: Option<Vec2>,
    pub signal: Signal,
}

#[derive(Resource, Reflect, Clone, Copy, Default, PartialEq, Debug)]
pub struct Pulled(pub Option<Pull>);

#[derive(Resource, Reflect, Clone, Copy, PartialEq, Debug)]
pub struct Transport {
    pub playing: bool,
    pub bpm: f32,
}

/// A module to spawn.
#[derive(Reflect, Clone, Debug)]
pub struct NewModule {
    pub name: String,
    pub module: Module,
    pub at: Vec2,
    pub entrance: f32,
}

/// A wire between modules of the same [`Load`], by index.
#[derive(Reflect, Clone, Copy, Debug)]
pub struct NewWire {
    pub from: (u32, u32),
    pub to: (u32, u32),
    pub signal: Signal,
}

/// Spawn a preset. Its wires are plugged in once the cards are there.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Load {
    pub modules: Vec<NewModule>,
    pub wires: Vec<NewWire>,
}

/// Add a module and select it. `plug` is a wire to it from a socket that is
/// already there: that socket, and the new module's port.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Add {
    pub module: Module,
    pub at: Vec2,
    pub plug: Option<(Socket, u32, Signal)>,
}

#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct Turn {
    pub entity: Entity,
    pub module: Module,
}

#[derive(Event, Reflect, Clone, Debug)]
pub struct Move(pub Vec<(Entity, Vec2)>);

#[derive(Event, Reflect, Clone, Debug)]
pub struct Select(pub Vec<Entity>);

/// Put these on top, the last one highest.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Raise(pub Vec<Entity>);

#[derive(Event, Reflect, Clone, Debug)]
pub struct Delete(pub Vec<Entity>);

/// A deleted card has finished shrinking.
#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct Gone(pub Entity);

/// Copy the selection, with the wires inside it, and select the copies.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Duplicate;

/// Wire two sockets, given in either order.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Plug {
    pub a: Socket,
    pub b: Socket,
    pub signal: Signal,
}

#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct Unplug(pub Entity);

#[derive(Event, Reflect, Clone, Debug)]
pub struct SetPulled(pub Option<Pull>);

#[derive(Event, Reflect, Clone, Debug)]
pub struct SetTransport {
    pub playing: bool,
    pub bpm: f32,
}

/// When a preset's wires go in after its modules.
const WIRE_DELAY: Duration = Duration::from_millis(520);

/// The wires of the preset that was just loaded.
#[derive(Resource, Default)]
struct Unwired {
    timer: Timer,
    wires: Vec<Wire>,
}

pub struct GraphPlugin;

impl Plugin for GraphPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.init_resource::<Pulled>()
            .init_resource::<Unwired>()
            .insert_resource(Transport {
                playing: true,
                bpm: 112.0,
            })
            .add_systems(Update, wire_up)
            .add_observer(load)
            .add_observer(add)
            .add_observer(turn)
            .add_observer(move_to)
            .add_observer(select)
            .add_observer(raise)
            .add_observer(delete)
            .add_observer(gone)
            .add_observer(duplicate)
            .add_observer(plug)
            .add_observer(unplug)
            .add_observer(set_pulled)
            .add_observer(set_transport);
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_component::<Name>()
        .register_react_component::<Module>()
        .register_react_component::<Place>()
        .register_react_component::<Stack>()
        .register_react_component::<Entrance>()
        .register_react_component::<Selected>()
        .register_react_component::<Leaving>()
        .register_react_component::<Wire>()
        .register_react_resource::<Pulled>()
        .register_react_resource::<Transport>()
        .register_react_event::<Load>()
        .register_react_event::<Add>()
        .register_react_event::<Turn>()
        .register_react_event::<Move>()
        .register_react_event::<Select>()
        .register_react_event::<Raise>()
        .register_react_event::<Delete>()
        .register_react_event::<Gone>()
        .register_react_event::<Duplicate>()
        .register_react_event::<Plug>()
        .register_react_event::<Unplug>()
        .register_react_event::<SetPulled>()
        .register_react_event::<SetTransport>();
}

fn load(load: On<Load>, mut unwired: ResMut<Unwired>, mut commands: Commands) {
    let modules: Vec<Entity> = load
        .modules
        .iter()
        .enumerate()
        .map(|(i, new)| {
            commands
                .spawn((
                    Name::new(new.name.clone()),
                    new.module,
                    Place(new.at),
                    Stack(i as i32),
                    Entrance(new.entrance),
                ))
                .id()
        })
        .collect();
    let socket = |(module, port): (u32, u32), output| {
        let module = *modules.get(module as usize)?;
        Some(Socket {
            module,
            output,
            port,
        })
    };
    *unwired = Unwired {
        timer: Timer::new(WIRE_DELAY, TimerMode::Once),
        wires: load
            .wires
            .iter()
            .filter_map(|wire| {
                Some(Wire {
                    from: socket(wire.from, true)?,
                    to: socket(wire.to, false)?,
                    signal: wire.signal,
                })
            })
            .collect(),
    };
}

/// Plug in a preset's wires, but for those whose modules were deleted
/// meanwhile.
fn wire_up(
    time: Res<Time>,
    mut unwired: ResMut<Unwired>,
    modules: Query<(), (With<Module>, Without<Leaving>)>,
    mut commands: Commands,
) {
    if unwired.wires.is_empty() || !unwired.timer.tick(time.delta()).just_finished() {
        return;
    }
    for wire in std::mem::take(&mut unwired.wires) {
        if modules.contains(wire.from.module) && modules.contains(wire.to.module) {
            commands.spawn(wire);
        }
    }
}

fn top(stacks: &Query<&mut Stack>) -> i32 {
    stacks.iter().map(|stack| stack.0).max().unwrap_or(0)
}

fn add(
    add: On<Add>,
    stacks: Query<&mut Stack>,
    selected: Query<Entity, With<Selected>>,
    mut commands: Commands,
) {
    for entity in &selected {
        commands.entity(entity).remove::<Selected>();
    }
    let module = commands
        .spawn((
            add.module,
            Place(add.at.round()),
            Stack(top(&stacks) + 1),
            Selected,
        ))
        .id();
    if let Some((a, port, signal)) = add.plug {
        let b = Socket {
            module,
            output: !a.output,
            port,
        };
        commands.trigger(Plug { a, b, signal });
    }
}

fn turn(turn: On<Turn>, mut modules: Query<&mut Module>) {
    if let Ok(mut module) = modules.get_mut(turn.entity) {
        module.set_if_neq(turn.module);
    }
}

fn move_to(moved: On<Move>, mut places: Query<&mut Place>) {
    for &(entity, at) in &moved.0 {
        if let Ok(mut place) = places.get_mut(entity) {
            place.set_if_neq(Place(at));
        }
    }
}

fn select(
    select: On<Select>,
    selected: Query<Entity, With<Selected>>,
    modules: Query<(), (With<Module>, Without<Leaving>)>,
    mut commands: Commands,
) {
    for entity in selected.iter().filter(|entity| !select.0.contains(entity)) {
        commands.entity(entity).remove::<Selected>();
    }
    for &entity in &select.0 {
        if modules.contains(entity) && !selected.contains(entity) {
            commands.entity(entity).insert(Selected);
        }
    }
}

fn raise(raise: On<Raise>, mut stacks: Query<&mut Stack>) {
    let top = top(&stacks);
    for (&entity, above) in raise.0.iter().zip(1..) {
        if let Ok(mut stack) = stacks.get_mut(entity) {
            stack.0 = top + above;
        }
    }
}

fn delete(
    delete: On<Delete>,
    modules: Query<(), With<Module>>,
    wires: Query<(Entity, &Wire)>,
    mut commands: Commands,
) {
    for &entity in delete.0.iter().filter(|entity| modules.contains(**entity)) {
        commands.entity(entity).remove::<Selected>().insert(Leaving);
    }
    for (entity, wire) in &wires {
        if delete.0.contains(&wire.from.module) || delete.0.contains(&wire.to.module) {
            commands.entity(entity).despawn();
        }
    }
}

fn gone(gone: On<Gone>, leaving: Query<(), With<Leaving>>, mut commands: Commands) {
    if leaving.contains(gone.0) {
        commands.entity(gone.0).despawn();
    }
}

fn duplicate(
    _: On<Duplicate>,
    selected: Query<(Entity, &Module, &Place), With<Selected>>,
    stacks: Query<&mut Stack>,
    wires: Query<&Wire>,
    mut commands: Commands,
) {
    let top = top(&stacks);
    let mut copies = HashMap::new();
    for ((entity, module, place), above) in selected.iter().zip(1..) {
        commands.entity(entity).remove::<Selected>();
        let copy = commands.spawn((
            *module,
            Place(place.0 + Vec2::splat(32.0)),
            Stack(top + above),
            Selected,
        ));
        copies.insert(entity, copy.id());
    }
    let copy = |socket: Socket| {
        let module = *copies.get(&socket.module)?;
        Some(Socket { module, ..socket })
    };
    for wire in &wires {
        if let (Some(from), Some(to)) = (copy(wire.from), copy(wire.to)) {
            commands.spawn(Wire { from, to, ..*wire });
        }
    }
}

fn plug(plug: On<Plug>, wires: Query<(Entity, &Wire)>, mut commands: Commands) {
    let (from, to) = match (plug.a.output, plug.b.output) {
        (true, false) => (plug.a, plug.b),
        (false, true) => (plug.b, plug.a),
        _ => return,
    };
    // An input takes one wire: the new one replaces it.
    for (entity, _) in wires.iter().filter(|(_, wire)| wire.to == to) {
        commands.entity(entity).despawn();
    }
    commands.spawn(Wire {
        from,
        to,
        signal: plug.signal,
    });
}

fn unplug(unplug: On<Unplug>, wires: Query<(), With<Wire>>, mut commands: Commands) {
    if wires.contains(unplug.0) {
        commands.entity(unplug.0).despawn();
    }
}

fn set_pulled(set: On<SetPulled>, mut pulled: ResMut<Pulled>) {
    pulled.set_if_neq(Pulled(set.0));
}

fn set_transport(set: On<SetTransport>, mut transport: ResMut<Transport>) {
    transport.set_if_neq(Transport {
        playing: set.playing,
        bpm: set.bpm,
    });
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bevy::time::TimeUpdateStrategy;

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, GraphPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )));
        app.update();
        app
    }

    fn glide(app: &mut App) -> Entity {
        app.world_mut().spawn(Module::Glide { time: 0.3 }).id()
    }

    fn socket(module: Entity, output: bool) -> Socket {
        Socket {
            module,
            output,
            port: 0,
        }
    }

    fn plug(app: &mut App, from: Entity, to: Entity) {
        app.world_mut().trigger(Plug {
            a: socket(to, false),
            b: socket(from, true),
            signal: Signal::Cv,
        });
        app.world_mut().flush();
    }

    /// The modules that each wire is between.
    fn wires(app: &mut App) -> Vec<(Entity, Entity)> {
        let mut wires = app.world_mut().query::<&Wire>();
        wires
            .iter(app.world())
            .map(|wire| (wire.from.module, wire.to.module))
            .collect()
    }

    #[test]
    fn an_input_takes_one_wire() {
        let mut app = app();
        let [a, b, c] = [(); 3].map(|()| glide(&mut app));
        plug(&mut app, a, c);
        plug(&mut app, b, c);
        assert_eq!(wires(&mut app), [(b, c)]);
    }

    #[test]
    fn a_deleted_module_takes_its_wires_and_stays_until_it_is_gone() {
        let mut app = app();
        let [a, b, c] = [(); 3].map(|()| glide(&mut app));
        plug(&mut app, a, b);
        plug(&mut app, a, c);
        app.world_mut().trigger(Delete(vec![b]));
        app.world_mut().flush();
        assert_eq!(wires(&mut app), [(a, c)]);
        assert!(app.world().entity(b).contains::<Leaving>());

        app.world_mut().trigger(Gone(b));
        app.world_mut().flush();
        assert!(app.world().get_entity(b).is_err());
    }

    #[test]
    fn copies_keep_the_wires_between_them() {
        let mut app = app();
        let [a, b, c] = [(); 3].map(|()| glide(&mut app));
        plug(&mut app, a, b);
        plug(&mut app, b, c);
        app.world_mut().trigger(Select(vec![a, b]));
        app.world_mut().flush();
        app.world_mut().trigger(Duplicate);
        app.world_mut().flush();

        let mut selected = app.world_mut().query_filtered::<Entity, With<Selected>>();
        let copies: HashSet<_> = selected.iter(app.world()).collect();
        assert_eq!(copies.len(), 2);
        assert!(copies.is_disjoint(&[a, b, c].into()));
        let wires = wires(&mut app);
        assert_eq!(wires.len(), 3);
        assert!(
            wires
                .iter()
                .any(|(x, y)| copies.contains(x) && copies.contains(y))
        );
    }

    #[test]
    fn a_preset_is_wired_up_after_its_modules_appear() {
        let mut app = app();
        let new = |name: &str| NewModule {
            name: name.into(),
            module: Module::Glide { time: 0.3 },
            at: Vec2::ZERO,
            entrance: 0.0,
        };
        app.world_mut().trigger(Load {
            modules: vec![new("a"), new("b")],
            wires: vec![NewWire {
                from: (0, 0),
                to: (1, 0),
                signal: Signal::Cv,
            }],
        });
        app.update();
        assert_eq!(wires(&mut app), []);
        for _ in 0..6 {
            app.update();
        }
        assert_eq!(wires(&mut app).len(), 1);
    }
}
