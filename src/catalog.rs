// Everything that exists in the game and the numbers that go with it. A new resource, product,
// tool or machine is a row here and a picture in `hud::tile_of`. The rules, the drawing and the
// development tools all follow from these tables, and the compiler names each match to extend.
use bevy::reflect::{Reflect, std_traits::ReflectDefault};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
pub enum Item {
    Feeder,
    Mill,
    Stove,
    Furnace,
    Bench,
    Anvil,
    Axe,
    Pickaxe,
    BronzeSword,
    #[default]
    Wood,
    Planks,
    Stone,
    BronzeOre,
    BronzeBar,
    Mushroom,
    Stew,
    Bone,
    RawMeat,
    Hide,
    Gel,
    Roast,
    BoneClub,
    RustySword,
    HideCap,
    HideVest,
    BoneHelm,
}

// What one hit with bare hands takes from an enemy.
pub const BARE_HANDS: f32 = 1.;

// What an item is for while it is in the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Material,
    // How much hunger it takes away when eaten.
    Food(f32),
    // Swings at the sources it fits.
    Tool,
    // What one hit of it takes from an enemy.
    Weapon(f32),
    // Worn here, how much less each hit then takes from the player, and the cell of
    // `assets/delve.png` that lies over the worker. The cell is all that a new piece needs to
    // show in every outfit.
    Gear(Place, f32, u32),
    Machine(MachineKind),
}

// Where the player wears something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Head,
    Body,
}

impl Place {
    pub const ALL: [Place; 2] = [Place::Head, Place::Body];
}

impl Item {
    #[cfg(any(test, debug_assertions))]
    pub const ALL: [Item; 26] = [
        Item::Feeder,
        Item::Mill,
        Item::Stove,
        Item::Furnace,
        Item::Bench,
        Item::Anvil,
        Item::Axe,
        Item::Pickaxe,
        Item::BronzeSword,
        Item::Wood,
        Item::Planks,
        Item::Stone,
        Item::BronzeOre,
        Item::BronzeBar,
        Item::Mushroom,
        Item::Stew,
        Item::Bone,
        Item::RawMeat,
        Item::Hide,
        Item::Gel,
        Item::Roast,
        Item::BoneClub,
        Item::RustySword,
        Item::HideCap,
        Item::HideVest,
        Item::BoneHelm,
    ];

    // The name in scenarios and reports, and what it is for.
    const fn row(self) -> (&'static str, Role) {
        match self {
            Item::Feeder => ("feeder", Role::Machine(MachineKind::Feeder)),
            Item::Mill => ("mill", Role::Machine(MachineKind::Mill)),
            Item::Stove => ("stove", Role::Machine(MachineKind::Stove)),
            Item::Furnace => ("furnace", Role::Machine(MachineKind::Furnace)),
            Item::Bench => ("bench", Role::Machine(MachineKind::Bench)),
            Item::Anvil => ("anvil", Role::Machine(MachineKind::Anvil)),
            Item::Axe => ("axe", Role::Tool),
            Item::Pickaxe => ("pickaxe", Role::Tool),
            Item::BronzeSword => ("bronze-sword", Role::Weapon(4.)),
            Item::Wood => ("wood", Role::Material),
            Item::Planks => ("planks", Role::Material),
            Item::Stone => ("stone", Role::Material),
            Item::BronzeOre => ("bronze-ore", Role::Material),
            Item::BronzeBar => ("bronze-bar", Role::Material),
            Item::Mushroom => ("mushroom", Role::Food(10.)),
            Item::Stew => ("stew", Role::Food(40.)),
            Item::Bone => ("bone", Role::Material),
            // Poor food, and better from the stove.
            Item::RawMeat => ("raw-meat", Role::Food(6.)),
            Item::Hide => ("hide", Role::Material),
            Item::Gel => ("gel", Role::Material),
            Item::Roast => ("roast", Role::Food(60.)),
            Item::BoneClub => ("bone-club", Role::Weapon(2.)),
            Item::RustySword => ("rusty-sword", Role::Weapon(3.)),
            Item::HideCap => ("hide-cap", Role::Gear(Place::Head, 0.5, 30)),
            Item::HideVest => ("hide-vest", Role::Gear(Place::Body, 1., 31)),
            Item::BoneHelm => ("bone-helm", Role::Gear(Place::Head, 1., 32)),
        }
    }

    #[cfg(any(test, debug_assertions))]
    pub fn name(self) -> &'static str {
        self.row().0
    }

    pub fn role(self) -> Role {
        self.row().1
    }

    // Whether a click swings it. Only a tool does something to a source.
    pub fn swings(self) -> bool {
        self.damage().is_some()
    }

    // What one hit of it takes from an enemy. Nothing for what is not swung.
    pub fn damage(self) -> Option<f32> {
        match self.role() {
            Role::Tool => Some(1.),
            Role::Weapon(damage) => Some(damage),
            Role::Material | Role::Food(_) | Role::Gear(..) | Role::Machine(_) => None,
        }
    }

    pub fn food(self) -> Option<f32> {
        match self.role() {
            Role::Food(amount) => Some(amount),
            _ => None,
        }
    }

    // Where it is worn and how much less a hit takes then.
    pub fn gear(self) -> Option<(Place, f32)> {
        match self.role() {
            Role::Gear(place, protection, _) => Some((place, protection)),
            _ => None,
        }
    }

    // The cell that shows it on the worker.
    pub fn worn_cell(self) -> Option<u32> {
        match self.role() {
            Role::Gear(_, _, cell) => Some(cell),
            _ => None,
        }
    }

    pub fn machine(self) -> Option<MachineKind> {
        match self.role() {
            Role::Machine(kind) => Some(kind),
            _ => None,
        }
    }

    // Whether it is there in numbers, and can go on a belt.
    pub fn is_resource(self) -> bool {
        matches!(self.role(), Role::Material | Role::Food(_))
    }
}

// Something that stands on the map and breaks into loot, under the right tool or by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum SourceKind {
    #[default]
    Tree,
    Rock,
    BronzeRock,
    Mushroom,
    Branch,
    Pebble,
}

pub struct SourceSpec {
    // The name in scenarios.
    #[cfg(any(test, debug_assertions))]
    pub name: &'static str,
    // What breaks it. Without one it is harvested with E.
    pub tool: Option<Item>,
    // Hits that break it.
    pub hits: u32,
    // What comes out then.
    pub drops: &'static [(Item, u32)],
    // Seconds from the last hit until the loot pops out.
    pub breaks: f32,
    // Seconds until it is back.
    pub regrow: f32,
    // The player's centre stays this far from its centre.
    pub gap: f32,
    // The art is one tile wide and this many tall, raised this far above its tile's centre.
    pub tall: f32,
    pub rise: f32,
}

// What lies around to be gathered by hand: walked over, and back sooner than what takes a tool.
const LOOSE: SourceSpec = SourceSpec {
    #[cfg(any(test, debug_assertions))]
    name: "branch",
    tool: None,
    hits: 1,
    drops: &[(Item::Wood, 1)],
    breaks: 0.1,
    regrow: 60.,
    gap: 0.,
    tall: 1.,
    rise: 0.,
};

const ROCK: SourceSpec = SourceSpec {
    #[cfg(any(test, debug_assertions))]
    name: "rock",
    tool: Some(Item::Pickaxe),
    hits: 4,
    drops: &[(Item::Stone, 4)],
    breaks: 0.1,
    regrow: 90.,
    gap: 0.7,
    tall: 1.,
    rise: 6. / 48.,
};

impl SourceKind {
    #[cfg(any(test, debug_assertions))]
    pub const ALL: [SourceKind; 6] = [
        SourceKind::Tree,
        SourceKind::Rock,
        SourceKind::BronzeRock,
        SourceKind::Mushroom,
        SourceKind::Branch,
        SourceKind::Pebble,
    ];

    pub const fn spec(self) -> &'static SourceSpec {
        match self {
            SourceKind::Tree => &SourceSpec {
                #[cfg(any(test, debug_assertions))]
                name: "tree",
                tool: Some(Item::Axe),
                hits: 3,
                drops: &[(Item::Wood, 3)],
                breaks: 0.36,
                regrow: 40.,
                gap: 0.59,
                tall: 2.,
                rise: 23. / 48.,
            },
            SourceKind::Rock => &ROCK,
            SourceKind::BronzeRock => &SourceSpec {
                #[cfg(any(test, debug_assertions))]
                name: "bronze-rock",
                drops: &[(Item::BronzeOre, 3), (Item::Stone, 1)],
                ..ROCK
            },
            SourceKind::Mushroom => &SourceSpec {
                #[cfg(any(test, debug_assertions))]
                name: "mushroom",
                drops: &[(Item::Mushroom, 1)],
                regrow: 90.,
                ..LOOSE
            },
            SourceKind::Branch => &LOOSE,
            SourceKind::Pebble => &SourceSpec {
                #[cfg(any(test, debug_assertions))]
                name: "pebble",
                drops: &[(Item::Stone, 1)],
                ..LOOSE
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum MachineKind {
    #[default]
    Feeder,
    Mill,
    Stove,
    Furnace,
    Bench,
    Anvil,
}

// What a machine does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    // Sends whatever it holds over its belt.
    Passes,
    // Works through its recipes over time. Belts connect to it if `belt` says so.
    Processes { belt: bool },
    // A station where the player crafts from its recipes. Nothing goes in and no belt connects.
    Crafts,
}

pub struct Recipe {
    pub inputs: &'static [(Item, u32)],
    pub output: (Item, u32),
    // How long a machine works on it. Crafting is instant.
    pub seconds: f32,
}

// What the player crafts without a station.
pub const HAND_RECIPES: &[Recipe] = &[
    Recipe {
        inputs: &[(Item::Wood, 2), (Item::Stone, 2)],
        output: (Item::Axe, 1),
        seconds: 0.,
    },
    Recipe {
        inputs: &[(Item::Wood, 2), (Item::Stone, 3)],
        output: (Item::Pickaxe, 1),
        seconds: 0.,
    },
    Recipe {
        inputs: &[(Item::Wood, 8)],
        output: (Item::Bench, 1),
        seconds: 0.,
    },
];

pub struct MachineSpec {
    pub item: Item,
    pub work: Work,
    pub recipes: &'static [Recipe],
}

impl MachineKind {
    #[cfg(test)]
    pub const ALL: [MachineKind; 6] = [
        MachineKind::Feeder,
        MachineKind::Mill,
        MachineKind::Stove,
        MachineKind::Furnace,
        MachineKind::Bench,
        MachineKind::Anvil,
    ];

    pub const fn spec(self) -> &'static MachineSpec {
        match self {
            MachineKind::Feeder => &MachineSpec {
                item: Item::Feeder,
                work: Work::Passes,
                recipes: &[],
            },
            MachineKind::Mill => &MachineSpec {
                item: Item::Mill,
                work: Work::Processes { belt: true },
                recipes: &[Recipe {
                    inputs: &[(Item::Wood, 1)],
                    output: (Item::Planks, 2),
                    seconds: 2.,
                }],
            },
            MachineKind::Stove => &MachineSpec {
                item: Item::Stove,
                work: Work::Processes { belt: false },
                recipes: &[
                    Recipe {
                        inputs: &[(Item::Wood, 1), (Item::Mushroom, 1)],
                        output: (Item::Stew, 1),
                        seconds: 5.,
                    },
                    Recipe {
                        inputs: &[(Item::Wood, 1), (Item::RawMeat, 1)],
                        output: (Item::Roast, 1),
                        seconds: 5.,
                    },
                ],
            },
            MachineKind::Furnace => &MachineSpec {
                item: Item::Furnace,
                work: Work::Processes { belt: true },
                recipes: &[Recipe {
                    inputs: &[(Item::BronzeOre, 1)],
                    output: (Item::BronzeBar, 1),
                    seconds: 3.,
                }],
            },
            MachineKind::Bench => &MachineSpec {
                item: Item::Bench,
                work: Work::Crafts,
                recipes: &[
                    Recipe {
                        inputs: &[(Item::Wood, 4), (Item::Stone, 10)],
                        output: (Item::Furnace, 1),
                        seconds: 0.,
                    },
                    Recipe {
                        inputs: &[(Item::Wood, 4), (Item::Stone, 6)],
                        output: (Item::Stove, 1),
                        seconds: 0.,
                    },
                    Recipe {
                        inputs: &[(Item::BronzeBar, 5)],
                        output: (Item::Anvil, 1),
                        seconds: 0.,
                    },
                    Recipe {
                        inputs: &[(Item::Bone, 3), (Item::Wood, 1)],
                        output: (Item::BoneClub, 1),
                        seconds: 0.,
                    },
                    Recipe {
                        inputs: &[(Item::Hide, 2), (Item::Gel, 1)],
                        output: (Item::HideCap, 1),
                        seconds: 0.,
                    },
                    Recipe {
                        inputs: &[(Item::Hide, 4), (Item::Gel, 2)],
                        output: (Item::HideVest, 1),
                        seconds: 0.,
                    },
                ],
            },
            MachineKind::Anvil => &MachineSpec {
                item: Item::Anvil,
                work: Work::Crafts,
                recipes: &[Recipe {
                    inputs: &[(Item::BronzeBar, 3), (Item::Wood, 2)],
                    output: (Item::BronzeSword, 1),
                    seconds: 0.,
                }],
            },
        }
    }

    // The recipes it works through by itself. What a station crafts is made by the player.
    pub fn processed(self) -> &'static [Recipe] {
        match self.spec().work {
            Work::Processes { .. } => self.spec().recipes,
            Work::Passes | Work::Crafts => &[],
        }
    }

    // The recipes the player crafts from at it.
    pub fn crafted(self) -> &'static [Recipe] {
        match self.spec().work {
            Work::Crafts => self.spec().recipes,
            Work::Passes | Work::Processes { .. } => &[],
        }
    }

    // Whether bare hands take it apart: what they can make. Before there is a pickaxe, it could
    // otherwise shut the player in for good.
    pub fn is_handmade(self) -> bool {
        HAND_RECIPES.iter().any(|r| r.output.0 == self.spec().item)
    }

    // The processed recipe that makes this. Its output names it within the list.
    pub fn recipe_for(self, output: Item) -> Option<&'static Recipe> {
        let mut recipes = self.processed().iter();
        recipes.find(|r| r.output.0 == output)
    }

    pub fn feeds_belts(self) -> bool {
        match self.spec().work {
            Work::Passes => true,
            Work::Processes { .. } | Work::Crafts => false,
        }
    }

    pub fn takes_belts(self) -> bool {
        match self.spec().work {
            Work::Passes => false,
            Work::Processes { belt } => belt,
            Work::Crafts => false,
        }
    }

    // What the recipes it works through need, each item once.
    pub fn inputs(self) -> impl Iterator<Item = Item> {
        ingredients(self.processed())
    }

    // What can go in. A feeder passes on any resource.
    pub fn accepts(self, item: Item) -> bool {
        match self.spec().work {
            Work::Passes => item.is_resource(),
            Work::Processes { .. } => self.inputs().any(|i| i == item),
            Work::Crafts => false,
        }
    }
}

// What these recipes need, each item once.
fn ingredients(recipes: &[Recipe]) -> impl Iterator<Item = Item> {
    let all = move || recipes.iter().flat_map(|r| r.inputs).map(|i| i.0);
    all()
        .enumerate()
        .filter(move |&(n, item)| all().take(n).all(|earlier| earlier != item))
        .map(|(_, item)| item)
}

// Something that lives on the map and is no friend of the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum EnemyKind {
    #[default]
    Slime,
    Boar,
    Goblin,
    Wolf,
    Skeleton,
}

// What an enemy may leave behind. Each of its drops is rolled by itself.
pub struct Drop {
    pub item: Item,
    // From 0 for never to 1 for always.
    pub chance: f32,
    // How many, each number as likely as the others.
    pub min: u32,
    pub max: u32,
}

const fn one(item: Item, chance: f32) -> Drop {
    Drop {
        item,
        chance,
        min: 1,
        max: 1,
    }
}

// Prototype numbers. Distances are in tiles and speeds in tiles per second.
pub struct EnemySpec {
    // The name in scenarios.
    #[cfg(any(test, debug_assertions))]
    pub name: &'static str,
    pub health: f32,
    // What one hit of it takes from the player.
    pub damage: f32,
    // How far it hits.
    pub reach: f32,
    // Seconds that it shows an attack before it lands, and that it rests afterwards.
    pub wind_up: f32,
    pub rest: f32,
    // At full speed, which a wandering one does not use.
    pub speed: f32,
    // From how far it notices the player.
    pub sight: f32,
    // Whether it leaves the player alone until it is hit.
    pub neutral: bool,
    // It neither appears nor walks closer to the start than this.
    pub ring: f32,
    // Most alive at once.
    pub cap: usize,
    pub drops: &'static [Drop],
}

impl EnemyKind {
    pub const ALL: [EnemyKind; 5] = [
        EnemyKind::Slime,
        EnemyKind::Boar,
        EnemyKind::Goblin,
        EnemyKind::Wolf,
        EnemyKind::Skeleton,
    ];

    pub const fn spec(self) -> &'static EnemySpec {
        match self {
            EnemyKind::Slime => &EnemySpec {
                #[cfg(any(test, debug_assertions))]
                name: "slime",
                health: 3.,
                damage: 1.,
                reach: 0.8,
                wind_up: 0.55,
                rest: 0.9,
                speed: 1.8,
                sight: 4.,
                neutral: false,
                ring: 7.,
                cap: 7,
                drops: const { &[one(Item::Gel, 1.)] },
            },
            EnemyKind::Boar => &EnemySpec {
                #[cfg(any(test, debug_assertions))]
                name: "boar",
                health: 6.,
                damage: 2.,
                reach: 0.9,
                wind_up: 0.5,
                rest: 0.8,
                speed: 3.6,
                sight: 6.,
                neutral: true,
                ring: 10.,
                cap: 5,
                drops: const {
                    &[
                        Drop {
                            item: Item::RawMeat,
                            chance: 1.,
                            min: 1,
                            max: 2,
                        },
                        one(Item::Hide, 0.35),
                    ]
                },
            },
            EnemyKind::Goblin => &EnemySpec {
                #[cfg(any(test, debug_assertions))]
                name: "goblin",
                health: 6.,
                damage: 2.,
                reach: 1.7,
                wind_up: 0.6,
                rest: 0.8,
                speed: 3.,
                sight: 6.,
                neutral: false,
                ring: 13.,
                cap: 5,
                drops: const {
                    &[
                        one(Item::Mushroom, 0.5),
                        one(Item::Hide, 0.4),
                        one(Item::HideCap, 0.1),
                    ]
                },
            },
            EnemyKind::Wolf => &EnemySpec {
                #[cfg(any(test, debug_assertions))]
                name: "wolf",
                health: 5.,
                damage: 2.,
                reach: 0.9,
                wind_up: 0.45,
                rest: 0.7,
                speed: 4.2,
                sight: 9.,
                neutral: false,
                ring: 16.,
                cap: 5,
                drops: const { &[one(Item::RawMeat, 0.7), one(Item::Hide, 0.7)] },
            },
            EnemyKind::Skeleton => &EnemySpec {
                #[cfg(any(test, debug_assertions))]
                name: "skeleton",
                health: 8.,
                damage: 3.,
                reach: 1.2,
                wind_up: 0.6,
                rest: 1.,
                speed: 2.,
                sight: 6.,
                neutral: false,
                ring: 19.,
                cap: 5,
                drops: const {
                    &[
                        Drop {
                            item: Item::Bone,
                            chance: 1.,
                            min: 1,
                            max: 2,
                        },
                        one(Item::RustySword, 0.12),
                        one(Item::BoneHelm, 0.08),
                    ]
                },
            },
        }
    }
}

// Checked while compiling: every enemy can do something, and the stronger ones live farther out.
const _: () = {
    let mut i = 0;
    while i < EnemyKind::ALL.len() {
        let spec = EnemyKind::ALL[i].spec();
        assert!(spec.health > 0. && spec.damage > 0. && spec.speed > 0. && spec.cap > 0);
        assert!(spec.reach > 0. && spec.sight > spec.reach);
        assert!(spec.wind_up > 0. && spec.rest > 0.);
        assert!(i == 0 || spec.ring > EnemyKind::ALL[i - 1].spec().ring);
        i += 1;
    }
};

// Some of one item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Default)]
pub struct Stack {
    pub item: Item,
    pub count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::reflect::{Typed, enums::EnumInfo};
    use std::collections::HashSet;

    fn kinds<T: Typed>() -> usize {
        let info: &EnumInfo = T::type_info().as_enum().unwrap();
        info.variant_len()
    }

    #[test]
    fn the_lists_hold_every_kind() {
        assert_eq!(Item::ALL.len(), kinds::<Item>());
        assert_eq!(SourceKind::ALL.len(), kinds::<SourceKind>());
        assert_eq!(MachineKind::ALL.len(), kinds::<MachineKind>());
        assert_eq!(EnemyKind::ALL.len(), kinds::<EnemyKind>());
    }

    // Walks the tables from what bare hands can gather to all that follows from it, so that no
    // later content is out of anybody's reach.
    #[test]
    fn everything_can_be_obtained_from_empty_hands() {
        let mut known = HashSet::new();
        loop {
            let before = known.len();
            let has = |item: &Item| known.contains(item);
            let sources = SourceKind::ALL.map(SourceKind::spec);
            let sources = sources
                .into_iter()
                .filter(|s| s.tool.is_none_or(|t| has(&t)));
            let gathered = sources.flat_map(|s| s.drops).map(|d| d.0);
            let stations = MachineKind::ALL.map(MachineKind::spec).into_iter();
            let stations = stations.filter(|m| has(&m.item)).flat_map(|m| m.recipes);
            // Bare hands hurt every enemy.
            let loot = EnemyKind::ALL.iter().flat_map(|k| k.spec().drops);
            let gathered = gathered.chain(loot.map(|d| d.item));
            let made = HAND_RECIPES.iter().chain(stations);
            let made = made.filter(|r| r.inputs.iter().all(|i| has(&i.0)));
            let found: Vec<Item> = gathered.chain(made.map(|r| r.output.0)).collect();
            known.extend(found);
            if known.len() == before {
                break;
            }
        }
        let missing: Vec<Item> = Item::ALL
            .into_iter()
            .filter(|i| !known.contains(i))
            .collect();
        // A new game has no belts yet, and nothing uses planks.
        assert_eq!(missing, [Item::Feeder, Item::Mill, Item::Planks]);
    }

    #[test]
    fn a_shared_ingredient_is_named_once() {
        let recipes = [
            Recipe {
                inputs: &[(Item::Wood, 1), (Item::Stone, 2)],
                output: (Item::Planks, 1),
                seconds: 1.,
            },
            Recipe {
                inputs: &[(Item::BronzeOre, 1), (Item::Wood, 3)],
                output: (Item::BronzeBar, 1),
                seconds: 1.,
            },
        ];
        let named: Vec<Item> = ingredients(&recipes).collect();
        assert_eq!(named, [Item::Wood, Item::Stone, Item::BronzeOre]);
    }

    #[test]
    fn the_tables_agree_with_each_other() {
        let names: HashSet<_> = Item::ALL.iter().map(|i| i.name()).collect();
        assert_eq!(names.len(), Item::ALL.len());
        // What every list needs, and whether it is crafted or processed.
        let check = |list: &[Recipe], crafted: bool, of: &str| {
            let outputs: HashSet<_> = list.iter().map(|r| r.output.0.name()).collect();
            assert_eq!(outputs.len(), list.len(), "{of}");
            for recipe in list {
                assert!(recipe.output.1 > 0);
                assert!(recipe.inputs.iter().all(|i| i.1 > 0 && i.0.is_resource()));
                if crafted {
                    assert_eq!(recipe.seconds, 0., "{of}");
                } else {
                    assert!(recipe.seconds > 0., "{of}");
                    assert!(recipe.output.0.is_resource(), "{of}");
                }
            }
        };
        assert!(!HAND_RECIPES.is_empty());
        check(HAND_RECIPES, true, "hands");
        for kind in MachineKind::ALL {
            assert_eq!(kind.spec().item.machine(), Some(kind));
            let recipes = kind.spec().recipes;
            match kind.spec().work {
                Work::Passes => assert!(recipes.is_empty(), "{kind:?}"),
                Work::Processes { .. } | Work::Crafts => assert!(!recipes.is_empty(), "{kind:?}"),
            }
            check(
                recipes,
                kind.spec().work == Work::Crafts,
                &format!("{kind:?}"),
            );
        }
        // A scenario line starts with the name of an enemy, a source or an item.
        for name in EnemyKind::ALL.map(|k| k.spec().name) {
            assert!(!names.contains(name), "{name}");
            assert!(SourceKind::ALL.iter().all(|k| k.spec().name != name));
        }
        for kind in EnemyKind::ALL {
            let drops = kind.spec().drops;
            assert!(!drops.is_empty(), "{kind:?}");
            for drop in drops {
                let of = format!("{kind:?} {:?}", drop.item);
                assert!(drop.chance > 0. && drop.chance <= 1., "{of}");
                assert!(drop.min >= 1 && drop.min <= drop.max, "{of}");
            }
        }
        for item in Item::ALL {
            let Some((_, protection)) = item.gear() else {
                continue;
            };
            assert!(protection > 0., "{item:?}");
            // It is there for its own sake: not swung, eaten or sent over a belt.
            assert!(!item.swings() && item.food().is_none() && !item.is_resource());
        }
        for kind in SourceKind::ALL {
            let spec = kind.spec();
            assert!(spec.hits > 0 && !spec.drops.is_empty());
            match spec.tool {
                Some(tool) => assert_eq!(tool.role(), Role::Tool, "{kind:?}"),
                // By hand it takes one press, and nobody bumps into it.
                None => assert_eq!((spec.hits, spec.gap), (1, 0.), "{kind:?}"),
            }
        }
    }
}
