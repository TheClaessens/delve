use crate::hotbar::{Hotbar, Item, MOST};
use bevy::reflect::{Reflect, std_traits::ReflectDefault};

pub const EDGE: i32 = 26;
#[cfg(test)]
pub const FEEDER: Point = Point(-3., 0.);
#[cfg(test)]
pub const MACHINE: Point = Point(3., 2.);

// Both endpoints are machines. An empty route leaves the feeder disconnected.
#[derive(Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Route(pub Vec<Point>);

impl Route {
    pub fn len(&self) -> usize {
        self.0.len().saturating_sub(2)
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

#[cfg(test)]
const ROUTE: &[Point] = &[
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
pub fn test_line() -> Line {
    Line {
        route: Route(ROUTE.to_vec()),
        ..Line::default()
    }
}
const STEP: f32 = 1. / 64.;
const TICKS_PER_TILE: usize = 40;
pub const CYCLE: f32 = 2.;
pub const PLANKS_PER_LOG: u32 = 2;
pub const REACH: f32 = 1.65;
// The player's centre stays this far from machines and belts, on one axis at least.
pub const SOLID_GAP: f32 = 0.8;
// And this far from the centre of a standing tree.
pub const TREE_GAP: f32 = 0.59;
pub const REGROW: f32 = 40.;
const SPEED: f32 = 4.5;
// Hunger runs from 0, which is well fed, to this.
pub const STARVING: f32 = 100.;
// Hunger gained each second, so a full stomach lasts five minutes.
const APPETITE: f32 = STARVING / 300.;
// With less hunger than this, eating would waste most of even the smallest food.
const PECKISH: f32 = 5.;
// How fast a starving player walks, as a part of the normal speed.
const WEAK: f32 = 0.5;
// Seconds on the stove for one stew.
pub const COOK: f32 = 5.;
// Seconds until picked mushrooms are back.
pub const RESPROUT: f32 = 90.;
const PICKUP: f32 = 0.5;
// Hits that fell a tree, and the logs it drops then.
pub const CHOPS: u32 = 3;
pub const LOGS: u32 = 3;
// Seconds until a felled tree lies flat and its logs pop out.
pub const TIMBER: f32 = 0.36;
// Seconds a log is in the air after that.
pub const TOSS: f32 = 0.35;
// Loot this close flies to the player,
const PULL: f32 = 1.25;
// and is picked up at this distance.
const GRAB: f32 = 0.3;
// Tiles per second at the start of a pull, and what it gains each second.
const PULL_SPEED: f32 = 2.;
const PULL_GAIN: f32 = 25.;
pub const SWING: f32 = 0.38;
pub const IMPACT: f32 = 0.15;
// Tree art is one tile wide and two tall, raised this far above its tile's centre.
pub const TREE_RISE: f32 = 23. / 48.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Point(pub f32, pub f32);

impl Point {
    // A tile-sized solid expanded by the player's foot collider.
    fn overlaps(self, tile: Self) -> bool {
        (self.0 - tile.0).abs() < SOLID_GAP && (self.1 - tile.1).abs() < SOLID_GAP
    }

    fn distance(self, other: Self) -> f32 {
        (self.0 - other.0).hypot(self.1 - other.1)
    }

    fn on_map(self) -> bool {
        self.0.abs() <= EDGE as f32 && self.1.abs() <= EDGE as f32
    }

    fn is_finite(self) -> bool {
        self.0.is_finite() && self.1.is_finite()
    }

    // The tile this point lies on.
    fn tile(self) -> Self {
        Self(self.0.round(), self.1.round())
    }
}

#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Tree {
    pub at: Point,
    pub cooldown: f32,
    // Hits taken since it last stood whole.
    pub hits: u32,
}

// One piece on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Loot {
    // Unique, so the drawing can follow one piece.
    pub id: u32,
    pub item: Item,
    pub at: Point,
    // Where it was thrown from.
    pub from: Point,
    // Seconds until it lies still and can be pulled.
    pub wait: f32,
    // Above zero once it is being pulled.
    pub speed: f32,
}

impl Tree {
    fn covers(&self, p: Point) -> bool {
        (p.0 - self.at.0).abs() <= 0.5 && (p.1 - self.at.1 - TREE_RISE).abs() <= 1.
    }
}

// A tile where mushrooms grow.
#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Patch {
    pub at: Point,
    pub cooldown: f32,
}

// Burns one wood to turn one mushroom into a stew. Both wait in a slot of their own, so either
// can be brought ahead of the other.
#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Stove {
    pub at: Option<Point>,
    pub wood: u32,
    pub mushrooms: u32,
    // Whether a stew is on. Its wood and mushroom have left their slots.
    pub cooking: bool,
    pub elapsed: f32,
    pub ready: u32,
}

impl Stove {
    // The slot an item goes in. Whatever fills the stove has to go through here.
    pub fn slot(&mut self, item: Item) -> Option<&mut u32> {
        match item {
            Item::Wood => Some(&mut self.wood),
            Item::Mushroom => Some(&mut self.mushrooms),
            _ => None,
        }
    }

    fn advance(&mut self, dt: f32) {
        if self.cooking {
            self.elapsed += dt;
        }
        loop {
            if !self.cooking {
                if self.wood == 0 || self.mushrooms == 0 {
                    self.elapsed = 0.;
                    return;
                }
                self.wood -= 1;
                self.mushrooms -= 1;
                self.cooking = true;
            }
            if self.elapsed < COOK {
                return;
            }
            self.elapsed -= COOK;
            self.cooking = false;
            self.ready += 1;
        }
    }
}

#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Swing {
    pub elapsed: f32,
    // World position in tile units, fixed when the swing starts.
    pub aim: Point,
    // Chosen at the click, so walking on does not turn a highlighted hit into a miss.
    target: Option<usize>,
    // Where the player stood then, so the drawn arc keeps its direction while walking.
    pub from: Point,
}

impl Swing {
    pub fn hits(&self) -> bool {
        self.target.is_some()
    }
}

#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Line {
    pub route: Route,
    pub stored: u32,
    // Front log first. Distances are measured from the feeder exit in fixed ticks.
    pub logs: std::collections::VecDeque<usize>,
    pub ready: u32,
    pub elapsed: f32,
    // Whether the mill is working on a log.
    pub running: bool,
    remainder: f32,
    phase_ticks: usize,
}

impl Line {
    pub fn log_pose(&self, index: usize) -> Option<(Point, f32)> {
        let ticks = *self.logs.get(index)?;
        Some(self.route.pose(ticks as f32 / TICKS_PER_TILE as f32))
    }

    pub fn visible_log_pose(&self, index: usize) -> Option<(Point, f32)> {
        let tile = self.logs.get(index)? / TICKS_PER_TILE;
        if self.route.is_junction(tile) {
            return None;
        }
        self.log_pose(index)
    }

    pub fn belt_travel(&self) -> f32 {
        self.phase_ticks as f32 / TICKS_PER_TILE as f32
    }

    fn feed(&mut self) {
        if self.route.len() > 0
            && self.stored > 0
            && self.logs.back().is_none_or(|&x| x >= TICKS_PER_TILE)
        {
            self.logs.push_back(0);
            self.stored -= 1;
        }
    }

    fn advance(&mut self, dt: f32) {
        let end = self.route.len() * TICKS_PER_TILE;
        self.remainder += dt;
        while self.remainder >= STEP {
            self.remainder -= STEP;
            if self.running {
                self.elapsed += STEP;
                if self.elapsed >= CYCLE {
                    self.ready += PLANKS_PER_LOG;
                    self.running = false;
                    self.elapsed = 0.;
                }
            }

            if end == 0 {
                continue;
            }
            let last_center = end - TICKS_PER_TILE / 2;
            // Queue at tile centers. Release the final half-tile just in time
            // for the next cycle, so no log waits halfway inside the mill.
            let intake_ready =
                !self.running || CYCLE - self.elapsed < (end - last_center) as f32 * STEP;
            let mut limit = if intake_ready { end } else { last_center };
            // Empty belts run freely. A queue can still close gaps behind a stopped log.
            let mut animate = self.logs.is_empty();
            for x in &mut self.logs {
                if *x < limit {
                    *x += 1;
                    animate = true;
                }
                limit = x.saturating_sub(TICKS_PER_TILE);
            }
            if animate {
                self.phase_ticks = (self.phase_ticks + 1) % TICKS_PER_TILE;
            }
            if !self.running && self.logs.front() == Some(&end) {
                self.logs.pop_front();
                self.running = true;
            }
            self.feed();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Feeder,
    Mill,
    Stove,
}

// Something that happened, for sound and animation to react to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    // A swing starts at this aim.
    Swung(Point),
    // The axe bites into the tree on this tile.
    Chopped(Point),
    // That was the last bite, and the tree goes down.
    Felled(Point),
    PickedUp(Point),
    Placed(Point),
    // A belt was connected to the mill here.
    Connected(Point),
    Loaded(Point),
    Collected(Point),
    Ate,
    Equipped,
}

// The save holds all of this. Every struct in it has `reflect(Default)`, so that a field
// added later gets its default when an older save is read.
#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Game {
    pub machines: [Option<Point>; 2],
    pub player: Point,
    pub trees: Vec<Tree>,
    pub drops: Vec<Loot>,
    // The id of the next piece of loot.
    pub looted: u32,
    pub hotbar: Hotbar,
    pub swing: Option<Swing>,
    pub line: Line,
    // From 0 to `STARVING`.
    pub hunger: f32,
    pub patches: Vec<Patch>,
    pub stove: Stove,
    // What happened since somebody last took this list.
    #[reflect(ignore)]
    pub events: Vec<Event>,
}

pub fn noise(x: i32, y: i32) -> u32 {
    let n = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    n ^ (n >> 16)
}

impl Game {
    pub fn new() -> Self {
        let mut game = Self {
            player: Point(0., -2.),
            ..Self::default()
        };
        game.hotbar.add(Item::Feeder, 1);
        game.hotbar.add(Item::Mill, 1);
        game.drop(Item::Axe, Point(2., -2.));
        game.drop(Item::Stove, Point(-1., -3.));
        for (x, y) in [(-2, -2), (-5, 1), (-4, -3), (5, 2), (5, -2)] {
            game.plant(x, y);
        }
        for y in -EDGE..=EDGE {
            for x in -EDGE..=EDGE {
                // Leave the starting clearing and two travel lanes open.
                if (x.abs() > 5 || y.abs() > 3) && x != 0 && y != 0 && noise(x, y) % 100 < 21 {
                    game.plant(x, y);
                }
            }
        }
        game.sprout();
        game
    }

    // Scatters mushrooms over the free tiles outside the starting clearing.
    fn sprout(&mut self) {
        for y in -EDGE..=EDGE {
            for x in -EDGE..=EDGE {
                let p = Point(x as f32, y as f32);
                // The crown of a tree hides the tile behind it.
                let hidden = |t: &Tree| t.at == p || t.at == Point(p.0, p.1 - 1.);
                if (x.abs() > 5 || y.abs() > 3)
                    && x != 0
                    && y != 0
                    && noise(x + 3 * EDGE, y - 3 * EDGE) % 100 < 4
                    && !self.trees.iter().any(hidden)
                    && self.free(p)
                {
                    self.patches.push(Patch {
                        at: p,
                        cooldown: 0.,
                    });
                }
            }
        }
    }

    // A save may be old or edited by hand. This refuses what would make the game panic or
    // hang later, and machines or belts that no player could have placed.
    pub fn is_sound(&self) -> bool {
        let tile = |p: &Point| p.on_map() && p.0.fract() == 0. && p.1.fract() == 0.;
        let time = |t: f32| t >= 0. && t.is_finite();
        let line = &self.line;
        let route = &line.route.0;
        let ends = route.first().zip(route.last()).map(|(&a, &b)| [a, b]);
        let end = line.route.len() * TICKS_PER_TILE;
        self.player.on_map()
            && self.machines.iter().flatten().all(tile)
            && self.endpoints().is_none_or(|[a, b]| a.distance(b) >= 2.)
            && (route.is_empty() || ends == self.endpoints())
            && route.windows(2).all(|p| p[0].distance(p[1]) == 1.)
            && (0..route.len()).all(|i| tile(&route[i]) && !route[..i].contains(&route[i]))
            && line.logs.iter().all(|&x| end > 0 && x <= end)
            && line.stored <= MOST
            && line.ready <= MOST
            && time(line.elapsed)
            // `advance` would take very long to work off a large remainder.
            && (0. ..1.).contains(&line.remainder)
            && line.phase_ticks < TICKS_PER_TILE
            && self
                .trees
                .iter()
                .all(|t| t.at.on_map() && time(t.cooldown) && t.hits < CHOPS)
            && self.drops.iter().all(|loot| {
                loot.at.on_map() && loot.from.is_finite() && time(loot.wait) && time(loot.speed)
            })
            && (0. ..=STARVING).contains(&self.hunger)
            && self.patches.iter().all(|p| tile(&p.at) && time(p.cooldown))
            && self.stove.at.is_none_or(|p| {
                let apart = |m: &Point| m.distance(p) >= 2.;
                tile(&p) && !route.contains(&p) && self.machines.iter().flatten().all(apart)
            })
            && self.stove.wood <= MOST
            && self.stove.mushrooms <= MOST
            && self.stove.ready <= MOST
            && (0. ..COOK).contains(&self.stove.elapsed)
            && self.swing.as_ref().is_none_or(|s| {
                time(s.elapsed)
                    && s.aim.is_finite()
                    && s.from.is_finite()
                    && s.target.is_none_or(|i| i < self.trees.len())
            })
            && self.hotbar.is_sound()
    }

    pub fn endpoints(&self) -> Option<[Point; 2]> {
        Some([self.machines[0]?, self.machines[1]?])
    }

    // Every machine, in the order of `Target`.
    pub fn standing(&self) -> [Option<Point>; 3] {
        [self.machines[0], self.machines[1], self.stove.at]
    }

    pub fn can_place(&self, machine: Target, p: Point) -> bool {
        let mut others = self.standing();
        others[machine as usize] = None;
        self.free(p)
            && !self.line.route.0.contains(&p)
            && others.iter().flatten().all(|o| o.distance(p) >= 2.)
    }

    pub fn place(&mut self, machine: Target, p: Point) -> bool {
        if !self.can_place(machine, p) {
            return false;
        }
        if machine == Target::Stove {
            self.stove.at = Some(p);
        } else {
            self.machines[machine as usize] = Some(p);
            self.replace_route(Route::default());
        }
        self.events.push(Event::Placed(p));
        true
    }

    fn replace_route(&mut self, route: Route) {
        if route != self.line.route {
            self.line.stored += self.line.logs.len() as u32;
            self.line.logs.clear();
            self.line.route = route;
            self.line.feed();
        }
    }

    pub fn allows_belt(&self, p: Point) -> bool {
        self.free(p) && self.stove.at != Some(p)
    }

    // A tile on the map without anything that grows, lies or stands there. The machines and
    // the belt do not count.
    fn free(&self, p: Point) -> bool {
        p.0.fract() == 0.
            && p.1.fract() == 0.
            && !self.player.overlaps(p)
            && p.0.abs() <= EDGE as f32
            && p.1.abs() <= EDGE as f32
            && !self
                .trees
                .iter()
                .any(|tree| tree.cooldown == 0. && tree.at == p)
            && !self.drops.iter().any(|loot| loot.at.tile() == p)
            && !self.patches.iter().any(|m| m.cooldown == 0. && m.at == p)
    }

    pub fn connect(&mut self, route: Route) -> bool {
        let Some([feeder, mill]) = self.endpoints() else {
            return false;
        };
        if route.0.first() != Some(&feeder)
            || route.0.last() != Some(&mill)
            || !route
                .0
                .windows(2)
                .all(|pair| pair[0].distance(pair[1]) == 1.)
            || route
                .0
                .iter()
                .enumerate()
                .any(|(i, &p)| !self.allows_belt(p) || route.0[..i].contains(&p))
        {
            return false;
        }
        if route != self.line.route {
            self.events.push(Event::Connected(mill));
        }
        self.replace_route(route);
        true
    }

    pub fn plant(&mut self, x: i32, y: i32) {
        self.trees.push(Tree {
            at: Point(x as f32, y as f32),
            cooldown: 0.,
            hits: 0,
        });
    }

    // Lies there at once.
    pub fn drop(&mut self, item: Item, at: Point) {
        self.throw(item, at, at, 0.);
    }

    fn throw(&mut self, item: Item, from: Point, at: Point, wait: f32) {
        self.drops.push(Loot {
            id: self.looted,
            item,
            at,
            from,
            wait,
            speed: 0.,
        });
        self.looted = self.looted.wrapping_add(1);
    }

    pub fn target(&self) -> Option<Target> {
        let mut best = REACH;
        let mut target = None;
        let kinds = [Target::Feeder, Target::Mill, Target::Stove];
        for (kind, at) in kinds.into_iter().zip(self.standing()) {
            let Some(at) = at else { continue };
            let distance = self.player.distance(at);
            if distance <= best {
                best = distance;
                target = Some(kind);
            }
        }
        target
    }

    // The standing tree drawn in front at this point, in reach or not.
    pub fn front_tree(&self, aim: Point) -> Option<usize> {
        (0..self.trees.len())
            .filter(|&i| self.trees[i].cooldown == 0. && self.trees[i].covers(aim))
            .min_by(|&a, &b| self.trees[a].at.1.total_cmp(&self.trees[b].at.1))
    }

    // The front tree takes the aim, even when it is out of reach.
    pub fn tree_at(&self, aim: Point) -> Option<usize> {
        self.front_tree(aim)
            .filter(|&i| self.player.distance(self.trees[i].at) <= REACH)
    }

    pub fn equip(&mut self, slot: usize) {
        if self.hotbar.equipped != Some(slot) {
            self.hotbar.equip(slot);
            self.events.push(Event::Equipped);
        }
    }

    // Equips the next slot, or the previous one.
    pub fn scroll(&mut self, forward: bool) {
        self.hotbar.step(forward);
        self.events.push(Event::Equipped);
    }

    pub fn swing_at(&mut self, aim: Point) {
        if self.swing.is_none() && self.hotbar.held() == Some(Item::Axe) {
            self.swing = Some(Swing {
                elapsed: 0.,
                aim,
                target: self.tree_at(aim),
                from: self.player,
            });
            self.events.push(Event::Swung(aim));
        }
    }

    fn advance_swing(&mut self, dt: f32) {
        let Some(mut swing) = self.swing.take() else {
            return;
        };
        if self.hotbar.held() != Some(Item::Axe) {
            return;
        }
        let before = swing.elapsed;
        swing.elapsed += dt;
        if before < IMPACT
            && swing.elapsed >= IMPACT
            && let Some(i) = swing.target
        {
            self.chop(i);
        }
        if swing.elapsed < SWING {
            self.swing = Some(swing);
        }
    }

    fn chop(&mut self, i: usize) {
        let tree = &mut self.trees[i];
        if tree.cooldown > 0. {
            return;
        }
        let at = tree.at;
        tree.hits += 1;
        self.events.push(Event::Chopped(at));
        if tree.hits == CHOPS {
            tree.hits = 0;
            tree.cooldown = REGROW;
            self.events.push(Event::Felled(at));
            self.spill(at);
        }
    }

    // Throws the logs of a felled tree over the far side of its own tile.
    fn spill(&mut self, tree: Point) {
        let (dx, dy) = (tree.0 - self.player.0, tree.1 - self.player.1);
        let length = dx.hypot(dy);
        let (dx, dy) = if length > 0. {
            (dx / length, dy / length)
        } else {
            (0., 1.)
        };
        let edge = EDGE as f32;
        for i in 0..LOGS {
            // From -1 on one side to 1 on the other. The middle one flies farthest.
            let side = if LOGS > 1 {
                i as f32 / (LOGS - 1) as f32 * 2. - 1.
            } else {
                0.
            };
            let (ahead, across) = (0.4 - 0.15 * side.abs(), 0.3 * side);
            let at = Point(
                (tree.0 + dx * ahead - dy * across).clamp(-edge, edge),
                (tree.1 + dy * ahead + dx * across).clamp(-edge, edge),
            );
            self.throw(Item::Wood, tree, at, TIMBER + TOSS + i as f32 * 0.06);
        }
    }

    pub fn interact(&mut self) {
        let Some(target) = self.target() else { return };
        let at = self.standing()[target as usize].unwrap();
        match target {
            Target::Feeder => {
                let wood = self.hotbar.take(Item::Wood);
                self.line.stored += wood;
                self.line.feed();
                if wood > 0 {
                    self.events.push(Event::Loaded(at));
                }
            }
            Target::Mill => {
                let planks = std::mem::take(&mut self.line.ready);
                self.hotbar.add(Item::Planks, planks);
                if planks > 0 {
                    self.events.push(Event::Collected(at));
                }
            }
            Target::Stove => {
                let stews = std::mem::take(&mut self.stove.ready);
                self.hotbar.add(Item::Stew, stews);
                if stews > 0 {
                    self.events.push(Event::Collected(at));
                }
                // What is held goes in alone. Otherwise everything that fits does.
                let held = self.hotbar.held();
                let held = held.filter(|&i| self.stove.slot(i).is_some());
                let mut loaded = 0;
                for item in [Item::Wood, Item::Mushroom] {
                    if held.is_none_or(|h| h == item)
                        && let Some(slot) = self.stove.slot(item)
                    {
                        let count = self.hotbar.take(item);
                        *slot += count;
                        loaded += count;
                    }
                }
                if loaded > 0 {
                    self.events.push(Event::Loaded(at));
                }
            }
        }
    }

    // Eats one of the held food.
    pub fn eat(&mut self) {
        let Some(item) = self.hotbar.held() else {
            return;
        };
        let Some(food) = item.food() else { return };
        if self.hunger >= PECKISH {
            self.hotbar.spend(item, 1);
            self.hunger = (self.hunger - food).max(0.);
            self.events.push(Event::Ate);
        }
    }

    pub fn clear(&self, p: Point) -> bool {
        !self
            .standing()
            .iter()
            .flatten()
            .chain(&self.line.route.0)
            .any(|&tile| p.overlaps(tile))
            && self
                .trees
                .iter()
                .all(|t| t.cooldown > 0. || p.distance(t.at) >= TREE_GAP)
    }

    pub fn update(&mut self, dt: f32, input: Point) {
        self.line.advance(dt);
        self.stove.advance(dt);
        self.hunger = (self.hunger + APPETITE * dt).min(STARVING);
        let standing = self.standing();
        for tree in &mut self.trees {
            if tree.cooldown > 0.
                && self.player.distance(tree.at) >= TREE_GAP
                && !self.line.route.0.contains(&tree.at)
                && !standing.contains(&Some(tree.at))
                && !self.drops.iter().any(|loot| loot.at.tile() == tree.at)
            {
                tree.cooldown = (tree.cooldown - dt).max(0.);
            }
        }
        self.walk(dt, input);
        for patch in &mut self.patches {
            let reached = self.player.distance(patch.at) <= PICKUP;
            if patch.cooldown == 0. {
                if reached {
                    patch.cooldown = RESPROUT;
                    self.hotbar.add(Item::Mushroom, 1);
                    self.events.push(Event::PickedUp(patch.at));
                }
            } else if !reached
                && !self.line.route.0.contains(&patch.at)
                && !standing.contains(&Some(patch.at))
            {
                patch.cooldown = (patch.cooldown - dt).max(0.);
            }
        }
        self.gather(dt);
        self.advance_swing(dt);
    }

    // Pulls loot that is close to the player and picks up what arrives.
    fn gather(&mut self, dt: f32) {
        let player = self.player;
        self.drops.retain_mut(|loot| {
            if loot.wait > 0. {
                loot.wait = (loot.wait - dt).max(0.);
                return true;
            }
            let distance = player.distance(loot.at);
            if distance > GRAB && (distance <= PULL || loot.speed > 0.) {
                loot.speed = loot.speed.max(PULL_SPEED) + PULL_GAIN * dt;
                let part = (loot.speed * dt / distance).min(1.);
                loot.at.0 += (player.0 - loot.at.0) * part;
                loot.at.1 += (player.1 - loot.at.1) * part;
            }
            let reached = player.distance(loot.at) <= GRAB;
            if reached {
                self.hotbar.add(loot.item, 1);
                self.events.push(Event::PickedUp(loot.at));
            }
            !reached
        });
    }

    fn walk(&mut self, dt: f32, input: Point) {
        let length = input.0.hypot(input.1);
        if length == 0. {
            return;
        }
        // A shorter input walks slower, and a longer one is no faster.
        let length = length.max(1.);
        let weak = self.hunger >= STARVING;
        let speed = if weak { SPEED * WEAK } else { SPEED };
        // Substeps keep collisions solid on slow frames. Resolve axes separately to slide.
        let steps = (speed * dt / 0.15).ceil().max(1.);
        let scale = speed * dt / (steps * length);
        let edge = EDGE as f32;
        for _ in 0..steps as usize {
            let Point(x, y) = self.player;
            let next = Point((x + input.0 * scale).clamp(-edge, edge), y);
            if self.clear(next) {
                self.player = next;
            }
            let next = Point(self.player.0, (y + input.1 * scale).clamp(-edge, edge));
            if self.clear(next) {
                self.player = next;
            }
        }
    }
}

#[cfg(test)]
pub fn test_game() -> Game {
    Game {
        machines: [Some(FEEDER), Some(MACHINE)],
        ..Game::new()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotbar::Stack;
    const END: usize = TICKS_PER_TILE * BELT_LEN;
    const LAST_CENTER: usize = END - TICKS_PER_TILE / 2;
    #[test]
    fn harvest_load_leave_return_collect() {
        let mut g = test_game();
        g.line = test_line();
        g.interact();
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        // The axe and the stove on the ground would be pulled in on the way.
        g.drops.clear();
        g.update(0.5, Point(-1., 0.));
        g.hotbar.add(Item::Axe, 1);
        g.hotbar.equip(2);
        assert_eq!(fell(&mut g, Point(-2., -2.)), [0]);
        rest(&mut g, 2.);
        assert_eq!(g.hotbar.count(Item::Wood), LOGS);
        g.update(0.33, Point(-1., 0.));
        g.update(0.25, Point(0., 1.));
        assert_eq!(g.target(), Some(Target::Feeder));
        g.interact();
        assert_eq!((g.hotbar.count(Item::Wood), g.line.logs.len()), (0, 1));
        g.update(1., Point(0., -1.));
        g.update(6., Point::default());
        g.interact();
        assert_eq!((g.line.ready, g.hotbar.count(Item::Planks)), (2, 0));
        g.player = Point(MACHINE.0, MACHINE.1 - 1.);
        g.hotbar.take(Item::Wood);
        g.hotbar.add(Item::Wood, 1);
        g.interact();
        g.interact();
        assert_eq!(
            (
                g.line.ready,
                g.hotbar.count(Item::Planks),
                g.hotbar.count(Item::Wood)
            ),
            (0, 2, 1)
        );
    }

    #[test]
    fn every_action_is_reported_once_and_idle_ones_are_not() {
        use Event::*;
        let mut g = Game::new();
        let happened = |g: &mut Game| std::mem::take(&mut g.events);
        g.update(0.5, Point(1., 0.));
        assert_eq!(happened(&mut g), [PickedUp(Point(2., -2.))]);
        g.equip(2);
        g.equip(2);
        assert_eq!(happened(&mut g), [Equipped]);
        g.scroll(true);
        g.scroll(false);
        assert_eq!(happened(&mut g), [Equipped, Equipped]);

        // A swing at the air, and one at a tree. Each is reported when it starts, and a hit
        // when the axe arrives.
        g.player = Point(4., -2.);
        g.swing_at(Point(4., -1.));
        g.update(IMPACT * 0.9, Point::default());
        assert_eq!(happened(&mut g), [Swung(Point(4., -1.))]);
        g.update(SWING, Point::default());
        assert_eq!(happened(&mut g), []);
        let (aim, at) = (Point(5., -2.), Point(5., -2.));
        for _ in 1..CHOPS {
            chop(&mut g, aim);
            assert_eq!(happened(&mut g), [Swung(aim), Chopped(at)]);
        }
        chop(&mut g, aim);
        assert_eq!(happened(&mut g), [Swung(aim), Chopped(at), Felled(at)]);
        g.player = at;
        rest(&mut g, 2.);
        let picked = happened(&mut g);
        assert_eq!(picked.len(), LOGS as usize);
        assert!(picked.iter().all(|e| matches!(e, PickedUp(_))));

        assert!(g.place(Target::Feeder, FEEDER));
        assert!(g.place(Target::Mill, MACHINE));
        assert!(!g.place(Target::Mill, FEEDER));
        assert_eq!(happened(&mut g), [Placed(FEEDER), Placed(MACHINE)]);
        assert!(g.connect(test_line().route));
        assert!(g.connect(test_line().route));
        assert_eq!(happened(&mut g), [Connected(MACHINE)]);

        g.player = Point(FEEDER.0, FEEDER.1 - 1.);
        g.interact();
        g.interact();
        assert_eq!(happened(&mut g), [Loaded(FEEDER)]);
        g.player = Point(MACHINE.0, MACHINE.1 - 1.);
        g.interact();
        assert_eq!(happened(&mut g), []);
        g.update(10., Point::default());
        g.interact();
        g.interact();
        assert_eq!(happened(&mut g), [Collected(MACHINE)]);
    }

    #[test]
    fn collecting_nothing_creates_no_stack() {
        let mut g = test_game();
        g.player = Point(MACHINE.0, MACHINE.1 - 1.);
        g.interact();
        assert!(
            !g.hotbar
                .slots
                .iter()
                .flatten()
                .any(|s| s.item == Item::Planks)
        );
    }

    #[test]
    fn loading_feeder_empties_wood_slot() {
        let mut g = test_game();
        g.player = Point(FEEDER.0, FEEDER.1 - 1.);
        g.hotbar.add(Item::Wood, 3);
        g.interact();
        assert!(
            !g.hotbar
                .slots
                .iter()
                .flatten()
                .any(|s| s.item == Item::Wood)
        );
        assert_eq!(g.line.stored, 3);
    }

    // A stove next to the player, nothing else around and some hunger.
    fn kitchen() -> Game {
        let mut g = Game {
            hunger: 60.,
            ..Game::default()
        };
        assert!(g.place(Target::Stove, Point(1., 0.)));
        g.events.clear();
        g
    }

    #[test]
    fn hunger_grows_and_a_starving_player_walks_slower() {
        let mut g = Game::default();
        g.update(1., Point(1., 0.));
        let normal = g.player.0;
        assert!(g.hunger > 0.);
        g.update(299.5, Point::default());
        assert_eq!(g.hunger, STARVING);
        g.player = Point::default();
        g.update(1., Point(1., 0.));
        assert!((g.player.0 - normal * WEAK).abs() < 0.001);
        assert!(g.is_sound());
    }

    #[test]
    fn mushrooms_are_picked_by_walking_and_come_back() {
        let mut g = Game::default();
        let at = Point(2., 0.);
        g.patches.push(Patch { at, cooldown: 0. });
        // They are in the way of a machine until they are picked.
        assert!(!g.can_place(Target::Mill, at));
        g.update(0.5, Point(1., 0.));
        assert_eq!(g.hotbar.count(Item::Mushroom), 1);
        assert_eq!(g.events, [Event::PickedUp(at)]);
        // They wait for the player to leave.
        g.update(RESPROUT + 1., Point::default());
        assert_eq!(g.patches[0].cooldown, RESPROUT);
        g.player = Point::default();
        assert!(g.can_place(Target::Mill, at));
        g.update(RESPROUT, Point::default());
        assert_eq!(g.patches[0].cooldown, 0.);
        assert_eq!(g.hotbar.count(Item::Mushroom), 1);
    }

    #[test]
    fn eating_takes_one_held_food_and_a_stew_fills_more() {
        let mut g = kitchen();
        g.hotbar.add(Item::Wood, 1);
        g.hotbar.add(Item::Mushroom, 2);
        g.hotbar.add(Item::Stew, 1);
        g.equip(0);
        g.eat();
        assert_eq!((g.hunger, g.hotbar.count(Item::Wood)), (60., 1));
        g.equip(1);
        g.eat();
        assert_eq!((g.hunger, g.hotbar.count(Item::Mushroom)), (50., 1));
        g.equip(2);
        g.eat();
        assert_eq!((g.hunger, g.hotbar.held()), (10., None));
        g.equip(1);
        g.events.clear();
        g.hunger = PECKISH - 1.;
        g.eat();
        assert_eq!(g.hotbar.count(Item::Mushroom), 1);
        assert_eq!(g.events, []);
    }

    #[test]
    fn the_stove_queues_wood_and_mushrooms_apart() {
        let mut g = kitchen();
        let at = Point(1., 0.);
        let inside = |g: &Game| (g.stove.wood, g.stove.mushrooms, g.stove.ready);
        // Mushrooms wait for wood.
        g.hotbar.add(Item::Mushroom, 2);
        g.interact();
        g.update(COOK * 2., Point::default());
        assert_eq!((inside(&g), g.stove.cooking), ((0, 2, 0), false));
        g.hotbar.add(Item::Wood, 5);
        g.interact();
        g.interact();
        assert_eq!(g.events, [Event::Loaded(at), Event::Loaded(at)]);
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        g.update(0., Point::default());
        assert_eq!((inside(&g), g.stove.cooking), ((4, 1, 0), true));
        g.update(COOK * 0.9, Point::default());
        assert_eq!(inside(&g), (4, 1, 0));
        g.update(COOK * 0.2, Point::default());
        assert_eq!(inside(&g), (3, 0, 1));
        // Then wood waits for mushrooms.
        g.update(COOK, Point::default());
        assert_eq!((inside(&g), g.stove.cooking), ((3, 0, 2), false));
        assert_eq!(g.stove.elapsed, 0.);
        g.events.clear();
        g.interact();
        g.interact();
        assert_eq!(g.hotbar.count(Item::Stew), 2);
        assert_eq!(g.events, [Event::Collected(at)]);
    }

    #[test]
    fn a_held_ingredient_goes_into_the_stove_alone() {
        let mut g = kitchen();
        g.hotbar.add(Item::Wood, 3);
        g.hotbar.add(Item::Mushroom, 2);
        g.hotbar.add(Item::Axe, 1);
        g.equip(1);
        g.interact();
        assert_eq!((g.stove.wood, g.stove.mushrooms), (0, 2));
        assert_eq!(g.hotbar.count(Item::Wood), 3);
        // The axe does not fit, so it changes nothing.
        g.hotbar.add(Item::Mushroom, 1);
        g.equip(2);
        g.interact();
        assert_eq!((g.stove.wood, g.stove.mushrooms), (3, 3));
    }

    #[test]
    fn the_stove_is_solid_keeps_its_distance_and_blocks_belts() {
        let mut g = kitchen();
        g.hotbar.add(Item::Wood, 1);
        g.hotbar.add(Item::Mushroom, 1);
        g.interact();
        g.update(1., Point(1., 0.));
        assert!(g.player.0 <= 1. - SOLID_GAP);
        assert!(!g.allows_belt(Point(1., 0.)));
        assert!(!g.can_place(Target::Mill, Point(2., 0.)));
        assert!(g.place(Target::Mill, Point(3., 0.)));
        assert!(!g.can_place(Target::Stove, Point(2., 0.)));
        // Moving it keeps what is cooking.
        assert!(g.place(Target::Stove, Point(1., 2.)));
        assert_eq!((g.stove.at, g.stove.cooking), (Some(Point(1., 2.)), true));
        assert!(g.is_sound());
    }

    #[test]
    fn a_new_game_has_mushrooms_in_sight_of_the_clearing() {
        let g = Game::new();
        assert!(g.is_sound());
        let near = |p: &&Patch| p.at.0.abs() <= 12. && p.at.1.abs() <= 8.;
        let near = g.patches.iter().filter(near).count();
        assert!(near >= 4, "{near} of {}", g.patches.len());
        for patch in &g.patches {
            let behind = Point(patch.at.0, patch.at.1 - 1.);
            assert!(g.trees.iter().all(|t| t.at != patch.at && t.at != behind));
        }
    }

    #[test]
    fn belt_follows_both_turns_without_jumps() {
        for pair in ROUTE.windows(2) {
            assert_eq!(pair[0].distance(pair[1]), 1.);
        }
        let mut line = Line {
            stored: 1,
            ..test_line()
        };
        line.feed();
        let mut previous = line.log_pose(0).unwrap();
        for tick in 1..END {
            line.advance(STEP);
            let pose = line.log_pose(0).unwrap();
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
        assert_eq!(line.route.pose(BELT_LEN as f32), (Point(2.5, 2.), 0.));
    }

    #[test]
    fn processing_starts_only_after_delivery() {
        let mut g = Game {
            player: Point(-3., -1.),
            line: test_line(),
            ..test_game()
        };
        g.hotbar.add(Item::Wood, 1);
        g.interact();
        g.update(1.25, Point::default());
        assert_eq!(g.line.log_pose(0), Some((Point(-0.5, 0.), 0.)));
        assert!(!g.line.running);
        g.update(3.125, Point::default());
        assert!(g.line.running);
        assert!(g.line.logs.is_empty());
        g.update(CYCLE - STEP, Point::default());
        assert_eq!(g.line.ready, 0);
        g.update(STEP, Point::default());
        assert_eq!(g.line.ready, 2);
    }

    #[test]
    fn arrows_pause_only_when_all_logs_stop_and_resume_in_phase() {
        let mut line = Line {
            running: true,
            logs: [LAST_CENTER, LAST_CENTER - TICKS_PER_TILE - 1].into(),
            ..test_line()
        };
        line.advance(STEP);
        assert_eq!(line.phase_ticks, 1);
        for _ in 0..TICKS_PER_TILE * 2 {
            line.advance(STEP);
            assert_eq!(line.phase_ticks, 1);
        }
        line.advance(CYCLE - line.elapsed - (END - LAST_CENTER) as f32 * STEP);
        assert_eq!(line.phase_ticks, 1);
        line.advance(STEP);
        assert_eq!(line.logs[0], LAST_CENTER + 1);
        assert_eq!(line.phase_ticks, 2);
    }

    #[test]
    fn backed_up_belt_drains_without_loss_or_overlap() {
        let mut g = Game {
            player: Point(-3., -1.),
            line: test_line(),
            ..test_game()
        };
        g.hotbar.add(Item::Wood, 20);
        g.interact();
        for tick in 0..(47 * 64) {
            if tick == 640 {
                assert!(g.line.stored > 0);
                assert_eq!(g.line.logs.len(), BELT_LEN);
                for (i, &ticks) in g.line.logs.iter().enumerate() {
                    assert_eq!(ticks, LAST_CENTER - i * TICKS_PER_TILE);
                }
                g.hotbar.add(Item::Wood, 1);
                g.interact();
            }
            let previous = g.line.logs.clone();
            g.update(STEP, Point::default());
            let line = &g.line;
            assert!(line.logs.len() <= BELT_LEN);
            for (&before, &after) in previous.iter().zip(&line.logs) {
                if before == after {
                    assert_eq!(after % TICKS_PER_TILE, TICKS_PER_TILE / 2);
                }
            }
            // Once saturated the mill still completes one log per cycle.
            let cycles = ((tick + 1_usize).saturating_sub(END)) / (CYCLE / STEP) as usize;
            assert_eq!(line.ready, cycles.min(21) as u32 * PLANKS_PER_LOG);
            assert_eq!(
                line.stored
                    + line.logs.len() as u32
                    + line.running as u32
                    + line.ready / PLANKS_PER_LOG,
                if tick < 640 { 20 } else { 21 }
            );
            for (index, ticks) in line.logs.iter().enumerate() {
                assert_eq!(
                    line.visible_log_pose(index).is_none(),
                    matches!(ticks / TICKS_PER_TILE, 2 | 4)
                );
            }
            for (a, b) in line.logs.iter().zip(line.logs.iter().skip(1)) {
                assert!(*a >= *b + TICKS_PER_TILE);
            }
        }
        assert_eq!(g.line.ready, 42);
    }

    #[test]
    fn rerouting_requeues_cargo_and_preserves_mill_progress() {
        let mut game = Game {
            player: Point(-3., -1.),
            ..test_game()
        };
        game.hotbar.add(Item::Wood, 12);
        game.interact();
        game.update(10., Point::default());
        assert_eq!(game.line.stored, 12);
        assert!(game.connect(test_line().route));
        game.update(7., Point::default());
        assert!(game.line.running);
        let elapsed = game.line.elapsed;
        let old = game.line.logs.clone();
        assert!(game.connect(test_line().route));
        assert_eq!(game.line.logs, old);
        assert!(!game.connect(Route(vec![FEEDER, MACHINE])));
        assert_eq!(game.line.logs, old);
        game.player = Point(-4., 0.);
        let mut reroute = ROUTE.to_vec();
        reroute.splice(1..2, [Point(-3., -1.), Point(-2., -1.), Point(-2., 0.)]);
        assert!(game.connect(Route(reroute)));
        assert_eq!(game.line.elapsed, elapsed);
        assert_eq!(game.line.ready, 2);
        assert_eq!(game.line.logs.len(), 1);
        assert_eq!(game.line.stored, 9);
        game.update(40., Point::default());
        assert_eq!(game.line.ready, 24);
    }

    #[test]
    fn walking_over_the_axe_picks_it_up_once() {
        let mut g = Game::new();
        g.drops.retain(|d| d.item == Item::Axe);
        g.update(0.1, Point(1., 0.));
        assert_eq!(g.drops.len(), 1);
        g.update(0.2, Point(1., 0.));
        assert!(g.drops.is_empty());
        assert_eq!(
            g.hotbar.slots[2],
            Some(Stack {
                item: Item::Axe,
                count: 1
            })
        );
        assert_eq!(g.hotbar.equipped, None);
        g.update(0.5, Point::default());
        assert_eq!(g.hotbar.count(Item::Axe), 1);
    }

    #[test]
    fn standing_still_on_a_drop_picks_it_up() {
        let mut g = Game::new();
        g.player = g.drops[0].at;
        g.update(0., Point::default());
        assert_eq!(g.hotbar.count(Item::Axe), 1);
    }

    #[test]
    fn machines_and_belts_cannot_cover_the_axe() {
        let mut g = Game::new();
        let axe = g.drops[0].at;
        assert!(!g.place(Target::Feeder, axe));
        assert!(!g.allows_belt(axe));
        g.drops.clear();
        assert!(g.place(Target::Feeder, axe));
    }

    // A player at the origin holding the axe, among the given trees.
    fn lumberjack(trees: &[(i32, i32)]) -> Game {
        let mut g = Game::default();
        for &(x, y) in trees {
            g.plant(x, y);
        }
        g.hotbar.add(Item::Axe, 1);
        g.hotbar.equip(0);
        g
    }

    // Swing at a point and run the swing out, returning the trees hit so far.
    fn chop(g: &mut Game, aim: Point) -> Vec<usize> {
        g.swing_at(aim);
        g.update(SWING, Point::default());
        (0..g.trees.len())
            .filter(|&i| g.trees[i].hits > 0 || g.trees[i].cooldown > 0.)
            .collect()
    }

    // Swing as often as a tree takes, returning the trees down afterwards.
    fn fell(g: &mut Game, aim: Point) -> Vec<usize> {
        for _ in 0..CHOPS {
            chop(g, aim);
        }
        (0..g.trees.len())
            .filter(|&i| g.trees[i].cooldown > 0.)
            .collect()
    }

    // Lets time pass in frames.
    fn rest(g: &mut Game, seconds: f32) {
        for _ in 0..(seconds * 60.) as u32 {
            g.update(1. / 60., Point::default());
        }
    }

    #[test]
    fn a_tree_is_hit_once_at_impact() {
        let mut g = lumberjack(&[(1, 0)]);
        g.swing_at(Point(1., 0.));
        g.update(IMPACT * 0.9, Point::default());
        assert_eq!(g.trees[0].hits, 0);
        g.update(IMPACT * 0.2, Point::default());
        assert_eq!(g.trees[0].hits, 1);
        assert!(g.swing.is_some());
        g.update(SWING, Point::default());
        assert_eq!(g.trees[0].hits, 1);
        assert!(g.swing.is_none());
    }

    #[test]
    fn wood_drops_only_on_the_last_hit_and_lands_behind_the_tree() {
        let mut g = lumberjack(&[(1, 0)]);
        for hits in 1..CHOPS {
            chop(&mut g, Point(1., 0.));
            assert_eq!((g.trees[0].hits, g.trees[0].cooldown), (hits, 0.));
            assert!(g.drops.is_empty());
        }
        g.swing_at(Point(1., 0.));
        g.update(IMPACT, Point::default());
        assert_eq!((g.trees[0].hits, g.trees[0].cooldown), (0, REGROW));
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        assert_eq!(g.drops.len(), LOGS as usize);
        for (i, log) in g.drops.iter().enumerate() {
            assert_eq!((log.item, log.from), (Item::Wood, Point(1., 0.)));
            assert!(log.at.0 > 1. && log.at.tile() == Point(1., 0.), "{log:?}");
            assert_eq!(log.wait, TIMBER + TOSS + i as f32 * 0.06);
            assert!(g.drops[..i].iter().all(|other| other.id != log.id));
        }
        assert!(g.is_sound());
        // The rest of the swing throws nothing more, even at a tree that stands again.
        g.trees[0].cooldown = 0.;
        g.update(SWING, Point::default());
        assert_eq!(g.drops.len(), LOGS as usize);
        assert_eq!(g.trees[0].hits, 0);
    }

    #[test]
    fn one_slow_frame_covers_the_whole_swing() {
        let mut g = lumberjack(&[(1, 0)]);
        g.swing_at(Point(1., 0.));
        g.update(5., Point::default());
        assert_eq!(g.trees[0].hits, 1);
        assert!(g.swing.is_none());
    }

    #[test]
    fn a_second_click_does_not_restart_or_retarget_a_swing() {
        let mut g = lumberjack(&[(1, 0), (-1, 0)]);
        g.swing_at(Point(1., 0.));
        g.update(0.1, Point::default());
        g.swing_at(Point(-1., 0.));
        assert_eq!(g.swing.as_ref().unwrap().elapsed, 0.1);
        g.update(SWING, Point::default());
        assert_eq!((g.trees[0].hits, g.trees[1].hits), (1, 0));
    }

    #[test]
    fn swinging_needs_the_axe_in_hand_throughout() {
        let mut g = lumberjack(&[(1, 0)]);
        g.hotbar.unequip();
        assert!(chop(&mut g, Point(1., 0.)).is_empty());
        g.hotbar.equip(0);
        g.swing_at(Point(1., 0.));
        g.hotbar.equip(1);
        g.update(0.01, Point::default());
        assert!(g.swing.is_none());
        g.hotbar.equip(0);
        g.update(SWING, Point::default());
        assert_eq!(g.trees[0].hits, 0);
    }

    #[test]
    fn reach_is_decided_at_the_click() {
        let mut g = lumberjack(&[(2, 0)]);
        assert!(chop(&mut g, Point(2., 0.)).is_empty());
        g.player = Point(0.5, 0.);
        g.swing_at(Point(2., 0.));
        assert!(g.swing.as_ref().unwrap().hits());
        g.update(IMPACT, Point(-1., 0.));
        assert_eq!(g.tree_at(Point(2., 0.)), None);
        assert_eq!(g.trees[0].hits, 1);
        // Walking into reach does not rescue a miss.
        let mut g = lumberjack(&[(2, 0)]);
        g.swing_at(Point(2., 0.));
        assert!(!g.swing.as_ref().unwrap().hits());
        g.update(IMPACT, Point(1., 0.));
        assert_eq!(g.tree_at(Point(2., 0.)), Some(0));
        assert_eq!(g.trees[0].hits, 0);
    }

    #[test]
    fn only_the_aimed_tree_is_felled() {
        let mut g = lumberjack(&[(-1, 1), (0, 1)]);
        assert_eq!(fell(&mut g, Point(-1., 1.)), [0]);
        assert_eq!(g.trees[1].hits, 0);
    }

    #[test]
    fn missing_swings_give_nothing() {
        let mut g = lumberjack(&[(1, 0), (4, 0)]);
        assert!(chop(&mut g, Point(-1., 0.)).is_empty());
        assert!(chop(&mut g, Point(4., 0.)).is_empty());
        g.trees[0].cooldown = 1.;
        assert_eq!(g.tree_at(Point(1., 0.)), None);
        chop(&mut g, Point(1., 0.));
        assert_eq!(g.trees[0].hits, 0);
        // A tree that goes down before the axe arrives is not hit.
        g.trees[0].cooldown = 0.;
        g.swing_at(Point(1., 0.));
        g.events.clear();
        g.trees[0].cooldown = 1.;
        g.update(SWING, Point::default());
        assert_eq!((g.trees[0].hits, g.events.len()), (0, 0));
        assert!(g.drops.is_empty());
    }

    #[test]
    fn loot_is_pulled_when_close_and_collected_once() {
        let mut g = Game::default();
        g.drop(Item::Wood, Point(PULL + 0.1, 0.));
        rest(&mut g, 1.);
        assert_eq!(
            (g.drops[0].at, g.drops[0].speed),
            (Point(PULL + 0.1, 0.), 0.)
        );
        g.drop(Item::Planks, Point(0., PULL - 0.1));
        g.update(1. / 60., Point::default());
        assert!(g.drops[1].at.1 < PULL - 0.1 && g.drops[1].speed > PULL_SPEED);
        rest(&mut g, 1.);
        assert_eq!(g.drops.len(), 1);
        assert_eq!(g.hotbar.count(Item::Planks), 1);
        assert_eq!(g.events.len(), 1);
        assert_eq!(g.hotbar.count(Item::Wood), 0);
    }

    #[test]
    fn a_pulled_log_arrives_after_the_player_walks_away() {
        let mut g = Game::default();
        g.drop(Item::Wood, Point(PULL - 0.05, 0.));
        g.update(1. / 60., Point::default());
        g.player = Point(-PULL * 3., 0.);
        g.update(1. / 60., Point::default());
        assert!(g.player.distance(g.drops[0].at) > PULL);
        rest(&mut g, 2.);
        assert!(g.drops.is_empty());
        assert_eq!(g.hotbar.count(Item::Wood), 1);
    }

    #[test]
    fn logs_cannot_be_pulled_before_they_land() {
        let mut g = lumberjack(&[(1, 0)]);
        fell(&mut g, Point(1., 0.));
        g.player = Point(1., 0.);
        let landed = g.drops.clone();
        rest(&mut g, TIMBER + TOSS - SWING);
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        assert!(g.drops.iter().zip(&landed).all(|(a, b)| a.at == b.at));
        rest(&mut g, 1.);
        assert_eq!(g.hotbar.count(Item::Wood), LOGS);
    }

    #[test]
    fn a_tree_with_loot_on_its_tile_waits_to_regrow() {
        let mut g = lumberjack(&[(1, 0)]);
        g.player = Point(-0.5, 0.);
        fell(&mut g, Point(1., 0.));
        g.player = Point(-5., 0.);
        g.update(1., Point::default());
        g.update(REGROW, Point::default());
        assert_eq!(g.drops.len(), LOGS as usize);
        assert!(g.trees[0].cooldown > 0.);
        g.drops.clear();
        g.update(REGROW, Point::default());
        assert_eq!(g.trees[0].cooldown, 0.);
    }

    #[test]
    fn felling_at_the_edge_of_the_map_leaves_a_sound_game() {
        let mut g = lumberjack(&[(EDGE, EDGE)]);
        let tree = g.trees[0].at;
        g.player = Point(tree.0 - 1., tree.1 - 1.);
        assert_eq!(fell(&mut g, tree), [0]);
        assert_eq!(g.drops.len(), LOGS as usize);
        assert!(g.drops.iter().all(|log| log.at.on_map()));
        assert!(g.is_sound());
    }

    #[test]
    fn machines_and_belts_are_refused_on_loot_off_centre() {
        let mut g = Game {
            player: Point(0., -5.),
            ..Game::default()
        };
        g.drop(Item::Wood, Point(2.4, -0.3));
        assert!(!g.can_place(Target::Mill, Point(2., 0.)));
        assert!(!g.allows_belt(Point(2., 0.)));
        assert!(g.allows_belt(Point(3., 0.)));
    }

    #[test]
    fn the_whole_sprite_is_clickable() {
        let g = lumberjack(&[(0, 1)]);
        for aim in [Point(0., 2.45), Point(0.45, 0.5), Point(-0.45, 1.)] {
            assert_eq!(g.tree_at(aim), Some(0), "{aim:?}");
        }
        for aim in [Point(0., 2.5), Point(0., 0.45), Point(0.55, 1.)] {
            assert_eq!(g.tree_at(aim), None, "{aim:?}");
        }
    }

    #[test]
    fn the_front_tree_wins_where_sprites_overlap() {
        let mut g = lumberjack(&[(0, 2), (0, 1)]);
        assert_eq!(fell(&mut g, Point(0., 2.)), [1]);
        // With the front tree gone, the one behind is exposed, but it is too far.
        assert_eq!(g.tree_at(Point(0., 2.)), None);
        g.player = Point(0., 1.);
        assert_eq!(g.tree_at(Point(0., 2.)), Some(0));
        // A front tree out of reach still hides the reachable one behind it.
        let g = lumberjack(&[(0, -1), (0, -2)]);
        assert_eq!(g.tree_at(Point(0., -0.8)), None);
        assert_eq!(g.tree_at(Point(0., 0.)), Some(0));
    }

    #[test]
    fn movement_and_limits() {
        let mut g = Game::default();
        g.update(0.1, Point(1., 1.));
        assert!((g.player.distance(Point::default()) - 0.45).abs() < 0.001);
        g.player = Point(0., 2.);
        g.update(10., Point(-1., 0.));
        assert_eq!(g.player.0, -(EDGE as f32));
    }

    #[test]
    fn a_short_input_walks_slower_and_a_long_one_is_no_faster() {
        let walked = |input| {
            let mut g = Game::default();
            g.update(0.1, input);
            g.player.distance(Point::default())
        };
        let full = walked(Point(1., 0.));
        assert!((walked(Point(0.5, 0.)) - full / 2.).abs() < 0.001);
        assert!((walked(Point(0.3, 0.4)) - full / 2.).abs() < 0.001);
        assert!((walked(Point(3., 4.)) - full).abs() < 0.001);
    }

    #[test]
    fn tree_cannot_regrow_inside_player() {
        let mut g = test_game();
        g.drops.clear();
        g.update(1., Point(-1., 0.));
        assert!(g.player.0 > -1.5);
        g.hotbar.add(Item::Axe, 1);
        g.hotbar.equip(2);
        assert_eq!(fell(&mut g, Point(-2., -2.)), [0]);
        // The logs would keep it down as well.
        g.drops.clear();
        g.player = g.trees[0].at;
        g.update(REGROW, Point::default());
        assert!(g.trees[0].cooldown > 0.);
        g.player = Point::default();
        g.update(REGROW, Point::default());
        assert_eq!(g.trees[0].cooldown, 0.);
    }

    #[test]
    fn e_leaves_trees_alone() {
        let mut g = lumberjack(&[(1, 0)]);
        for equipped in [true, false] {
            if !equipped {
                g.hotbar.unequip();
            }
            assert_eq!(g.target(), None);
            g.interact();
            assert_eq!((g.trees[0].cooldown, g.trees[0].hits), (0., 0));
        }
    }

    #[test]
    fn placed_machines_have_solid_footprints_and_reachable_interactions() {
        let mut game = Game::new();
        assert_eq!(game.machines, [None, None]);
        assert!(!game.place(Target::Feeder, game.player));
        assert!(!game.place(Target::Feeder, game.trees[0].at));
        assert!(!game.place(Target::Feeder, Point(27., 0.)));
        assert!(game.place(Target::Feeder, Point(0., 0.)));
        assert!(!game.place(Target::Mill, Point(0., 0.)));
        assert!(game.place(Target::Mill, Point(2., 0.)));
        game.update(1., Point(0., 1.));
        assert!(game.player.1 <= -0.8);
        assert_eq!(game.target(), Some(Target::Feeder));
        game.update(0.45, Point(1., 1.));
        assert!(game.clear(game.player));
        assert_eq!(game.target(), Some(Target::Mill));
        let route = Route(vec![Point(0., 0.), Point(1., 0.), Point(2., 0.)]);
        game.player = Point(1., 0.);
        assert!(!game.connect(route.clone()));
        game.player = Point(1., -1.);
        assert!(game.connect(route));
        assert!(!game.place(Target::Mill, Point(1., 0.)));
    }

    #[test]
    fn relocation_preserves_stock_and_finishes_active_work() {
        let mut game = test_game();
        game.line.stored = 6;
        assert!(game.connect(test_line().route));
        game.update(7., Point::default());
        assert!(game.line.running);
        assert!(game.place(Target::Mill, Point(4., 0.)));
        assert_eq!(game.line.route.len(), 0);
        assert_eq!(game.line.stored, 4);
        game.update(2., Point::default());
        assert_eq!(game.line.ready, 4);
        assert!(game.place(Target::Feeder, Point(2., 0.)));
        assert!(game.connect(Route(vec![Point(2., 0.), Point(3., 0.), Point(4., 0.)])));
        game.update(10., Point::default());
        assert_eq!(game.line.ready, 12);
    }

    #[test]
    fn straight_belts_and_turns_block_movement() {
        let mut game = test_game();
        assert!(game.connect(test_line().route));
        for x in [-2., -1., 0.] {
            game.player = Point(x, -1.);
            game.update(1., Point(0., 1.));
            assert!(game.player.1 <= -0.8);
        }
        game.player = Point(-1., 1.);
        game.update(1., Point(1., 0.));
        assert!(game.player.0 <= -0.8);
    }

    #[test]
    fn machine_blocks_motion_but_stays_in_reach() {
        let mut game = test_game();
        game.player = Point(0., MACHINE.1);
        game.update(1., Point(1., 0.));
        assert!(game.player.0 < MACHINE.0);
        assert_eq!(game.target(), Some(Target::Mill));
        game.interact();
        game.update(CYCLE * 3., Point::default());
        assert_eq!(game.line.ready, 0);
    }
}
