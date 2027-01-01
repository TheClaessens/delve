use bevy::reflect::{Reflect, std_traits::ReflectDefault};

pub const SLOTS: usize = 9;
// Far more than play can reach, and far from overflowing.
pub const MOST: u32 = 1_000_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum Item {
    Feeder,
    Mill,
    Axe,
    #[default]
    Wood,
    Planks,
    Stove,
    Mushroom,
    Stew,
}

impl Item {
    // How much hunger it takes away when eaten.
    pub fn food(self) -> Option<f32> {
        match self {
            Item::Mushroom => Some(10.),
            Item::Stew => Some(40.),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Default)]
pub struct Stack {
    pub item: Item,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Hotbar {
    pub slots: [Option<Stack>; SLOTS],
    pub equipped: Option<usize>,
}

impl Hotbar {
    // For a saved bar: the equipped slot exists and each item kind has one stack.
    pub fn is_sound(&self) -> bool {
        self.equipped.is_none_or(|i| i < SLOTS)
            && self.slots.iter().enumerate().all(|(i, slot)| {
                slot.is_none_or(|stack| {
                    let mut before = self.slots[..i].iter().flatten();
                    stack.count <= MOST && before.all(|other| other.item != stack.item)
                })
            })
    }

    // Eight item kinds fit in nine slots, so a new kind always finds a free slot.
    pub fn add(&mut self, item: Item, count: u32) {
        if count == 0 {
            return;
        }
        let index = self
            .slots
            .iter()
            .position(|s| s.is_some_and(|s| s.item == item))
            .or_else(|| self.slots.iter().position(Option::is_none))
            .expect("eight item kinds fit in nine slots");
        self.slots[index]
            .get_or_insert(Stack { item, count: 0 })
            .count += count;
    }

    pub fn take(&mut self, item: Item) -> u32 {
        self.slots
            .iter_mut()
            .find(|s| s.is_some_and(|s| s.item == item))
            .and_then(Option::take)
            .map_or(0, |s| s.count)
    }

    // Takes part of a stack. The slot is empty once that was all of it.
    pub fn spend(&mut self, item: Item, count: u32) {
        for slot in &mut self.slots {
            if let Some(stack) = slot
                && stack.item == item
            {
                stack.count = stack.count.saturating_sub(count);
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
    }

    #[cfg(test)]
    pub fn count(&self, item: Item) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    // Either slot may be empty. What is held stays held wherever it moves.
    pub fn swap(&mut self, a: usize, b: usize) {
        self.slots.swap(a, b);
        if self.equipped == Some(a) {
            self.equipped = Some(b);
        } else if self.equipped == Some(b) {
            self.equipped = Some(a);
        }
    }

    pub fn equip(&mut self, index: usize) {
        assert!(index < SLOTS);
        self.equipped = Some(index);
    }

    pub fn step(&mut self, forward: bool) {
        self.equipped = Some(match (self.equipped, forward) {
            (None, true) => 0,
            (None, false) => SLOTS - 1,
            (Some(i), true) => (i + 1) % SLOTS,
            (Some(i), false) => (i + SLOTS - 1) % SLOTS,
        });
    }

    pub fn unequip(&mut self) {
        self.equipped = None;
    }

    pub fn held(&self) -> Option<Item> {
        self.slots[self.equipped?].map(|s| s.item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_stacks_then_fills_first_gap() {
        let mut hotbar = Hotbar::default();
        hotbar.add(Item::Feeder, 1);
        hotbar.add(Item::Mill, 1);
        hotbar.add(Item::Wood, 2);
        hotbar.add(Item::Wood, 3);
        assert_eq!(hotbar.count(Item::Wood), 5);
        assert_eq!(
            hotbar.slots[2],
            Some(Stack {
                item: Item::Wood,
                count: 5
            })
        );
        hotbar.take(Item::Mill);
        hotbar.add(Item::Planks, 1);
        assert_eq!(
            hotbar.slots[1],
            Some(Stack {
                item: Item::Planks,
                count: 1
            })
        );
    }

    #[test]
    fn add_zero_creates_no_stack() {
        let mut hotbar = Hotbar::default();
        hotbar.add(Item::Wood, 0);
        assert_eq!(hotbar, Hotbar::default());
    }

    #[test]
    fn take_returns_whole_stack_and_empties_slot() {
        let mut hotbar = Hotbar::default();
        hotbar.add(Item::Wood, 4);
        hotbar.equip(0);
        assert_eq!(hotbar.take(Item::Wood), 4);
        assert_eq!(hotbar.slots[0], None);
        assert_eq!(hotbar.equipped, Some(0));
        assert_eq!(hotbar.take(Item::Wood), 0);
        assert_eq!(hotbar.take(Item::Axe), 0);
    }

    #[test]
    fn spending_leaves_the_rest_and_empties_the_slot_with_the_last() {
        let mut hotbar = Hotbar::default();
        hotbar.add(Item::Wood, 3);
        hotbar.add(Item::Mushroom, 1);
        hotbar.spend(Item::Wood, 2);
        assert_eq!(hotbar.count(Item::Wood), 1);
        hotbar.spend(Item::Wood, 1);
        assert_eq!(hotbar.slots[0], None);
        assert_eq!(hotbar.count(Item::Mushroom), 1);
    }

    #[test]
    fn swapping_moves_stacks_and_keeps_the_same_item_held() {
        let mut hotbar = Hotbar::default();
        hotbar.add(Item::Axe, 1);
        hotbar.add(Item::Wood, 3);
        for (a, b) in [(0, 1), (1, 0), (0, 5), (5, 0)] {
            hotbar.equip(a);
            let held = hotbar.held();
            let (first, second) = (hotbar.slots[a], hotbar.slots[b]);
            hotbar.swap(a, b);
            assert_eq!((hotbar.slots[b], hotbar.slots[a]), (first, second));
            assert_eq!(hotbar.held(), held);
        }
        // Equipped is the other slot of the pair, or neither.
        hotbar.equip(1);
        let held = hotbar.held();
        hotbar.swap(0, 1);
        assert_eq!((hotbar.equipped, hotbar.held()), (Some(0), held));
        hotbar.swap(2, 3);
        assert_eq!(hotbar.equipped, Some(0));
    }

    #[test]
    fn stepping_wraps_both_ways() {
        let mut hotbar = Hotbar::default();
        hotbar.step(true);
        assert_eq!(hotbar.equipped, Some(0));
        hotbar.step(false);
        assert_eq!(hotbar.equipped, Some(SLOTS - 1));
        hotbar.step(true);
        assert_eq!(hotbar.equipped, Some(0));
        hotbar.unequip();
        hotbar.step(false);
        assert_eq!(hotbar.equipped, Some(SLOTS - 1));
    }

    #[test]
    fn equipping_an_empty_slot_holds_nothing() {
        let mut hotbar = Hotbar::default();
        hotbar.add(Item::Axe, 1);
        hotbar.equip(3);
        assert_eq!(hotbar.held(), None);
        hotbar.equip(0);
        assert_eq!(hotbar.held(), Some(Item::Axe));
        hotbar.unequip();
        assert_eq!(hotbar.held(), None);
    }
}
