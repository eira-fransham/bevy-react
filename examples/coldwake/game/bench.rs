//! What the upgrade bench works on: the three weapons and the suit itself
//! (the RIG). Each is an entity with a circuit of nodes to power.

use bevy::prelude::*;

use super::items::Item;

#[derive(Component, Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gear {
    Cutter,
    Pulse,
    Rail,
    Rig,
}

/// The ones he can hold.
pub const WEAPONS: [Gear; 3] = [Gear::Cutter, Gear::Pulse, Gear::Rail];

impl Gear {
    /// What a weapon loads, and how many rounds one of those holds.
    pub fn ammo(self) -> (Item, u32) {
        match self {
            Gear::Pulse => (Item::PulseRounds, 25),
            Gear::Rail => (Item::RailSpikes, 4),
            _ => (Item::CutterCells, 10),
        }
    }
}

/// What a node adds. On the RIG damage is armor, capacity is air and reload
/// is stasis.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
    /// The circuit's input, always powered.
    Start,
    Damage,
    Capacity,
    Reload,
    Special,
    /// Only carries power on.
    Empty,
}

#[derive(Reflect, Clone, Copy, PartialEq, Debug)]
pub struct Stats {
    pub damage: f32,
    pub capacity: f32,
    pub reload: f32,
    pub special: bool,
}

#[derive(Reflect, Clone, PartialEq, Debug)]
pub struct Node {
    pub id: String,
    /// Its cell on the board (6 × 3).
    pub cell: Vec2,
    pub kind: NodeKind,
    /// The nodes it is wired to, by index.
    pub links: Vec<u32>,
    pub powered: bool,
    /// What the stats would be with this one powered too, if power can
    /// reach it.
    pub gives: Option<Stats>,
}

#[derive(Component, Reflect, Clone, PartialEq, Debug)]
pub struct Circuit {
    pub nodes: Vec<Node>,
    pub stats: Stats,
}

/// Every circuit has the same board; they differ in which node does what.
const BOARD: [(&str, f32, f32); 10] = [
    ("start", 0.0, 1.0),
    ("a", 1.0, 1.0),
    ("a2", 1.0, 0.0),
    ("b", 2.0, 1.0),
    ("b2", 2.0, 2.0),
    ("c", 3.0, 1.0),
    ("c2", 3.0, 0.0),
    ("d", 4.0, 1.0),
    ("d2", 4.0, 2.0),
    ("e", 5.0, 1.0),
];
const LINKS: [(u32, u32); 9] = [
    (0, 1),
    (1, 2),
    (1, 3),
    (3, 4),
    (3, 5),
    (5, 6),
    (5, 7),
    (7, 8),
    (7, 9),
];

/// The kinds of a gear's nodes, in the board's order.
fn kinds(gear: Gear) -> [NodeKind; 10] {
    use NodeKind::*;
    match gear {
        Gear::Cutter => [
            Start, Damage, Reload, Capacity, Capacity, Empty, Reload, Damage, Capacity, Special,
        ],
        Gear::Pulse => [
            Start, Capacity, Damage, Reload, Capacity, Damage, Empty, Capacity, Reload, Special,
        ],
        Gear::Rail => [
            Start, Damage, Capacity, Empty, Reload, Damage, Capacity, Reload, Empty, Special,
        ],
        Gear::Rig => [
            Start, Damage, Capacity, Reload, Empty, Capacity, Damage, Damage, Reload, Special,
        ],
    }
}

/// The stats of a bare `gear`, and what each powered node adds: damage, clip
/// and seconds to reload, or armor (%), air (s) and stasis (s).
fn steps(gear: Gear) -> [(f32, f32); 3] {
    match gear {
        Gear::Cutter => [(10.0, 3.0), (10.0, 2.0), (1.6, -0.2)],
        Gear::Pulse => [(6.0, 1.0), (25.0, 5.0), (2.0, -0.25)],
        Gear::Rail => [(30.0, 8.0), (4.0, 1.0), (2.4, -0.3)],
        Gear::Rig => [(0.0, 10.0), (60.0, 15.0), (4.0, 1.0)],
    }
}

fn stats(gear: Gear, powered: impl Iterator<Item = NodeKind> + Clone) -> Stats {
    let count = |kind| powered.clone().filter(|k| *k == kind).count() as f32;
    let [damage, capacity, reload] = steps(gear);
    Stats {
        damage: damage.0 + damage.1 * count(NodeKind::Damage),
        capacity: capacity.0 + capacity.1 * count(NodeKind::Capacity),
        reload: reload.0 + reload.1 * count(NodeKind::Reload),
        special: count(NodeKind::Special) > 0.0,
    }
}

impl Circuit {
    pub fn new(gear: Gear) -> Self {
        let nodes = BOARD.iter().zip(kinds(gear)).enumerate();
        let mut circuit = Self {
            nodes: nodes
                .map(|(i, (&(id, x, y), kind))| Node {
                    id: id.into(),
                    cell: Vec2::new(x, y),
                    kind,
                    links: LINKS
                        .iter()
                        .filter_map(|&(a, b)| match i as u32 {
                            i if i == a => Some(b),
                            i if i == b => Some(a),
                            _ => None,
                        })
                        .collect(),
                    powered: kind == NodeKind::Start,
                    gives: None,
                })
                .collect(),
            stats: stats(gear, std::iter::empty()),
        };
        circuit.reckon(gear);
        circuit
    }

    /// Whether power can reach node `i`, which has none yet.
    pub fn reaches(&self, i: usize) -> bool {
        self.nodes.get(i).is_some_and(|node| node.gives.is_some())
    }

    pub fn power(&mut self, gear: Gear, i: usize) {
        self.nodes[i].powered = true;
        self.reckon(gear);
    }

    /// Whether anything was installed.
    pub fn upgraded(&self) -> bool {
        self.nodes[1..].iter().any(|node| node.powered)
    }

    /// Work out the stats, and what each node in reach would make them.
    fn reckon(&mut self, gear: Gear) {
        let powered: Vec<NodeKind> = self
            .nodes
            .iter()
            .filter(|node| node.powered)
            .map(|node| node.kind)
            .collect();
        self.stats = stats(gear, powered.iter().copied());
        for i in 0..self.nodes.len() {
            let node = &self.nodes[i];
            let wired = node.links.iter().any(|&l| self.nodes[l as usize].powered);
            let gives = (!node.powered && wired)
                .then(|| stats(gear, powered.iter().copied().chain([node.kind])));
            self.nodes[i].gives = gives;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_spreads_from_the_input() {
        let mut circuit = Circuit::new(Gear::Cutter);
        let reach = |c: &Circuit| -> Vec<usize> { (0..10).filter(|&i| c.reaches(i)).collect() };
        assert_eq!(reach(&circuit), [1]);
        assert_eq!(circuit.nodes[1].gives.unwrap().damage, 13.0);
        circuit.power(Gear::Cutter, 1);
        assert_eq!(circuit.stats.damage, 13.0);
        assert_eq!(reach(&circuit), [2, 3]);
        assert_eq!(circuit.nodes[3].gives.unwrap().capacity, 12.0);
    }
}
