// The machines and the belts between them. Every machine follows the same rules: it takes what
// its recipe in the catalog needs, works on it and keeps what it made until somebody collects.
use crate::catalog::{Item, MachineKind, Recipe, Stack};
use crate::hotbar::{Hotbar, MOST};
use crate::simulation::{MACHINE_HITS, MACHINE_RISE, MACHINE_SETTLES, MACHINE_SPAN, Point};
use bevy::reflect::{Reflect, std_traits::ReflectDefault};
use std::collections::VecDeque;

pub const STEP: f32 = 1. / 64.;
pub const TICKS_PER_TILE: usize = 40;

// Both ends are machines.
#[derive(Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Route(pub Vec<Point>);

impl Route {
    pub fn len(&self) -> usize {
        self.0.len().saturating_sub(2)
    }

    pub fn ends(&self) -> Option<[Point; 2]> {
        Some([*self.0.first()?, *self.0.last()?])
    }

    // The tiles with a belt on them.
    pub fn tiles(&self) -> &[Point] {
        self.0.get(1..=self.len()).unwrap_or_default()
    }

    // From tile to neighbouring tile, and never over the same one twice.
    pub fn is_connected(&self) -> bool {
        self.0.len() > 2
            && self.0.windows(2).all(|p| p[0].distance(p[1]) == 1.)
            && (0..self.0.len()).all(|i| !self.0[..i].contains(&self.0[i]))
    }

    pub fn pose(&self, travel: f32) -> (Point, f32) {
        let distance = travel + 0.5;
        let i = distance as usize;
        let (a, b) = (self.0[i], self.0[i + 1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = distance - i as f32;
        (Point(a.0 + dx * t, a.1 + dy * t), dy.atan2(dx))
    }

    pub fn is_junction(&self, i: usize) -> bool {
        i < self.len() && self.pose(i as f32).1 != self.pose(i as f32 + 0.5).1
    }
}

// What waits in a machine, a stack for each kind. The one that came first is at the front.
#[derive(Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Stock(Vec<Stack>);

impl Stock {
    pub fn count(&self, item: Item) -> u32 {
        let stack = self.0.iter().find(|s| s.item == item);
        stack.map_or(0, |s| s.count)
    }

    pub fn stacks(&self) -> &[Stack] {
        &self.0
    }

    pub fn add(&mut self, item: Item, count: u32) {
        match self.0.iter_mut().find(|s| s.item == item) {
            Some(stack) => stack.count += count,
            None if count > 0 => self.0.push(Stack { item, count }),
            None => {}
        }
    }

    pub fn remove(&mut self, item: Item, count: u32) {
        if let Some(stack) = self.0.iter_mut().find(|s| s.item == item) {
            stack.count -= count;
        }
        self.0.retain(|s| s.count > 0);
    }
}

// The first recipe in the list for which everything is there.
fn choose<'a>(recipes: &'a [Recipe], stock: &Stock) -> Option<&'a Recipe> {
    let has = |&(item, count): &(Item, u32)| stock.count(item) >= count;
    recipes.iter().find(|r| r.inputs.iter().all(has))
}

// What to take from the bar so that, together with what waits in the machine, it makes up
// complete rounds and nothing more. The first recipe takes what it can, the next one what is left.
pub fn whole_rounds(recipes: &[Recipe], stock: &Stock, bar: &Hotbar) -> Stock {
    let (mut stock, mut bar, mut load) = (stock.clone(), bar.clone(), Stock::default());
    for recipe in recipes {
        let have = |&(item, count): &(Item, u32)| (stock.count(item) + bar.count(item)) / count;
        let rounds = recipe.inputs.iter().map(have).min().unwrap_or(0);
        for &(item, count) in recipe.inputs {
            let needed = rounds * count;
            let waiting = needed.min(stock.count(item));
            stock.remove(item, waiting);
            bar.spend(item, needed - waiting);
            load.add(item, needed - waiting);
        }
    }
    load
}

#[derive(Clone, Debug, Default, Reflect)]
#[reflect(Default)]
pub struct Machine {
    // Given out by the factory and never again, so whatever refers to a machine cannot end up
    // with another one.
    pub id: u32,
    pub kind: MachineKind,
    pub at: Point,
    pub stock: Stock,
    // The output of the recipe it works on, whose inputs have left the stock.
    pub working: Option<Item>,
    pub elapsed: f32,
    // Finished products.
    pub ready: Stock,
    // Hits taken from the tool that takes it apart.
    pub hits: u32,
    // Seconds until it has settled and those hits no longer count.
    pub settles: f32,
}

impl Machine {
    // The recipe it works on.
    fn recipe(&self) -> Option<&'static Recipe> {
        self.kind.recipe_for(self.working?)
    }

    // From 0 to 1 while it works.
    pub fn progress(&self) -> f32 {
        self.recipe().map_or(0., |r| self.elapsed / r.seconds)
    }

    // Everything that goes with it when it is taken apart: itself, what waits in it, what it
    // made and what went into the round it works on.
    pub fn contents(&self) -> Stock {
        let mut all = Stock::default();
        all.add(self.kind.spec().item, 1);
        let held = self.stock.stacks().iter().chain(self.ready.stacks());
        let inputs = self.recipe().into_iter().flat_map(|r| r.inputs);
        let held = held.map(|s| (s.item, s.count)).chain(inputs.copied());
        for (item, count) in held {
            all.add(item, count);
        }
        all
    }

    // Whether its sprite covers this point.
    pub fn drawn_over(&self, p: Point) -> bool {
        let half = MACHINE_SPAN / 2.;
        (p.0 - self.at.0).abs() <= half && (p.1 - self.at.1 - MACHINE_RISE).abs() <= half
    }

    // Starts on the next round if everything for one is there.
    pub fn start(&mut self) {
        if self.working.is_some() {
            return;
        }
        if let Some(recipe) = choose(self.kind.processed(), &self.stock) {
            for &(item, count) in recipe.inputs {
                self.stock.remove(item, count);
            }
            self.working = Some(recipe.output.0);
        }
    }

    fn step(&mut self) {
        self.settles = (self.settles - STEP).max(0.);
        if self.settles == 0. {
            self.hits = 0;
        }
        if let Some(recipe) = self.recipe() {
            self.elapsed += STEP;
            if self.elapsed >= recipe.seconds {
                self.ready.add(recipe.output.0, recipe.output.1);
                self.working = None;
                self.elapsed = 0.;
            }
        }
        self.start();
    }

    // Whether some recipe lacks this item for a round, and the next round starts within `lead`
    // seconds.
    fn wants(&self, item: Item, lead: f32) -> bool {
        let soon = self
            .recipe()
            .is_none_or(|r| r.seconds - self.elapsed < lead);
        let mut inputs = self.kind.processed().iter().flat_map(|r| r.inputs);
        soon && inputs.any(|&(i, count)| i == item && self.stock.count(item) < count)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Cargo {
    pub item: Item,
    // Distance from the exit of the feeder.
    pub ticks: usize,
}

#[derive(Clone, Debug, Default, Reflect)]
#[reflect(Default)]
pub struct Belt {
    // The ids of the machines at its ends.
    pub from: u32,
    pub to: u32,
    pub route: Route,
    // Front first.
    pub cargo: VecDeque<Cargo>,
    phase_ticks: usize,
}

impl Belt {
    pub fn cargo_pose(&self, index: usize) -> Option<(Point, f32)> {
        let ticks = self.cargo.get(index)?.ticks;
        Some(self.route.pose(ticks as f32 / TICKS_PER_TILE as f32))
    }

    pub fn visible_cargo_pose(&self, index: usize) -> Option<(Point, f32)> {
        let tile = self.cargo.get(index)?.ticks / TICKS_PER_TILE;
        if self.route.is_junction(tile) {
            return None;
        }
        self.cargo_pose(index)
    }

    pub fn travel(&self) -> f32 {
        self.phase_ticks as f32 / TICKS_PER_TILE as f32
    }

    // Takes what has waited longest, once there is space.
    fn feed(&mut self, from: &mut Machine) {
        if self.cargo.back().is_some_and(|c| c.ticks < TICKS_PER_TILE) {
            return;
        }
        if let Some(&Stack { item, .. }) = from.stock.stacks().first() {
            from.stock.remove(item, 1);
            self.cargo.push_back(Cargo { item, ticks: 0 });
        }
    }

    // Returns cargo that the machine at the end has no use for. It leaves the belt at the last
    // tile, so it never holds up what comes after it.
    fn step(&mut self, from: &mut Machine, to: &mut Machine) -> Option<Item> {
        let end = self.route.len() * TICKS_PER_TILE;
        let last_center = end - TICKS_PER_TILE / 2;
        // Queue at tile centers. Release the final half-tile just in time for the next round,
        // so nothing waits halfway inside the machine.
        let lead = (end - last_center) as f32 * STEP;
        let front = self.cargo.front();
        let wanted = front.is_some_and(|c| to.wants(c.item, lead));
        let mut limit = if wanted { end } else { last_center };
        // Empty belts run freely. A queue can still close gaps behind what has stopped.
        let mut animate = self.cargo.is_empty();
        for Cargo { ticks, .. } in &mut self.cargo {
            if *ticks < limit {
                *ticks += 1;
                animate = true;
            }
            limit = ticks.saturating_sub(TICKS_PER_TILE);
        }
        if animate {
            self.phase_ticks = (self.phase_ticks + 1) % TICKS_PER_TILE;
        }
        if let Some(&Cargo { item, ticks }) = self.cargo.front()
            && ticks == end
            && to.wants(item, 0.)
        {
            self.cargo.pop_front();
            to.stock.add(item, 1);
            to.start();
        }
        let refused = self
            .cargo
            .pop_front_if(|c| c.ticks >= last_center && !to.kind.accepts(c.item));
        self.feed(from);
        refused.map(|c| c.item)
    }
}

#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Factory {
    // In the order they were placed.
    pub machines: Vec<Machine>,
    // At most one at each machine.
    pub belts: Vec<Belt>,
    // The id of the next machine.
    next_id: u32,
    remainder: f32,
}

// Where the machine with this id is in the list.
fn index_of(machines: &[Machine], id: u32) -> Option<usize> {
    machines.iter().position(|m| m.id == id)
}

impl Factory {
    #[cfg(any(test, debug_assertions))]
    pub fn find(&self, kind: MachineKind) -> Option<u32> {
        self.machines.iter().find(|m| m.kind == kind).map(|m| m.id)
    }

    #[cfg(test)]
    pub fn machine(&self, kind: MachineKind) -> Option<&Machine> {
        self.machines.iter().find(|m| m.kind == kind)
    }

    pub fn get(&self, id: u32) -> Option<&Machine> {
        self.machines.iter().find(|m| m.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Machine> {
        self.machines.iter_mut().find(|m| m.id == id)
    }

    pub fn machine_at(&self, p: Point) -> Option<u32> {
        self.machines.iter().find(|m| m.at == p).map(|m| m.id)
    }

    // The belt that starts or ends at a machine.
    pub fn belt_at(&self, machine: u32) -> Option<&Belt> {
        let mut belts = self.belts.iter();
        belts.find(|b| b.from == machine || b.to == machine)
    }

    // Every tile with a machine or a belt on it.
    pub fn tiles(&self) -> impl Iterator<Item = Point> {
        let machines = self.machines.iter().map(|m| m.at);
        machines.chain(self.belts.iter().flat_map(|b| b.route.tiles()).copied())
    }

    pub fn covers(&self, p: Point) -> bool {
        self.tiles().any(|tile| tile == p)
    }

    // The machines that a belt from or to this one can connect with.
    pub fn partners(&self, machine: u32) -> Vec<Point> {
        let fits = |a: MachineKind, b: MachineKind| a.feeds_belts() && b.takes_belts();
        let Some(&Machine { kind, .. }) = self.get(machine) else {
            return vec![];
        };
        let partners = self.machines.iter();
        partners
            .filter(|m| fits(kind, m.kind) || fits(m.kind, kind))
            .map(|m| m.at)
            .collect()
    }

    pub fn place(&mut self, kind: MachineKind, at: Point) {
        self.machines.push(Machine {
            id: self.next_id,
            kind,
            at,
            ..Machine::default()
        });
        self.next_id = self.next_id.wrapping_add(1);
    }

    // Cuts its belt as well, and hands over the machine with all that it holds.
    pub fn remove(&mut self, machine: u32) -> Option<Machine> {
        self.cut(|belt| belt.from == machine || belt.to == machine);
        let i = index_of(&self.machines, machine)?;
        Some(self.machines.remove(i))
    }

    // Removes belts. What was on them goes back where it came from.
    fn cut(&mut self, which: impl Fn(&Belt) -> bool) {
        for belt in self.belts.extract_if(.., |b| which(b)) {
            if let Some(i) = index_of(&self.machines, belt.from) {
                for cargo in belt.cargo {
                    self.machines[i].stock.add(cargo.item, 1);
                }
            }
        }
    }

    // Lays a belt along a route that fits, in place of the one that either machine had.
    pub fn connect(&mut self, from: u32, to: u32, route: Route) {
        self.cut(|belt| belt.from == from || belt.to == to);
        self.belts.push(Belt {
            from,
            to,
            route,
            ..Belt::default()
        });
        self.feed();
    }

    // Lets new stock onto the belts at once.
    pub fn feed(&mut self) {
        for belt in &mut self.belts {
            if let Some(from) = index_of(&self.machines, belt.from) {
                belt.feed(&mut self.machines[from]);
            }
        }
    }

    // Returns what fell off the belts: each item, and the belt it was on.
    pub fn advance(&mut self, dt: f32) -> Vec<(Item, usize)> {
        let mut refused = vec![];
        self.remainder += dt;
        while self.remainder >= STEP {
            self.remainder -= STEP;
            for machine in &mut self.machines {
                machine.step();
            }
            for (i, belt) in self.belts.iter_mut().enumerate() {
                if let [Some(from), Some(to)] =
                    [belt.from, belt.to].map(|id| index_of(&self.machines, id))
                    && let Ok([from, to]) = self.machines.get_disjoint_mut([from, to])
                    && let Some(item) = belt.step(from, to)
                {
                    refused.push((item, i));
                }
            }
        }
        refused
    }

    // Whether some machine has had this id, even if it is gone.
    pub fn has_given(&self, id: u32) -> bool {
        id < self.next_id
    }

    // Whether a player could have built this. See `Game::is_sound`.
    pub fn is_sound(&self) -> bool {
        // `advance` would take very long to work off a large remainder.
        (0. ..1.).contains(&self.remainder)
            && self.machines.iter().enumerate().all(|(i, m)| {
                // Each kind in one stack, and only of what belongs there.
                let holds = |stock: &Stock, belongs: &dyn Fn(Item) -> bool| {
                    stock.0.iter().enumerate().all(|(i, s)| {
                        s.count <= MOST
                            && belongs(s.item)
                            && stock.0[..i].iter().all(|o| o.item != s.item)
                    })
                };
                let running = m.recipe();
                let seconds = running.map_or(STEP, |r| r.seconds);
                let mut before = self.machines[..i].iter();
                m.at.is_tile()
                    && self.has_given(m.id)
                    && m.hits < MACHINE_HITS
                    && (0. ..=MACHINE_SETTLES).contains(&m.settles)
                    && before.all(|o| o.id != m.id && o.at.distance(m.at) >= 2.)
                    && holds(&m.stock, &|item| m.kind.accepts(item))
                    && holds(&m.ready, &|item| m.kind.recipe_for(item).is_some())
                    && m.working.is_none_or(|_| running.is_some())
                    && (0. ..seconds).contains(&m.elapsed)
            })
            && self.belts.iter().enumerate().all(|(i, belt)| {
                let ends = [belt.from, belt.to].map(|id| self.get(id));
                let [Some(from), Some(to)] = ends else {
                    return false;
                };
                let tiles = belt.route.tiles();
                let end = belt.route.len() * TICKS_PER_TILE;
                from.kind.feeds_belts()
                    && to.kind.takes_belts()
                    && belt.route.ends() == Some([from.at, to.at])
                    && belt.route.is_connected()
                    && tiles.iter().all(|t| t.is_tile())
                    && self.machines.iter().all(|m| !tiles.contains(&m.at))
                    && self.belts[..i].iter().all(|other| {
                        other.to != belt.to
                            && other.from != belt.from
                            && !other.route.tiles().iter().any(|t| tiles.contains(t))
                    })
                    && belt
                        .cargo
                        .iter()
                        .all(|c| c.ticks <= end && c.item.is_resource())
                    && belt.phase_ticks < TICKS_PER_TILE
            })
    }
}

#[cfg(test)]
pub const FEEDER: Point = Point(-3., 0.);
#[cfg(test)]
pub const MACHINE: Point = Point(3., 2.);
// Has a turn to each side.
#[cfg(test)]
pub const ROUTE: &[Point] = &[
    Point(-3., 0.),
    Point(-2., 0.),
    Point(-1., 0.),
    Point(0., 0.),
    Point(0., 1.),
    Point(0., 2.),
    Point(1., 2.),
    Point(2., 2.),
    Point(3., 2.),
];
#[cfg(test)]
pub const BELT_LEN: usize = ROUTE.len() - 2;
#[cfg(test)]
pub fn test_route() -> Route {
    Route(ROUTE.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    const END: usize = TICKS_PER_TILE * BELT_LEN;
    const LAST_CENTER: usize = END - TICKS_PER_TILE / 2;

    // A feeder with some wood, connected to a mill.
    fn line(wood: u32) -> Factory {
        let mut factory = Factory::default();
        factory.place(MachineKind::Feeder, FEEDER);
        factory.place(MachineKind::Mill, MACHINE);
        factory.machines[0].stock.add(Item::Wood, wood);
        factory.connect(0, 1, test_route());
        factory
    }

    #[test]
    fn belt_follows_both_turns_without_jumps() {
        let mut factory = line(1);
        let mut previous = factory.belts[0].cargo_pose(0).unwrap();
        for tick in 1..END {
            factory.advance(STEP);
            let pose = factory.belts[0].cargo_pose(0).unwrap();
            assert!(pose.0.distance(previous.0) <= 1. / TICKS_PER_TILE as f32 + 1e-6);
            assert!(pose.0.0 == previous.0.0 || pose.0.1 == previous.0.1);
            if pose.1 != previous.1 {
                assert_eq!((pose.1 - previous.1).abs(), std::f32::consts::FRAC_PI_2);
                assert!(matches!(pose.0, Point(0., 0.) | Point(0., 2.)));
            }
            if tick == TICKS_PER_TILE * 3 + TICKS_PER_TILE / 2 {
                assert_eq!(pose, (Point(0., 1.), std::f32::consts::FRAC_PI_2));
            }
            previous = pose;
        }
        assert_eq!(test_route().pose(BELT_LEN as f32), (Point(2.5, 2.), 0.));
    }

    #[test]
    fn arrows_pause_only_when_all_cargo_stops_and_resume_in_phase() {
        let mut factory = line(0);
        let cycle = MachineKind::Mill.spec().recipes[0].seconds;
        factory.machines[1].working = Some(Item::Planks);
        let wood = |ticks| Cargo {
            item: Item::Wood,
            ticks,
        };
        factory.belts[0].cargo = [LAST_CENTER, LAST_CENTER - TICKS_PER_TILE - 1]
            .map(wood)
            .into();
        factory.advance(STEP);
        assert_eq!(factory.belts[0].phase_ticks, 1);
        for _ in 0..TICKS_PER_TILE * 2 {
            factory.advance(STEP);
            assert_eq!(factory.belts[0].phase_ticks, 1);
        }
        let left = cycle - factory.machines[1].elapsed;
        factory.advance(left - (END - LAST_CENTER) as f32 * STEP);
        assert_eq!(factory.belts[0].phase_ticks, 1);
        factory.advance(STEP);
        assert_eq!(factory.belts[0].cargo[0], wood(LAST_CENTER + 1));
        assert_eq!(factory.belts[0].phase_ticks, 2);
    }

    #[test]
    fn the_first_recipe_with_everything_there_is_chosen() {
        let recipes = [
            Recipe {
                inputs: &[(Item::BronzeOre, 2)],
                output: (Item::BronzeBar, 1),
                seconds: 1.,
            },
            Recipe {
                inputs: &[(Item::Wood, 1)],
                output: (Item::Planks, 1),
                seconds: 1.,
            },
        ];
        let chosen = |stock: &[(Item, u32)]| {
            let mut held = Stock::default();
            for &(item, count) in stock {
                held.add(item, count);
            }
            choose(&recipes, &held).map(|r| r.output.0)
        };
        assert_eq!(chosen(&[]), None);
        assert_eq!(chosen(&[(Item::BronzeOre, 1)]), None);
        let one_ore = [(Item::BronzeOre, 1), (Item::Wood, 1)];
        assert_eq!(chosen(&one_ore), Some(Item::Planks));
        // With everything for both, the list decides.
        let both = [(Item::Wood, 1), (Item::BronzeOre, 2)];
        assert_eq!(chosen(&both), Some(Item::BronzeBar));
    }

    #[test]
    fn only_complete_rounds_are_taken_from_the_bar() {
        let recipes = [
            Recipe {
                inputs: &[(Item::Wood, 2), (Item::Stone, 1)],
                output: (Item::Planks, 1),
                seconds: 1.,
            },
            Recipe {
                inputs: &[(Item::Wood, 1), (Item::Mushroom, 1)],
                output: (Item::Stew, 1),
                seconds: 1.,
            },
        ];
        let loaded = |waiting: &[(Item, u32)], carried: &[(Item, u32)]| {
            let mut stock = Stock::default();
            for &(item, count) in waiting {
                stock.add(item, count);
            }
            let mut bar = Hotbar::default();
            for &(item, count) in carried {
                bar.add(item, count);
            }
            let load = whole_rounds(&recipes, &stock, &bar);
            [Item::Wood, Item::Stone, Item::Mushroom].map(|item| load.count(item))
        };
        assert_eq!(loaded(&[], &[(Item::Wood, 9)]), [0, 0, 0]);
        // The stone allows two rounds, and one wood is left over.
        let carried = [(Item::Wood, 5), (Item::Stone, 2)];
        assert_eq!(loaded(&[], &carried), [4, 2, 0]);
        // What waits counts, and what already waits in plenty is not added to.
        let waiting = [(Item::Wood, 3)];
        assert_eq!(loaded(&waiting, &[(Item::Stone, 5)]), [0, 1, 0]);
        assert_eq!(loaded(&[(Item::Stone, 9)], &[(Item::Wood, 3)]), [2, 0, 0]);
        // The second recipe gets the wood that the first one does not use.
        let carried = [(Item::Wood, 6), (Item::Stone, 1), (Item::Mushroom, 3)];
        assert_eq!(loaded(&[], &carried), [5, 1, 3]);
    }

    #[test]
    fn a_machine_can_only_work_on_and_hold_what_it_makes() {
        let mut factory = line(0);
        factory.machines[1].working = Some(Item::Planks);
        factory.machines[1].ready.add(Item::Planks, 2);
        assert!(factory.is_sound());
        factory.machines[1].working = Some(Item::BronzeBar);
        assert!(!factory.is_sound());
        factory.machines[1].working = None;
        factory.machines[1].ready.add(Item::Stew, 1);
        assert!(!factory.is_sound());
    }

    #[test]
    fn a_removed_machine_leaves_the_other_line_running() {
        let mut factory = line(2);
        let straight = |y: f32| Route((0..5).map(|x| Point(x as f32, y)).collect());
        factory.place(MachineKind::Feeder, Point(0., -3.));
        factory.place(MachineKind::Mill, Point(4., -3.));
        factory.machines[2].stock.add(Item::Wood, 2);
        factory.connect(2, 3, straight(-3.));
        let removed = factory.remove(0).unwrap();
        // The log on the belt went back into the feeder first.
        assert_eq!(removed.stock.count(Item::Wood), 2);
        assert_eq!((factory.machines.len(), factory.belts.len()), (3, 1));
        assert!(factory.get(0).is_none() && factory.remove(0).is_none());
        assert!(factory.is_sound());
        for _ in 0..1000 {
            factory.advance(STEP);
        }
        assert_eq!(factory.get(3).unwrap().ready.count(Item::Planks), 4);
        // The id of the one that went is not given out again.
        factory.place(MachineKind::Feeder, FEEDER);
        assert_eq!(factory.machine_at(FEEDER), Some(4));
        assert!(factory.is_sound());
        factory.machines[0].id = 4;
        assert!(!factory.is_sound());
        factory.machines[0].id = 5;
        assert!(!factory.is_sound());
    }

    #[test]
    fn a_machine_takes_from_a_belt_only_what_the_next_round_lacks() {
        // No belt reaches the stove yet, but the rule has to hold for several inputs.
        let mut stove = Machine {
            kind: MachineKind::Stove,
            ..Machine::default()
        };
        assert!(stove.wants(Item::Wood, 0.) && stove.wants(Item::Mushroom, 0.));
        assert!(!stove.wants(Item::Stone, 0.));
        stove.stock.add(Item::Wood, 1);
        assert!(!stove.wants(Item::Wood, 0.) && stove.wants(Item::Mushroom, 0.));
        stove.stock.add(Item::Mushroom, 1);
        stove.start();
        assert!(stove.working.is_some() && !stove.wants(Item::Wood, 0.));
        stove.elapsed = 4.9;
        assert!(stove.wants(Item::Wood, 0.2));
    }
}
