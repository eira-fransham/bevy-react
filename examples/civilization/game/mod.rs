//! The empire: what is known, built and banked, and what a turn does to it.
//!
//! No game is played: the numbers are made up from the map (every city's
//! yields come from the tiles around it) and a seeded random walk for the
//! history that the graphs draw. React reads all of it where it lies.

mod techs;

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy_react::prelude::*;

use techs::{CIVICS, TECHS};

/// The player. Everyone else is a rival.
#[derive(Component, Reflect)]
pub struct Player;

#[derive(Component, Reflect)]
pub struct Civ {
    pub name: String,
    pub leader: String,
    pub color: Color,
}

/// A civilization's cities.
#[derive(Component, Reflect)]
#[relationship_target(relationship = CityOf)]
pub struct Cities(Vec<Entity>);

#[derive(Component, Reflect)]
#[relationship(relationship_target = Cities)]
pub struct CityOf(pub Entity);

#[derive(Component, Reflect)]
pub struct City {
    pub name: String,
    pub capital: bool,
    pub population: u32,
    /// How many citizens it has room for.
    pub housing: u32,
    /// Tiles inside its borders.
    pub tiles: u32,
}

/// What a tile gives, or a city per turn.
#[derive(Component, Reflect, Clone, Copy, Default, Debug, PartialEq)]
pub struct Yields {
    pub food: f32,
    pub production: f32,
    pub gold: f32,
    pub science: f32,
    pub culture: f32,
    pub faith: f32,
}

/// A civilization's units.
#[derive(Component, Reflect)]
#[relationship_target(relationship = UnitOf)]
pub struct Units(Vec<Entity>);

#[derive(Component, Reflect)]
#[relationship(relationship_target = Units)]
pub struct UnitOf(pub Entity);

#[derive(Component, Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitKind {
    Warrior,
    Archer,
    Scout,
    Settler,
    Builder,
}

/// Out in the unexplored, unseen.
#[derive(Component, Reflect)]
pub struct Unseen;

/// Something a city can make.
#[derive(Component, Reflect)]
pub struct Item {
    pub name: String,
    pub kind: ItemKind,
    pub cost: f32,
    pub icon: Icon,
    pub effect: String,
}

#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    District,
    Building,
    Unit,
}

/// What a city of the player's is making.
#[derive(Component, Reflect)]
pub struct Production {
    pub item: Entity,
    pub progress: f32,
}

/// The districts and buildings that a city of the player's has.
#[derive(Component, Reflect)]
pub struct Built(pub Vec<Entity>);

#[derive(Component, Reflect)]
pub struct Tech {
    pub name: String,
    /// Its place in the tree.
    pub column: u32,
    pub row: u32,
    pub cost: f32,
    pub icon: Icon,
    pub unlocks: Unlock,
    /// A deed that speeds it up.
    pub boost: String,
}

#[derive(Reflect)]
pub struct Unlock {
    pub icon: Icon,
    pub name: String,
}

/// The technologies that one needs first.
#[derive(Component, Reflect)]
pub struct Requires(pub Vec<Entity>);

/// The science spent on a technology so far.
#[derive(Component, Reflect, Default)]
pub struct Studied(pub f32);

/// The player knows this technology.
#[derive(Component, Reflect)]
pub struct Known;

/// The pictures that the rules name. `ui/src/ui/Icon.tsx` draws them.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Anchor,
    Book,
    Bow,
    Castle,
    Culture,
    Eye,
    Faith,
    Flag,
    Food,
    Gold,
    Map,
    Movement,
    Obelisk,
    Person,
    Production,
    Science,
    Strength,
    Trophy,
}

/// One value per turn so far of everything that is counted.
#[derive(Component, Reflect, Default)]
pub struct History {
    pub score: Vec<f32>,
    pub science: Vec<f32>,
    pub culture: Vec<f32>,
    pub gold: Vec<f32>,
    pub faith: Vec<f32>,
    pub military: Vec<f32>,
    pub population: Vec<f32>,
}

/// The notices for a civilization, the latest last.
#[derive(Component, Reflect)]
#[relationship_target(relationship = NoticeFor)]
pub struct Notices(Vec<Entity>);

#[derive(Component, Reflect)]
#[relationship(relationship_target = Notices)]
pub struct NoticeFor(pub Entity);

#[derive(Component, Reflect, Clone)]
pub struct Notice {
    pub topic: Topic,
    pub icon: Icon,
    pub title: String,
    pub body: String,
}

#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Science,
    Culture,
    Faith,
    Growth,
    Production,
    War,
    Wonder,
    World,
}

#[derive(Resource, Reflect)]
pub struct Turn(pub u32);

#[derive(Resource, Reflect)]
pub struct Treasury {
    pub gold: f32,
    pub faith: f32,
}

/// The technology that the player is studying.
#[derive(Resource, Reflect, Default)]
pub struct Research(pub Option<Entity>);

/// The civic that the player is working toward.
#[derive(Resource, Reflect)]
pub struct Civic {
    pub name: String,
    pub cost: f32,
    pub progress: f32,
}

impl Civic {
    fn nth(n: usize) -> Self {
        Self {
            name: CIVICS[n % CIVICS.len()].into(),
            cost: 180.0 + n as f32 * 45.0,
            progress: 0.0,
        }
    }
}

/// Where the treasury's gold comes from and goes, per turn.
#[derive(Resource, Reflect, Default)]
pub struct Ledger {
    pub sources: Vec<Entry>,
    pub upkeep: Vec<Entry>,
    pub net: f32,
}

#[derive(Reflect)]
pub struct Entry {
    pub name: String,
    pub gold: f32,
}

impl Entry {
    fn new(name: impl Into<String>, gold: f32) -> Self {
        Self {
            name: name.into(),
            gold,
        }
    }
}

/// Every civilization has moved: on to the next turn.
#[derive(Event, Reflect)]
pub struct NextTurn;

/// Study a technology from now on.
#[derive(EntityEvent, Reflect)]
pub struct Study {
    pub entity: Entity,
}

/// Have a city make something else.
#[derive(EntityEvent, Reflect)]
pub struct Make {
    #[event_target]
    pub city: Entity,
    pub item: Entity,
}

/// Put a notice away.
#[derive(EntityEvent, Reflect)]
pub struct Dismiss {
    pub entity: Entity,
}

/// What a turn runs, in order.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct TurnSchedule;

const START_TURN: u32 = 128;
const START_CIVIC: usize = 4;
/// How many notices fit down the side of the screen.
const MAX_NOTICES: usize = 6;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.insert_resource(Turn(START_TURN))
            .insert_resource(Treasury {
                gold: 312.0,
                faith: 86.0,
            })
            .insert_resource(Civic {
                progress: 140.0,
                ..Civic::nth(START_CIVIC)
            })
            .init_resource::<Research>()
            .init_resource::<Ledger>()
            .add_systems(
                PostStartup,
                (
                    spawn_items,
                    spawn_techs,
                    settle,
                    record_the_past,
                    greet,
                    balance,
                )
                    .chain(),
            )
            .init_schedule(TurnSchedule)
            .add_systems(
                TurnSchedule,
                (
                    move_on, grow, collect, study, adopt, make, gossip, balance, tidy,
                )
                    .chain(),
            )
            .add_observer(|_: On<NextTurn>, mut commands: Commands| {
                commands.run_schedule(TurnSchedule);
            })
            .add_observer(|study: On<Study>, mut research: ResMut<Research>| {
                research.0 = Some(study.entity);
            })
            .add_observer(|make: On<Make>, mut cities: Query<&mut Production>| {
                if let Ok(mut production) = cities.get_mut(make.city) {
                    *production = Production {
                        item: make.item,
                        progress: 0.0,
                    };
                }
            })
            .add_observer(|dismiss: On<Dismiss>, mut commands: Commands| {
                commands.entity(dismiss.entity).try_despawn();
            });
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_component::<Player>()
        .register_react_component::<Civ>()
        .register_react_component::<Cities>()
        .register_react_component::<CityOf>()
        .register_react_component::<City>()
        .register_react_component::<Yields>()
        .register_react_component::<Units>()
        .register_react_component::<UnitOf>()
        .register_react_component::<UnitKind>()
        .register_react_component::<Unseen>()
        .register_react_component::<Item>()
        .register_react_component::<Production>()
        .register_react_component::<Built>()
        .register_react_component::<Tech>()
        .register_react_component::<Requires>()
        .register_react_component::<Studied>()
        .register_react_component::<Known>()
        .register_react_component::<History>()
        .register_react_component::<Notices>()
        .register_react_component::<Notice>()
        .register_react_resource::<Turn>()
        .register_react_resource::<Treasury>()
        .register_react_resource::<Research>()
        .register_react_resource::<Civic>()
        .register_react_resource::<Ledger>()
        .register_react_event::<NextTurn>()
        .register_react_event::<Study>()
        .register_react_event::<Make>()
        .register_react_event::<Dismiss>();
}

#[rustfmt::skip]
const ITEMS: &[(&str, ItemKind, f32, Icon, &str)] = {
    use Icon::*;
    use ItemKind::{Building, District, Unit};
    &[
        ("Campus", District, 108.0, Science, "+2 science, Great Scientist points"),
        ("Theater Square", District, 108.0, Culture, "+2 culture, Great Writer points"),
        ("Holy Site", District, 108.0, Faith, "+2 faith, Great Prophet points"),
        ("Harbor", District, 108.0, Anchor, "+2 gold, +1 trade route"),
        ("Monument", Building, 60.0, Obelisk, "+2 culture"),
        ("Granary", Building, 65.0, Food, "+1 food, +2 housing"),
        ("Library", Building, 90.0, Book, "+2 science"),
        ("Shrine", Building, 70.0, Faith, "+2 faith"),
        ("Market", Building, 120.0, Gold, "+3 gold"),
        ("Ancient Walls", Building, 80.0, Castle, "+100 city defense"),
        ("Warrior", Unit, 40.0, Strength, "Melee · 20 strength"),
        ("Archer", Unit, 60.0, Bow, "Ranged · 25 strength"),
        ("Builder", Unit, 50.0, Production, "3 build charges"),
        ("Settler", Unit, 80.0, Flag, "Founds a new city"),
    ]
};

fn spawn_items(mut commands: Commands) {
    for &(name, kind, cost, icon, effect) in ITEMS {
        commands.spawn(Item {
            name: name.into(),
            kind,
            cost,
            icon,
            effect: effect.into(),
        });
    }
}

fn spawn_techs(mut commands: Commands, mut research: ResMut<Research>) {
    let techs: Vec<Entity> = TECHS.iter().map(|_| commands.spawn_empty().id()).collect();
    let find = |id: &str| {
        let i = TECHS.iter().position(|row| row.id == id);
        techs[i.expect("a technology requires one of the tree")]
    };
    for (row, &entity) in TECHS.iter().zip(&techs) {
        let mut tech = commands.entity(entity);
        tech.insert((
            Tech {
                name: row.name.into(),
                column: row.at.0,
                row: row.at.1,
                cost: row.cost(),
                icon: row.icon,
                unlocks: Unlock {
                    icon: row.unlocks.0,
                    name: row.unlocks.1.into(),
                },
                boost: row.boost.into(),
            },
            Requires(row.requires.iter().map(|id| find(id)).collect()),
            Studied::default(),
        ));
        if row.is_known() {
            tech.insert(Known);
        }
        if row.id == "machinery" {
            tech.insert(Studied((row.cost() * 0.62).round()));
            research.0 = Some(entity);
        }
    }
}

/// What a city makes when it isn't told: something it lacks, or a builder.
fn next_item(items: &Query<(Entity, &Item)>, built: &[Entity]) -> Entity {
    items
        .iter()
        .find(|(entity, item)| item.kind != ItemKind::Unit && !built.contains(entity))
        .or_else(|| items.iter().find(|(_, item)| item.name == "Builder"))
        .expect("there is a builder")
        .0
}

/// Gives the player's cities what they have built and are making.
fn settle(
    mut commands: Commands,
    player: Single<&Cities, With<Player>>,
    mut cities: Query<&mut City>,
    items: Query<(Entity, &Item)>,
) {
    for (i, city) in player.iter().enumerate() {
        let mut info = cities.get_mut(city).expect("cities are cities");
        let names: &[&str] = if info.capital {
            &["Monument", "Granary", "Ancient Walls", "Campus", "Library"]
        } else {
            &["Monument", "Granary", "Shrine"][..1 + i % 3]
        };
        let built: Vec<Entity> = names
            .iter()
            .filter_map(|name| items.iter().find(|(_, item)| item.name == *name))
            .map(|(entity, _)| entity)
            .collect();
        if names.contains(&"Granary") {
            info.housing += 2;
        }
        let item = next_item(&items, &built);
        let cost = items.get(item).expect("it was found").1.cost;
        let progress = (Rng::named(&info.name).next() * cost * 0.7).floor();
        commands
            .entity(city)
            .insert((Built(built), Production { item, progress }));
    }
}

/// Makes up how every civilization came to where it is.
fn record_the_past(
    mut commands: Commands,
    civs: Query<(Entity, &Civ, &Cities)>,
    cities: Query<(&City, &Yields)>,
) {
    for (entity, civ, own) in &civs {
        let mut sum = Yields::default();
        let mut population = 0;
        for (city, yields) in cities.iter_many(own.iter()).flatten() {
            sum.science += yields.science;
            sum.culture += yields.culture;
            sum.gold += yields.gold;
            sum.faith += yields.faith;
            population += city.population;
        }
        let seed = |metric: &str| Rng::named(&format!("{}{metric}", civ.name));
        let strength = 25.0 + own.len() as f32 * 14.0 + seed("").next() * 50.0;
        let mut history = History {
            score: Vec::new(),
            science: curve(sum.science, seed("s"), 0.5),
            culture: curve(sum.culture, seed("c"), 0.6),
            gold: curve(sum.gold, seed("g"), 0.8),
            faith: curve(sum.faith.max(1.0), seed("f"), 0.8),
            military: curve(strength, seed("m"), 2.4),
            population: curve(population as f32, seed("p"), 0.3),
        };
        history.score = (0..history.science.len())
            .map(|turn| history.score_at(turn))
            .collect();
        commands.entity(entity).insert(history);
    }
}

/// `last`, reached by a noisy growth curve.
fn curve(last: f32, mut rng: Rng, wobble: f32) -> Vec<f32> {
    let turns = START_TURN - 1;
    let mut drift = 1.0;
    let raw: Vec<f32> = (1..=turns)
        .map(|turn| {
            drift = drift * 0.85 + (1.0 + (rng.next() - 0.5) * wobble) * 0.15;
            (0.03 + 0.97 * (turn as f32 / turns as f32).powf(1.7)) * drift
        })
        .collect();
    let scale = last / raw[raw.len() - 1];
    raw.into_iter().map(|value| value * scale).collect()
}

impl History {
    fn score_at(&self, turn: usize) -> f32 {
        8.0 + turn as f32 * 0.55
            + self.population[turn] * 3.0
            + self.science[turn] * 2.2
            + self.culture[turn] * 2.0
            + self.military[turn] * 0.3
    }
}

fn last(values: &[f32]) -> f32 {
    values.last().copied().unwrap_or_default()
}

fn notice(
    topic: Topic,
    icon: Icon,
    title: impl Into<String>,
    body: impl Into<String>,
) -> impl Bundle {
    Notice {
        topic,
        icon,
        title: title.into(),
        body: body.into(),
    }
}

fn greet(mut commands: Commands, player: Single<Entity, With<Player>>) {
    for (topic, icon, title, body) in [
        (
            Topic::World,
            Icon::Map,
            "First contact",
            "Envoys from every corner of the world",
        ),
        (
            Topic::Growth,
            Icon::Food,
            "City grown",
            "Aurelia has grown to new heights",
        ),
        (
            Topic::Science,
            Icon::Person,
            "Great Scientist",
            "Hypatia of Lumen awaits your call",
        ),
    ] {
        commands.spawn((NoticeFor(*player), notice(topic, icon, title, body)));
    }
}

fn move_on(mut turn: ResMut<Turn>) {
    turn.0 += 1;
}

/// History grows a step for everyone.
fn grow(turn: Res<Turn>, mut histories: Query<&mut History>) {
    let mut rng = Rng::new(turn.0 * 7919);
    for mut history in &mut histories {
        let history = &mut *history;
        for values in [
            &mut history.science,
            &mut history.culture,
            &mut history.gold,
            &mut history.faith,
            &mut history.population,
        ] {
            values.push(last(values) * (1.003 + rng.next() * 0.012));
        }
        let military = last(&history.military) * (0.97 + rng.next() * 0.07);
        history.military.push(military);
        history
            .score
            .push(history.score_at(history.science.len() - 1));
    }
}

fn collect(
    player: Single<&History, With<Player>>,
    ledger: Res<Ledger>,
    mut treasury: ResMut<Treasury>,
) {
    treasury.gold += ledger.net;
    treasury.faith += last(&player.faith);
}

fn study(
    mut commands: Commands,
    player: Single<(Entity, &History), With<Player>>,
    mut research: ResMut<Research>,
    mut techs: Query<(&Tech, &mut Studied)>,
) {
    let (player, history) = *player;
    let Some(entity) = research.0 else { return };
    let Ok((tech, mut studied)) = techs.get_mut(entity) else {
        return;
    };
    studied.0 += last(&history.science);
    if studied.0 >= tech.cost {
        research.0 = None;
        commands.entity(entity).insert(Known);
        commands.spawn((
            NoticeFor(player),
            notice(Topic::Science, tech.icon, "Research complete", &tech.name),
        ));
    }
}

fn adopt(
    mut commands: Commands,
    player: Single<(Entity, &History), With<Player>>,
    mut civic: ResMut<Civic>,
    mut adopted: Local<usize>,
) {
    let (player, history) = *player;
    civic.progress += last(&history.culture);
    if civic.progress >= civic.cost {
        commands.spawn((
            NoticeFor(player),
            notice(Topic::Culture, Icon::Culture, "Civic complete", &civic.name),
        ));
        *adopted += 1;
        *civic = Civic::nth(START_CIVIC + *adopted);
    }
}

fn make(
    mut commands: Commands,
    player: Single<Entity, With<Player>>,
    mut cities: Query<(&mut City, &Yields, &mut Production, &mut Built)>,
    items: Query<(Entity, &Item)>,
) {
    for (mut city, yields, mut production, mut built) in &mut cities {
        production.progress += yields.production;
        let Ok((entity, item)) = items.get(production.item) else {
            continue;
        };
        if production.progress < item.cost {
            continue;
        }
        commands.spawn((
            NoticeFor(*player),
            notice(
                Topic::Production,
                item.icon,
                format!("{} completed", city.name),
                &item.name,
            ),
        ));
        if item.kind != ItemKind::Unit {
            built.0.push(entity);
        }
        if item.name == "Granary" {
            city.housing += 2;
        }
        *production = Production {
            item: next_item(&items, &built.0),
            progress: production.progress - item.cost,
        };
    }
}

const RUMORS: &[(Topic, Icon, &str, &str)] = &[
    (
        Topic::War,
        Icon::Strength,
        "Barbarians",
        "A barbarian camp was spotted to the north",
    ),
    (
        Topic::Culture,
        Icon::Person,
        "Great Writer",
        "A Great Writer was born in a rival land",
    ),
    (
        Topic::World,
        Icon::Map,
        "Trade route",
        "A caravan from Sunmarch reached Aurelia",
    ),
    (
        Topic::Faith,
        Icon::Faith,
        "Religion",
        "A new pantheon is worshipped in Tzalan",
    ),
    (
        Topic::Wonder,
        Icon::Trophy,
        "Wonder",
        "Kharjan began building the Colossus",
    ),
];

fn gossip(mut commands: Commands, turn: Res<Turn>, player: Single<Entity, With<Player>>) {
    let mut rng = Rng::new(turn.0 * 104_729);
    if rng.next() < 0.6 {
        let i = (rng.next() * RUMORS.len() as f32) as usize;
        let (topic, icon, title, body) = RUMORS[i];
        commands.spawn((NoticeFor(*player), notice(topic, icon, title, body)));
    }
}

fn balance(
    mut ledger: ResMut<Ledger>,
    player: Single<(&Cities, &Units), With<Player>>,
    cities: Query<(&City, &Yields, &Built)>,
    items: Query<&Item>,
) {
    let (own, units) = *player;
    let mut sources = Vec::new();
    let (mut buildings, mut districts) = (0.0, 0.0);
    for (city, yields, built) in cities.iter_many(own.iter()).flatten() {
        sources.push(Entry::new(&city.name, yields.gold));
        for item in items.iter_many(&built.0).flatten() {
            match item.kind {
                ItemKind::Building => buildings += 1.0,
                ItemKind::District => districts += 2.0,
                ItemKind::Unit => {}
            }
        }
    }
    sources.push(Entry::new("Trade routes", 12.0));
    let upkeep = vec![
        Entry::new("Buildings", buildings),
        Entry::new("Districts", districts),
        Entry::new("Units", units.len() as f32),
    ];
    let sum = |entries: &[Entry]| entries.iter().map(|entry| entry.gold).sum::<f32>();
    *ledger = Ledger {
        net: sum(&sources) - sum(&upkeep),
        sources,
        upkeep,
    };
}

/// Puts the oldest notices away when there are too many.
fn tidy(mut commands: Commands, notices: Single<&Notices>) {
    for notice in notices.iter().rev().skip(MAX_NOTICES) {
        commands.entity(notice).despawn();
    }
}

/// A small seeded generator (mulberry32).
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed)
    }

    fn named(name: &str) -> Self {
        Self(name.bytes().fold(2_166_136_261, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
        }))
    }

    /// `0..1`.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) >> 8) as f32 / (1 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player with one city, a turn before the game starts to matter.
    fn game() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, GamePlugin));
        let player = app
            .world_mut()
            .spawn((
                Player,
                Civ {
                    name: "Vesperia".into(),
                    leader: "Queen Ilsa".into(),
                    color: Color::WHITE,
                },
            ))
            .id();
        app.world_mut().spawn((UnitOf(player), UnitKind::Scout));
        let city = app
            .world_mut()
            .spawn((
                CityOf(player),
                City {
                    name: "Aurelia".into(),
                    capital: true,
                    population: 7,
                    housing: 9,
                    tiles: 12,
                },
                Yields {
                    production: 10.0,
                    science: 20.0,
                    culture: 5.0,
                    ..default()
                },
            ))
            .id();
        app.update();
        (app, city)
    }

    fn titles(app: &mut App) -> Vec<String> {
        app.world_mut()
            .query::<&Notice>()
            .iter(app.world())
            .map(|notice| notice.title.clone())
            .collect()
    }

    #[test]
    fn a_city_finishes_what_it_makes_and_starts_on_the_next_thing() {
        let (mut app, city) = game();
        let mut items = app.world_mut().query::<(Entity, &Item)>();
        let (shrine, cost) = items
            .iter(app.world())
            .find(|(_, item)| item.name == "Shrine")
            .map(|(entity, item)| (entity, item.cost))
            .unwrap();
        app.world_mut().trigger(Make { city, item: shrine });
        for _ in 0..(cost / 10.0) as usize {
            assert!(!app.world().get::<Built>(city).unwrap().0.contains(&shrine));
            app.world_mut().trigger(NextTurn);
            app.update();
        }

        assert!(app.world().get::<Built>(city).unwrap().0.contains(&shrine));
        assert_ne!(app.world().get::<Production>(city).unwrap().item, shrine);
        assert!(titles(&mut app).contains(&"Aurelia completed".into()));
    }

    #[test]
    fn a_studied_technology_becomes_known_and_leaves_the_scholars_idle() {
        let (mut app, _) = game();
        let tech = app.world().resource::<Research>().0.unwrap();
        for _ in 0..40 {
            app.world_mut().trigger(NextTurn);
            app.update();
        }

        assert!(app.world().entity(tech).contains::<Known>());
        assert_eq!(app.world().resource::<Research>().0, None);
        assert_eq!(app.world().resource::<Turn>().0, START_TURN + 40);
        assert!(titles(&mut app).len() <= MAX_NOTICES);
    }
}
