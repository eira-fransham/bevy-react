//! What he can carry, buy and sell, and the pack he carries it in.

use bevy::prelude::*;

#[derive(Reflect, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    SmallMedpack,
    MediumMedpack,
    LargeMedpack,
    StasisPack,
    AirCanister,
    CutterCells,
    PulseRounds,
    RailSpikes,
    PowerCell,
    Semiconductor,
    ArcCutter,
    PulseDriver,
    RailSpike,
}

impl Item {
    /// How much of his health a medpack restores.
    pub fn heals(self) -> Option<f32> {
        match self {
            Item::SmallMedpack => Some(0.25),
            Item::MediumMedpack => Some(0.5),
            Item::LargeMedpack => Some(1.0),
            _ => None,
        }
    }

    /// The render target of its icon (`preview/`).
    pub fn icon(self) -> String {
        format!("icon-{self:?}")
    }
}

#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Health,
    Stasis,
    Air,
    Ammo,
    Upgrade,
    Valuable,
    Weapon,
}

/// An item as the store lists it.
#[derive(Reflect, Clone, PartialEq, Debug)]
pub struct Good {
    pub item: Item,
    pub name: String,
    pub kind: ItemKind,
    pub price: u32,
    /// What the store pays for one.
    pub sells_for: u32,
    /// How many fit in a slot.
    pub stack: u32,
    pub text: String,
    /// What using or holding it does.
    pub effect: String,
    /// The `<portal>` target of its icon.
    pub icon: String,
}

/// Every item there is.
#[derive(Resource, Reflect, Clone, Debug)]
pub struct Catalog(pub Vec<Good>);

impl Default for Catalog {
    fn default() -> Self {
        use Item::*;
        use ItemKind::*;
        let good = |item: Item, name: &str, kind, price, stack, text: &str, effect: &str| Good {
            item,
            name: name.into(),
            kind,
            price,
            sells_for: price / 2,
            stack,
            text: text.into(),
            effect: effect.into(),
            icon: item.icon(),
        };
        Self(vec![
            good(
                SmallMedpack,
                "Small Medpack",
                Health,
                1500,
                5,
                "Restores a quarter of the suit's vitals.",
                "RESTORES 25% VITALS",
            ),
            good(
                MediumMedpack,
                "Medium Medpack",
                Health,
                3500,
                5,
                "Restores half of the suit's vitals.",
                "RESTORES 50% VITALS",
            ),
            good(
                LargeMedpack,
                "Large Medpack",
                Health,
                7500,
                5,
                "Restores the suit's vitals in full.",
                "RESTORES ALL VITALS",
            ),
            good(
                StasisPack,
                "Stasis Pack",
                Stasis,
                2000,
                3,
                "Refills the stasis module.",
                "REFILLS THE STASIS MODULE",
            ),
            good(
                AirCanister,
                "Air Canister",
                Air,
                1200,
                3,
                "Thirty seconds of air for the suit's tanks.",
                "+30 S OF AIR",
            ),
            good(
                CutterCells,
                "Arc Cutter Cells",
                Ammo,
                800,
                25,
                "Charge cells for the Arc Cutter. Ten shots a cell.",
                "LOADS THE ARC CUTTER · 10 ROUNDS",
            ),
            good(
                PulseRounds,
                "Pulse Driver Rounds",
                Ammo,
                1500,
                250,
                "Caseless rounds for the Pulse Driver.",
                "LOADS THE PULSE DRIVER · 25 ROUNDS",
            ),
            good(
                RailSpikes,
                "Rail Spikes",
                Ammo,
                2200,
                10,
                "Tungsten spikes for the Rail Spike.",
                "LOADS THE RAIL SPIKE · 4 ROUNDS",
            ),
            good(
                PowerCell,
                "Power Cell",
                Upgrade,
                10000,
                10,
                "Powers one circuit node at an upgrade bench.",
                "POWERS ONE NODE AT A BENCH",
            ),
            good(
                Semiconductor,
                "Semiconductor",
                Valuable,
                3000,
                5,
                "Salvaged from a dead reactor. Worth something at a store.",
                "SELLS FOR 1,500 CREDITS",
            ),
            good(
                ArcCutter,
                "Arc Cutter",
                Weapon,
                0,
                1,
                "Halden mining tool. Three emitters cut a line of plasma.",
                "",
            ),
            good(
                PulseDriver,
                "Pulse Driver",
                Weapon,
                12000,
                1,
                "Station security rifle. Fast, wide spread.",
                "",
            ),
            good(
                RailSpike,
                "Rail Spike",
                Weapon,
                18000,
                1,
                "Survey spike launcher, repurposed. Pins what it hits.",
                "",
            ),
        ])
    }
}

impl Catalog {
    pub fn get(&self, item: Item) -> &Good {
        self.0.iter().find(|good| good.item == item).unwrap()
    }
}

/// Some of one item.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub item: Item,
    pub count: u32,
}

const fn stack(item: Item, count: u32) -> Stack {
    Stack { item, count }
}

/// The suit's inventory, a fixed grid of slots, his credits, and what he
/// left in the station's safe.
#[derive(Resource, Reflect, Clone, PartialEq, Debug)]
pub struct Pack {
    pub slots: Vec<Option<Stack>>,
    pub credits: u32,
    pub safe: Vec<Stack>,
}

impl Default for Pack {
    fn default() -> Self {
        let mut slots: Vec<_> = [
            stack(Item::SmallMedpack, 2),
            stack(Item::MediumMedpack, 1),
            stack(Item::StasisPack, 1),
            stack(Item::AirCanister, 1),
            stack(Item::CutterCells, 3),
            stack(Item::PowerCell, 2),
            stack(Item::Semiconductor, 2),
        ]
        .map(Some)
        .into();
        slots.resize(12, None);
        Self {
            slots,
            credits: 14250,
            safe: vec![stack(Item::LargeMedpack, 1), stack(Item::PulseRounds, 1)],
        }
    }
}

impl Pack {
    pub fn count(&self, item: Item) -> u32 {
        let slots = self.slots.iter().flatten();
        slots.filter(|s| s.item == item).map(|s| s.count).sum()
    }

    /// Put `count` of `good` in, on top of what is there and then into empty
    /// slots; nothing if it doesn't all fit.
    pub fn add(&mut self, good: &Good, count: u32) -> bool {
        let mut slots = self.slots.clone();
        let mut left = count;
        for held in slots.iter_mut().flatten().filter(|s| s.item == good.item) {
            let fits = good.stack.saturating_sub(held.count).min(left);
            held.count += fits;
            left -= fits;
        }
        for empty in slots.iter_mut().filter(|s| s.is_none()) {
            if left == 0 {
                break;
            }
            let fits = good.stack.min(left);
            *empty = Some(stack(good.item, fits));
            left -= fits;
        }
        if left == 0 {
            self.slots = slots;
        }
        left == 0
    }

    /// Take one `item` out, if there is one.
    pub fn take(&mut self, item: Item) -> bool {
        let mut slots = self.slots.iter_mut();
        let Some(slot) = slots.find(|s| s.is_some_and(|s| s.item == item)) else {
            return false;
        };
        *slot = slot
            .map(|s| stack(item, s.count - 1))
            .filter(|s| s.count > 0);
        true
    }

    /// Move a slot's stack to the safe.
    pub fn stow(&mut self, slot: usize) -> bool {
        let Some(moved) = self.slots.get_mut(slot).and_then(Option::take) else {
            return false;
        };
        match self.safe.iter_mut().find(|s| s.item == moved.item) {
            Some(kept) => kept.count += moved.count,
            None => self.safe.push(moved),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use bevy::reflect::Typed;

    use super::*;

    #[test]
    fn the_catalog_has_every_item_once() {
        let items: std::collections::HashSet<_> =
            Catalog::default().0.iter().map(|good| good.item).collect();
        let variants = Item::type_info().as_enum().unwrap().variant_len();
        assert_eq!(items.len(), variants);
        assert_eq!(Catalog::default().0.len(), variants);
    }

    #[test]
    fn a_stack_spills_into_empty_slots_or_stays_out() {
        let catalog = Catalog::default();
        let mut pack = Pack::default();
        // Two in a slot that holds five: three on top, five in a new one.
        assert!(pack.add(catalog.get(Item::SmallMedpack), 8));
        assert_eq!(pack.slots[0], Some(stack(Item::SmallMedpack, 5)));
        assert_eq!(pack.slots[7], Some(stack(Item::SmallMedpack, 5)));
        // Four slots are left, for one weapon each.
        let before = pack.clone();
        assert!(!pack.add(catalog.get(Item::RailSpike), 5));
        assert_eq!(pack, before);
    }

    #[test]
    fn the_last_one_taken_empties_its_slot() {
        let mut pack = Pack::default();
        assert!(pack.take(Item::StasisPack));
        assert_eq!(pack.slots[2], None);
        assert!(!pack.take(Item::StasisPack));
    }
}
