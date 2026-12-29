//! The technology tree, as data. `game` makes an entity of every row.

use super::Icon::{self, *};

/// One technology, before it has an entity.
pub struct Row {
    /// What other rows require it by.
    pub id: &'static str,
    pub name: &'static str,
    pub at: (u32, u32),
    pub requires: &'static [&'static str],
    pub icon: Icon,
    pub unlocks: (Icon, &'static str),
    pub boost: &'static str,
}

impl Row {
    pub fn cost(&self) -> f32 {
        let column = self.at.0 as f32;
        30.0 + column * column * 7.0 + column * 10.0
    }

    /// Whether the empire knows it at the start: the ancient and classical
    /// eras (bar a straggler) and the first of the medieval.
    pub fn is_known(&self) -> bool {
        (self.at.0 <= 4 && self.id != "shipbuilding")
            || ["tactics", "apprenticeship", "engineers"].contains(&self.id)
    }
}

#[rustfmt::skip]
pub const TECHS: &[Row] = &[
    Row { id: "pottery", name: "Pottery", at: (0, 0), requires: &[], icon: Food, unlocks: (Food, "Granary"), boost: "Found a city" },
    Row { id: "husbandry", name: "Animal Husbandry", at: (0, 2), requires: &[], icon: Movement, unlocks: (Map, "Pasture"), boost: "Find horses" },
    Row { id: "mining", name: "Mining", at: (0, 4), requires: &[], icon: Production, unlocks: (Production, "Mine"), boost: "Settle near hills" },
    Row { id: "sailing", name: "Sailing", at: (0, 6), requires: &[], icon: Anchor, unlocks: (Anchor, "Galley"), boost: "Found a city on the coast" },
    Row { id: "irrigation", name: "Irrigation", at: (1, 0), requires: &["pottery"], icon: Food, unlocks: (Food, "Farm on plains"), boost: "Farm a resource" },
    Row { id: "writing", name: "Writing", at: (1, 1), requires: &["pottery"], icon: Book, unlocks: (Science, "Campus"), boost: "Meet another civilization" },
    Row { id: "archery", name: "Archery", at: (1, 2), requires: &["husbandry"], icon: Bow, unlocks: (Bow, "Archer"), boost: "Kill a unit with a slinger" },
    Row { id: "masonry", name: "Masonry", at: (1, 4), requires: &["mining"], icon: Castle, unlocks: (Castle, "Ancient Walls"), boost: "Build a quarry" },
    Row { id: "bronze", name: "Bronze Working", at: (1, 5), requires: &["mining"], icon: Strength, unlocks: (Strength, "Spearman"), boost: "Kill three barbarians" },
    Row { id: "astrology", name: "Astrology", at: (1, 6), requires: &["sailing"], icon: Faith, unlocks: (Faith, "Holy Site"), boost: "Find a natural wonder" },
    Row { id: "wheel", name: "The Wheel", at: (2, 3), requires: &["mining", "husbandry"], icon: Movement, unlocks: (Movement, "Heavy Chariot"), boost: "Mine a resource" },
    Row { id: "currency", name: "Currency", at: (3, 1), requires: &["writing"], icon: Gold, unlocks: (Gold, "Market"), boost: "Make a trade route" },
    Row { id: "riding", name: "Horseback Riding", at: (3, 2), requires: &["archery"], icon: Movement, unlocks: (Movement, "Horseman"), boost: "Build a pasture" },
    Row { id: "iron", name: "Iron Working", at: (3, 5), requires: &["bronze"], icon: Strength, unlocks: (Strength, "Swordsman"), boost: "Build an iron mine" },
    Row { id: "navigation", name: "Celestial Navigation", at: (3, 6), requires: &["sailing", "astrology"], icon: Anchor, unlocks: (Anchor, "Harbor"), boost: "Improve two sea resources" },
    Row { id: "mathematics", name: "Mathematics", at: (4, 1), requires: &["currency"], icon: Science, unlocks: (Science, "+1 movement at sea"), boost: "Build three districts" },
    Row { id: "construction", name: "Construction", at: (4, 3), requires: &["masonry", "wheel"], icon: Castle, unlocks: (Culture, "Amphitheater"), boost: "Build a water mill" },
    Row { id: "shipbuilding", name: "Shipbuilding", at: (4, 6), requires: &["navigation"], icon: Anchor, unlocks: (Anchor, "Quadrireme"), boost: "Own two galleys" },
    Row { id: "engineering", name: "Engineering", at: (4, 4), requires: &["wheel"], icon: Production, unlocks: (Castle, "Aqueduct"), boost: "Build ancient walls" },
    Row { id: "tactics", name: "Military Tactics", at: (5, 2), requires: &["mathematics"], icon: Strength, unlocks: (Strength, "Pikeman"), boost: "Kill a unit with a spearman" },
    Row { id: "apprenticeship", name: "Apprenticeship", at: (5, 4), requires: &["currency", "engineering"], icon: Production, unlocks: (Production, "Industrial Zone"), boost: "Build three mines" },
    Row { id: "machinery", name: "Machinery", at: (6, 3), requires: &["iron", "engineering"], icon: Production, unlocks: (Bow, "Crossbowman"), boost: "Own three archers" },
    Row { id: "education", name: "Education", at: (6, 1), requires: &["mathematics", "apprenticeship"], icon: Book, unlocks: (Book, "University"), boost: "Earn a Great Scientist" },
    Row { id: "stirrups", name: "Stirrups", at: (6, 2), requires: &["riding"], icon: Movement, unlocks: (Movement, "Knight"), boost: "Have the Feudalism civic" },
    Row { id: "engineers", name: "Military Engineering", at: (5, 5), requires: &["construction"], icon: Castle, unlocks: (Castle, "Medieval Walls"), boost: "Build an aqueduct" },
    Row { id: "castles", name: "Castles", at: (6, 5), requires: &["engineers"], icon: Castle, unlocks: (Castle, "Fortress"), boost: "Have a government with six slots" },
    Row { id: "cartography", name: "Cartography", at: (7, 6), requires: &["shipbuilding"], icon: Map, unlocks: (Anchor, "Caravel"), boost: "Build two harbors" },
    Row { id: "production", name: "Mass Production", at: (7, 4), requires: &["education", "shipbuilding"], icon: Production, unlocks: (Production, "Lumber mill"), boost: "Build a water mill" },
    Row { id: "banking", name: "Banking", at: (7, 1), requires: &["education", "apprenticeship"], icon: Gold, unlocks: (Gold, "Bank"), boost: "Have the Guilds civic" },
    Row { id: "gunpowder", name: "Gunpowder", at: (7, 3), requires: &["machinery", "apprenticeship"], icon: Strength, unlocks: (Strength, "Musketman"), boost: "Build an armory" },
    Row { id: "printing", name: "Printing", at: (8, 2), requires: &["machinery"], icon: Book, unlocks: (Book, "Printing press"), boost: "Build two universities" },
    Row { id: "astronomy", name: "Astronomy", at: (8, 0), requires: &["education"], icon: Eye, unlocks: (Science, "Observatory"), boost: "Build a university next to a mountain" },
    Row { id: "siege", name: "Siege Tactics", at: (8, 5), requires: &["castles", "gunpowder"], icon: Strength, unlocks: (Strength, "Bombard"), boost: "Own two heavy chariots" },
];

/// The civics, adopted in order and over again.
pub const CIVICS: &[&str] = &[
    "Political Philosophy",
    "Drama and Poetry",
    "Military Training",
    "Defensive Tactics",
    "Recorded History",
    "Theology",
    "Naval Tradition",
    "Feudalism",
    "Civil Service",
    "Mercenaries",
    "Medieval Faires",
    "Guilds",
];
