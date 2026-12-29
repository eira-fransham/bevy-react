//! The game: the suit, the weapons, the pack and the story, as resources
//! and entities. The holograms (`ui/src/holos/`) read them and trigger the
//! events below; the keys (`player/`) and the holograms' buttons go through
//! the same verbs, the methods of [`Game`]. A verb changes the game and
//! plays its part in the world or, refused, buzzes and glitches the hologram
//! that refused it.

pub mod bench;
pub mod items;
pub mod story;

use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::time::common_conditions::on_timer;
use bevy_react::ReactEcsAppExt;

use crate::engineer::{SuitHeal, SuitHit, SuitStasis};
use crate::holo::{GlitchHolo, Surface};
use crate::layout::Destination;
use crate::locator::ShowLocator;
use crate::player::MenuUp;
use crate::sound::{Cue, Play};
use crate::weapons::{Fire, Reload};
use bench::{Circuit, Gear, WEAPONS};
use items::{Catalog, Item, ItemKind, Pack};
use story::{LoadGame, Log, Objective, ReadLog, Save, SaveGame};

#[derive(Resource, Reflect, Clone, PartialEq, Debug)]
pub struct Suit {
    /// 0..1, the spine's segments.
    pub health: f32,
    /// The stasis module's charge, 0..1.
    pub stasis: f32,
    /// The room has no air.
    pub vacuum: bool,
    /// Seconds of air left, and what full tanks hold.
    pub air: f32,
    pub tanks: f32,
}

impl Default for Suit {
    fn default() -> Self {
        Self {
            health: 0.7,
            stasis: 0.75,
            vacuum: false,
            air: 60.0,
            tanks: 60.0,
        }
    }
}

/// A weapon's ammunition. The weapons he hasn't bought are there too.
#[derive(Component, Reflect, Clone, PartialEq, Debug)]
pub struct Gun {
    /// What the store sells it as.
    pub item: Item,
    pub owned: bool,
    /// Rounds in the clip, and how many it holds.
    pub rounds: u32,
    pub size: u32,
    /// Rounds in the pack.
    pub spare: u32,
}

/// The weapon in his hands.
#[derive(Resource, Reflect, Clone, Copy, PartialEq, Debug)]
pub struct InHand(pub Entity);

/// Where the locator line leads.
#[derive(Resource, Reflect, Clone, Copy, PartialEq, Debug)]
pub struct Locator(pub Destination);

/// He bought something: the first objective.
#[derive(Resource, Clone, Copy, Default)]
pub struct Bought(bool);

/// Use what is in a slot of the pack.
#[derive(Event, Reflect, Clone, Debug)]
pub struct UseSlot(pub u32);

#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct Equip(pub Entity);

#[derive(Event, Reflect, Clone, Debug)]
pub struct Buy(pub Item);

/// Sell one of what is in a slot.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Sell(pub u32);

/// Put a slot in the safe.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Stow(pub u32);

/// Take a stack back out of the safe.
#[derive(Event, Reflect, Clone, Debug)]
pub struct Retrieve(pub u32);

/// Power a node of a circuit with a power cell.
#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct Install {
    pub entity: Entity,
    pub node: u32,
}

/// One hit's damage before armor.
const HIT: f32 = 0.15;
const STASIS_COST: f32 = 0.25;
/// Health lost per second with the tanks empty.
const SUFFOCATE: f32 = 0.05;
/// The air counts down in steps of this.
const BREATH: Duration = Duration::from_millis(250);
/// The suit beeps this often once the tanks hold less than this (seconds).
const BEEP: f32 = 1.8;
const LOW_AIR: f32 = 15.0;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        let world = app.world_mut();
        let [cutter, ..] = WEAPONS.map(|gear| {
            let (name, item, rounds) = match gear {
                Gear::Pulse => ("Pulse Driver", Item::PulseDriver, 25),
                Gear::Rail => ("Rail Spike", Item::RailSpike, 4),
                _ => ("Arc Cutter", Item::ArcCutter, 7),
            };
            let gun = Gun {
                item,
                owned: gear == Gear::Cutter,
                rounds,
                size: 0,
                spare: 0,
            };
            world
                .spawn((Name::new(name), gear, Circuit::new(gear), gun))
                .id()
        });
        world.spawn((Name::new("RIG"), Gear::Rig, Circuit::new(Gear::Rig)));
        app.insert_resource(InHand(cutter))
            .insert_resource(Locator(Destination::Store))
            .init_resource::<Suit>()
            .init_resource::<Pack>()
            .init_resource::<Catalog>()
            .init_resource::<Bought>()
            .init_resource::<Objective>()
            .add_systems(Startup, story::spawn_logs)
            .add_systems(
                Update,
                (
                    count_up,
                    story::follow_story,
                    breathe.run_if(on_timer(BREATH)),
                    beep,
                ),
            )
            .add_observer(|slot: On<UseSlot>, mut game: Game| game.use_slot(slot.0 as usize))
            .add_observer(|equip: On<Equip>, mut game: Game| game.equip(equip.0))
            .add_observer(|buy: On<Buy>, mut game: Game| game.buy(buy.0))
            .add_observer(|sell: On<Sell>, mut game: Game| game.sell(sell.0 as usize))
            .add_observer(|stow: On<Stow>, mut game: Game| game.stow(stow.0 as usize))
            .add_observer(|take: On<Retrieve>, mut game: Game| game.retrieve(take.0 as usize))
            .add_observer(|install: On<Install>, mut game: Game| {
                game.install(install.entity, install.node as usize);
            })
            .add_observer(story::read_log)
            .add_observer(story::save)
            .add_observer(story::load);
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_component::<Name>()
        .register_react_component::<Gear>()
        .register_react_component::<Circuit>()
        .register_react_component::<Gun>()
        .register_react_component::<Log>()
        .register_react_component::<Save>()
        .register_react_resource::<Suit>()
        .register_react_resource::<InHand>()
        .register_react_resource::<Locator>()
        .register_react_resource::<Pack>()
        .register_react_resource::<Catalog>()
        .register_react_resource::<Objective>()
        .register_react_event::<UseSlot>()
        .register_react_event::<Equip>()
        .register_react_event::<Buy>()
        .register_react_event::<Sell>()
        .register_react_event::<Stow>()
        .register_react_event::<Retrieve>()
        .register_react_event::<Install>()
        .register_react_event::<ReadLog>()
        .register_react_event::<SaveGame>()
        .register_react_event::<LoadGame>();
}

/// Everything he can do.
#[derive(SystemParam)]
pub struct Game<'w, 's> {
    suit: ResMut<'w, Suit>,
    pack: ResMut<'w, Pack>,
    hand: ResMut<'w, InHand>,
    menu: ResMut<'w, MenuUp>,
    locator: ResMut<'w, Locator>,
    bought: ResMut<'w, Bought>,
    objective: Res<'w, Objective>,
    catalog: Res<'w, Catalog>,
    guns: Query<'w, 's, (Entity, &'static Gear, &'static mut Gun)>,
    circuits: Query<'w, 's, (&'static Gear, &'static mut Circuit)>,
    commands: Commands<'w, 's>,
}

impl Game<'_, '_> {
    fn play(&mut self, cue: Cue) {
        self.commands.trigger(Play(cue));
    }

    fn glitch(&mut self, surface: Surface) {
        self.commands.write_message(GlitchHolo(surface));
    }

    /// Play `cue` if it was `done`; else hologram `surface` refuses.
    fn answer(&mut self, done: bool, cue: Cue, surface: Surface) {
        if done {
            self.play(cue);
        } else {
            self.play(Cue::Deny);
            self.glitch(surface);
        }
    }

    pub fn hit(&mut self) {
        let rig = self.circuits.iter().find(|(gear, _)| **gear == Gear::Rig);
        let armor = rig.map_or(0.0, |(_, circuit)| circuit.stats.damage / 100.0);
        self.suit.health = (self.suit.health - HIT * (1.0 - armor)).max(0.0);
        self.play(Cue::Hit);
        self.commands.trigger(SuitHit);
        self.glitch(Surface::Spine);
        self.glitch(Surface::Stasis);
    }

    fn use_medpack(&mut self, item: Item) -> bool {
        let Some(heals) = item.heals() else {
            return false;
        };
        let used = self.suit.health < 1.0 && self.pack.take(item);
        if used {
            self.suit.health = (self.suit.health + heals).min(1.0);
            self.commands.trigger(SuitHeal);
        }
        used
    }

    /// Use the largest medpack that isn't wasted, or else the smallest.
    pub fn heal(&mut self) {
        let missing = 1.0 - self.suit.health;
        let mut packs = [Item::SmallMedpack, Item::MediumMedpack, Item::LargeMedpack]
            .into_iter()
            .filter(|&item| self.pack.count(item) > 0);
        let fits = |item: &Item| item.heals().is_some_and(|heals| heals <= missing + 0.01);
        let best = packs.clone().rfind(fits).or_else(|| packs.next());
        let done = best.is_some_and(|item| self.use_medpack(item));
        self.answer(done, Cue::Heal, Surface::Spine);
    }

    fn use_slot(&mut self, slot: usize) {
        let Some(&Some(held)) = self.pack.slots.get(slot) else {
            return;
        };
        let item = held.item;
        let (done, cue) = match self.catalog.get(item).kind {
            ItemKind::Health => (self.use_medpack(item), Cue::Heal),
            ItemKind::Stasis => {
                let done = self.suit.stasis < 1.0 && self.pack.take(item);
                if done {
                    self.suit.stasis = 1.0;
                }
                (done, Cue::Stasis)
            }
            ItemKind::Air => {
                let done = self.suit.air < self.suit.tanks && self.pack.take(item);
                if done {
                    self.suit.air = (self.suit.air + 30.0).min(self.suit.tanks);
                }
                (done, Cue::Select)
            }
            ItemKind::Ammo if self.in_hand().is_some_and(|gear| gear.ammo().0 == item) => {
                return self.reload();
            }
            _ => (false, Cue::Deny),
        };
        self.answer(done, cue, Surface::Menu);
    }

    pub fn stasis(&mut self) {
        let done = self.suit.stasis >= STASIS_COST;
        if done {
            self.suit.stasis -= STASIS_COST;
            self.commands.trigger(SuitStasis);
        }
        self.answer(done, Cue::Stasis, Surface::Stasis);
    }

    /// Vent the room, or let the air back in.
    pub fn vent(&mut self, on: bool) {
        if self.suit.vacuum == on {
            return;
        }
        self.suit.vacuum = on;
        // The tanks refill in air, so a vent always starts them full.
        self.suit.air = self.suit.tanks;
        self.play(if on { Cue::HoloOpen } else { Cue::HoloClose });
    }

    pub fn toggle_vent(&mut self) {
        self.vent(!self.suit.vacuum);
    }

    fn in_hand(&self) -> Option<Gear> {
        self.guns.get(self.hand.0).ok().map(|(_, gear, _)| *gear)
    }

    pub fn fire(&mut self) {
        let Ok((_, gear, mut gun)) = self.guns.get_mut(self.hand.0) else {
            return;
        };
        if gun.rounds == 0 {
            self.play(Cue::DryFire);
            return self.glitch(Surface::Ammo);
        }
        gun.rounds -= 1;
        let cue = match gear {
            Gear::Pulse => Cue::FirePulse,
            Gear::Rail => Cue::FireRail,
            _ => Cue::FireCutter,
        };
        self.play(cue);
        self.commands.trigger(Fire);
    }

    pub fn reload(&mut self) {
        let Ok((_, gear, mut gun)) = self.guns.get_mut(self.hand.0) else {
            return;
        };
        let done = gun.rounds < gun.size && self.pack.take(gear.ammo().0);
        if done {
            gun.rounds = gun.size;
            self.commands.trigger(Reload);
        }
        self.answer(done, Cue::Reload, Surface::Ammo);
    }

    fn equip(&mut self, gun: Entity) {
        let owned = self.guns.get(gun).is_ok_and(|(.., gun)| gun.owned);
        if owned && self.hand.set_if_neq(InHand(gun)) {
            self.play(Cue::Equip);
        }
    }

    /// Draw the next weapon he owns.
    pub fn swap(&mut self) {
        let owned = self.guns.iter().filter(|(.., gun)| gun.owned);
        let owned: Vec<Entity> = owned.map(|(entity, ..)| entity).collect();
        if let Some(at) = owned.iter().position(|&gun| gun == self.hand.0) {
            self.equip(owned[(at + 1) % owned.len()]);
        }
    }

    fn buy(&mut self, item: Item) {
        let good = self.catalog.get(item);
        let price = good.price;
        let done = price <= self.pack.credits
            && match self.guns.iter_mut().find(|(.., gun)| gun.item == item) {
                Some((.., gun)) if gun.owned => false,
                Some((.., mut gun)) => {
                    gun.owned = true;
                    true
                }
                None => self.pack.add(good, 1),
            };
        if done {
            self.pack.credits -= price;
            self.bought.0 = true;
        }
        self.answer(done, Cue::Buy, Surface::Store);
    }

    fn sell(&mut self, slot: usize) {
        let held = self.pack.slots.get(slot).copied().flatten();
        let done = held.is_some_and(|held| self.pack.take(held.item));
        if let Some(held) = held {
            self.pack.credits += self.catalog.get(held.item).sells_for;
        }
        self.answer(done, Cue::Buy, Surface::Store);
    }

    fn stow(&mut self, slot: usize) {
        let done = self.pack.stow(slot);
        self.answer(done, Cue::Select, Surface::Store);
    }

    fn retrieve(&mut self, index: usize) {
        let stored = self.pack.safe.get(index).copied();
        let done = stored.is_some_and(|stored| {
            let good = self.catalog.get(stored.item);
            self.pack.add(good, stored.count)
        });
        if done {
            self.pack.safe.remove(index);
        }
        self.answer(done, Cue::Select, Surface::Store);
    }

    fn install(&mut self, gear: Entity, node: usize) {
        let Ok((gear, mut circuit)) = self.circuits.get_mut(gear) else {
            return;
        };
        let done = circuit.reaches(node) && self.pack.take(Item::PowerCell);
        if done {
            circuit.power(*gear, node);
        }
        self.answer(done, Cue::Install, Surface::Bench);
    }

    pub fn menu_up(&self) -> bool {
        self.menu.0
    }

    /// Unfold the suit menu or fold it.
    pub fn open_menu(&mut self, open: bool) {
        if self.menu.set_if_neq(MenuUp(open)) {
            self.play(if open { Cue::HoloOpen } else { Cue::HoloClose });
        }
    }

    /// Trace the locator line, to where the objective leads if nowhere else.
    pub fn locate(&mut self, to: Option<Destination>) {
        let to = to.unwrap_or(self.objective.to);
        self.locator.set_if_neq(Locator(to));
        self.play(Cue::Locator);
        self.commands.trigger(ShowLocator(to));
    }

    pub fn locate_next(&mut self) {
        self.locate(Some(self.locator.0.next()));
    }
}

/// What follows from the upgrades and the pack: how much a clip and the
/// tanks hold, how many rounds are left.
fn count_up(
    pack: Res<Pack>,
    mut suit: ResMut<Suit>,
    mut gear: Query<(&Gear, &Circuit, Option<&mut Gun>)>,
) {
    for (gear, circuit, gun) in &mut gear {
        let holds = circuit.stats.capacity;
        let Some(mut gun) = gun else {
            if suit.tanks != holds {
                suit.tanks = holds;
            }
            continue;
        };
        let (ammo, rounds) = gear.ammo();
        let now = Gun {
            size: holds as u32,
            spare: pack.count(ammo) * rounds,
            ..gun.clone()
        };
        gun.set_if_neq(now);
    }
}

/// The tanks drain while the room has no air, and then he does.
fn breathe(mut suit: ResMut<Suit>) {
    if !suit.vacuum {
        return;
    }
    let dt = BREATH.as_secs_f32();
    suit.air = (suit.air - dt).max(0.0);
    if suit.air == 0.0 {
        suit.health = (suit.health - SUFFOCATE * dt).max(0.0);
    }
}

/// The suit beeps while the tanks run low.
fn beep(time: Res<Time>, suit: Res<Suit>, mut wait: Local<f32>, mut commands: Commands) {
    if !suit.vacuum || suit.air >= LOW_AIR {
        *wait = 0.0;
        return;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 {
        *wait = BEEP;
        commands.trigger(Play(Cue::LowAir));
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::doors::Door;

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<MenuUp>()
            .init_resource::<Door>()
            .add_message::<GlitchHolo>()
            .add_plugins(GamePlugin);
        app.update();
        app
    }

    fn act(app: &mut App, run: impl Fn(&mut Game) + Send + Sync + 'static) {
        app.world_mut()
            .run_system_once(move |mut game: Game| run(&mut game))
            .unwrap();
        app.update();
    }

    fn gear(app: &mut App, which: Gear) -> Entity {
        let mut gear = app.world_mut().query::<(Entity, &Gear)>();
        let mut gear = gear.iter(app.world());
        gear.find(|(_, gear)| **gear == which).unwrap().0
    }

    fn gun(app: &mut App, which: Gear) -> Gun {
        let gear = gear(app, which);
        app.world().get::<Gun>(gear).unwrap().clone()
    }

    #[test]
    fn a_reload_spends_a_cell_and_fills_the_clip() {
        let mut app = game();
        let before = gun(&mut app, Gear::Cutter);
        assert_eq!((before.rounds, before.size, before.spare), (7, 10, 30));
        act(&mut app, |game| game.fire());
        assert_eq!(gun(&mut app, Gear::Cutter).rounds, 6);
        act(&mut app, |game| game.reload());
        let after = gun(&mut app, Gear::Cutter);
        assert_eq!((after.rounds, after.spare), (10, 20));
        // A full clip takes nothing.
        act(&mut app, |game| game.reload());
        assert_eq!(gun(&mut app, Gear::Cutter).spare, 20);
    }

    #[test]
    fn healing_uses_the_largest_medpack_that_is_not_wasted() {
        let mut app = game();
        act(&mut app, |game| game.heal());
        assert_eq!(app.world().resource::<Suit>().health, 0.95);
        let pack = app.world().resource::<Pack>();
        assert_eq!(pack.count(Item::SmallMedpack), 1);
        assert_eq!(pack.count(Item::MediumMedpack), 1);
    }

    #[test]
    fn a_bought_weapon_can_be_drawn_once() {
        let mut app = game();
        let pulse = gear(&mut app, Gear::Pulse);
        act(&mut app, |game| game.swap());
        assert_ne!(app.world().resource::<InHand>().0, pulse);
        app.world_mut().trigger(Buy(Item::PulseDriver));
        app.update();
        act(&mut app, |game| game.swap());
        assert_eq!(app.world().resource::<InHand>().0, pulse);
        assert_eq!(app.world().resource::<Pack>().credits, 2250);
        // He has it, and couldn't pay for another thing at that price.
        app.world_mut().trigger(Buy(Item::PulseDriver));
        app.update();
        assert_eq!(app.world().resource::<Pack>().credits, 2250);
    }

    #[test]
    fn a_load_brings_the_game_back_but_not_the_room() {
        let mut app = game();
        app.world_mut().trigger(SaveGame("04:12:33".into()));
        app.update();
        let cutter = gear(&mut app, Gear::Cutter);
        app.world_mut().trigger(Buy(Item::SmallMedpack));
        app.update();
        app.world_mut().trigger(Install {
            entity: cutter,
            node: 1,
        });
        app.update();
        *app.world_mut().resource_mut::<Door>() = Door::Open;
        app.update();
        assert_eq!(app.world().resource::<Objective>().step, 3);

        let mut saves = app.world_mut().query_filtered::<Entity, With<Save>>();
        let save = saves.single(app.world()).unwrap();
        app.world_mut().trigger(LoadGame(save));
        app.update();
        assert_eq!(*app.world().resource::<Pack>(), Pack::default());
        assert!(!app.world().get::<Circuit>(cutter).unwrap().upgraded());
        assert_eq!(app.world().resource::<Objective>().step, 0);
        assert_eq!(*app.world().resource::<Door>(), Door::Open);
    }
}
