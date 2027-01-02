use crate::catalog::{
    BARE_HANDS, EnemyKind, HAND_RECIPES, Item, MachineKind, Place, Recipe, SourceKind, Stack, Work,
};
use crate::enemies::{Around, Enemies, Enemy, STEP as ENEMY_STEP};
use crate::factory::{Factory, Machine, Route, whole_rounds};
use crate::hotbar::{Hotbar, MOST};
use bevy::reflect::{Reflect, std_traits::ReflectDefault};

pub const EDGE: i32 = 26;
// Where a new game begins. The world gets more dangerous away from here.
pub const START: Point = Point(0., -2.);
pub const REACH: f32 = 1.65;
// The player's centre stays this far from machines and belts, on one axis at least.
pub const SOLID_GAP: f32 = 0.8;
const SPEED: f32 = 4.5;
// Hunger runs from 0, which is well fed, to this.
pub const STARVING: f32 = 100.;
// Hunger gained each second, so a full stomach lasts five minutes.
const APPETITE: f32 = STARVING / 300.;
// With less hunger than this, eating would waste most of even the smallest food.
const PECKISH: f32 = 5.;
// How fast a starving player walks, as a part of the normal speed.
const WEAK: f32 = 0.5;
// Seconds that loot is in the air after its source broke.
pub const TOSS: f32 = 0.35;
// Loot this close flies to the player,
const PULL: f32 = 1.25;
// and is picked up at this distance.
const GRAB: f32 = 0.3;
// Tiles per second at the start of a pull, and what it gains each second.
const PULL_SPEED: f32 = 2.;
const PULL_GAIN: f32 = 25.;
// Several, so that one stray click takes nothing apart.
pub const MACHINE_HITS: u32 = 3;
// Seconds after a hit until a machine stands firm again, so that stray clicks do not add up.
pub const MACHINE_SETTLES: f32 = 3.;
// The tool that takes any machine back.
const MACHINE_TOOL: Item = Item::Pickaxe;
// The sides of a machine's sprite in tiles, and how far its middle is above that of its tile.
pub const MACHINE_SPAN: f32 = 4. / 3.;
pub const MACHINE_RISE: f32 = 3. / 16.;
// What the player can take, from 0 in good health.
pub const MAX_HURT: f32 = 10.;
// Health that comes back each second, while the player is less hungry than this.
const HEALING: f32 = 1. / 6.;
const NOURISHED: f32 = STARVING / 2.;
// What a hit takes at least, whatever the player wears.
const LEAST_HURT: f32 = 0.5;
// Seconds after a hit in which nothing else hurts.
pub const SAFE: f32 = 0.8;
// The same after a fall, of which what comes before `SAFE` is for waking up.
pub const WAKING: f32 = SAFE + 0.9;
// A hit pushes the player away for this many seconds, at this speed in tiles per second.
const SHOVE: f32 = 0.15;
const SHOVE_SPEED: f32 = 5.;
// How many rows further up an enemy may stand and still be drawn over these.
const OVER_MACHINES: f32 = 0.5;
const OVER_SOURCES: f32 = 0.4;
pub const SWING: f32 = 0.38;
pub const IMPACT: f32 = 0.15;
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Point(pub f32, pub f32);

impl Point {
    // A tile-sized solid expanded by the player's foot collider.
    pub fn overlaps(self, tile: Self) -> bool {
        (self.0 - tile.0).abs() < SOLID_GAP && (self.1 - tile.1).abs() < SOLID_GAP
    }

    pub fn distance(self, other: Self) -> f32 {
        (self.0 - other.0).hypot(self.1 - other.1)
    }

    pub fn on_map(self) -> bool {
        self.0.abs() <= EDGE as f32 && self.1.abs() <= EDGE as f32
    }

    fn is_finite(self) -> bool {
        self.0.is_finite() && self.1.is_finite()
    }

    // Whether it is the middle of a tile on the map.
    pub fn is_tile(self) -> bool {
        self.on_map() && self.0.fract() == 0. && self.1.fract() == 0.
    }

    // The tile this point lies on.
    fn tile(self) -> Self {
        Self(self.0.round(), self.1.round())
    }
}

#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Source {
    pub kind: SourceKind,
    pub at: Point,
    // Seconds until it is back, or zero while it stands.
    pub cooldown: f32,
    // Hits taken since it last stood whole.
    pub hits: u32,
}

// One piece on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Loot {
    // Unique, so the drawing can follow one piece.
    pub id: u32,
    pub item: Item,
    // How many of the item one piece stands for.
    pub count: u32,
    pub at: Point,
    // Where it was thrown from.
    pub from: Point,
    // Seconds until it lies still and can be pulled.
    pub wait: f32,
    // Above zero once it is being pulled.
    pub speed: f32,
}

impl Default for Loot {
    fn default() -> Self {
        Self {
            id: 0,
            item: Item::default(),
            count: 1,
            at: Point::default(),
            from: Point::default(),
            wait: 0.,
            speed: 0.,
        }
    }
}

impl Source {
    pub fn stands(&self) -> bool {
        self.cooldown == 0.
    }

    fn drawn_over(&self, p: Point) -> bool {
        let spec = self.kind.spec();
        (p.0 - self.at.0).abs() <= 0.5 && (p.1 - self.at.1 - spec.rise).abs() <= spec.tall / 2.
    }
}

// Where the player crafts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workplace {
    Hands,
    // The id of a station.
    Machine(u32),
}

// What a swing can hit.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub enum Target {
    // The place of a source in `Game.sources`.
    Source(usize),
    // The id of a machine.
    Machine(u32),
}

#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Swing {
    // Nothing for bare hands.
    pub tool: Option<Item>,
    pub elapsed: f32,
    // World position in tile units, fixed when the swing starts.
    pub aim: Point,
    // Chosen at the click, so walking on does not turn a highlighted hit into a miss.
    target: Option<Target>,
    // Whether it hit an enemy, which shows only at the impact.
    landed: bool,
    // Where the player stood then, so the drawn arc keeps its direction while walking.
    pub from: Point,
}

impl Swing {
    pub fn hits(&self) -> bool {
        self.target.is_some() || self.landed
    }
}

// What the player wears. None of it is in the hotbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Worn {
    pub head: Option<Item>,
    pub body: Option<Item>,
}

impl Worn {
    pub fn at(&self, place: Place) -> Option<Item> {
        match place {
            Place::Head => self.head,
            Place::Body => self.body,
        }
    }

    pub fn put(&mut self, place: Place, item: Option<Item>) {
        match place {
            Place::Head => self.head = item,
            Place::Body => self.body = item,
        }
    }

    // How much less a hit takes.
    pub fn protection(&self) -> f32 {
        let worn = Place::ALL.into_iter().filter_map(|place| self.at(place));
        worn.filter_map(Item::gear).map(|(_, less)| less).sum()
    }

    // For a saved game: each piece is where it fits.
    fn is_sound(&self) -> bool {
        Place::ALL.into_iter().all(|place| {
            let item = self.at(place);
            item.is_none_or(|item| item.gear().is_some_and(|(fits, _)| fits == place))
        })
    }
}

// Something that happened, for sound and animation to react to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    // A swing starts at this aim.
    Swung(Point),
    // The tool bites into the source on this tile.
    Struck(SourceKind, Point),
    // That was the last bite, and the source breaks.
    Broke(SourceKind, Point),
    // A swing hurts an enemy here.
    Hurt(EnemyKind, Point),
    // That was its last health.
    Slain(EnemyKind, Point),
    // An enemy hurts the player, who is here.
    Wounded(Point),
    // That was the last health, and the player wakes at the start.
    Fell(Point),
    // The tool hits the machine on this tile.
    Knocked(Point),
    // That was the last hit, and the machine comes apart.
    Dismantled(Point),
    PickedUp(Point),
    Placed(Point),
    // A belt was connected to the machine here.
    Connected(Point),
    // Cargo that the machine cannot use falls here.
    Spilled(Point),
    Loaded(Point),
    Collected(Point),
    Ate,
    Wore(Item),
    TookOff(Item),
    // Something was crafted at this place.
    Crafted(Point),
    Equipped,
}

// The save holds all of this. Every struct in it has `reflect(Default)`, so that a field
// added later gets its default when an older save is read.
#[derive(Default, Reflect)]
#[reflect(Default)]
pub struct Game {
    pub player: Point,
    pub sources: Vec<Source>,
    pub drops: Vec<Loot>,
    // The id of the next piece of loot.
    pub looted: u32,
    pub hotbar: Hotbar,
    pub worn: Worn,
    pub swing: Option<Swing>,
    pub factory: Factory,
    pub enemies: Enemies,
    // From 0 to `STARVING`.
    pub hunger: f32,
    // Damage taken, from 0 and below `MAX_HURT`.
    pub hurt: f32,
    // Seconds left in which nothing hurts, up to `WAKING`.
    pub safe: f32,
    // Away from the last attack, with a length of one. Nothing after a fall.
    pub shoved: Point,
    // What happened since somebody last took this list.
    #[reflect(ignore)]
    pub events: Vec<Event>,
}

pub fn noise(x: i32, y: i32) -> u32 {
    let n = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    n ^ (n >> 16)
}

// Within a few steps of the start, so that the first tools take no searching. No other branch
// lies close, so there is wood here for both of them.
const FIRST_FINDS: [(SourceKind, i32, i32); 7] = [
    (SourceKind::Branch, 2, -1),
    (SourceKind::Branch, -3, -3),
    (SourceKind::Branch, 1, 1),
    (SourceKind::Branch, -4, -1),
    (SourceKind::Pebble, 1, -3),
    (SourceKind::Pebble, -1, 0),
    (SourceKind::Pebble, 4, -1),
];

// Leaves the starting clearing, two travel lanes and two tiles south of the clearing open.
fn is_wild(x: i32, y: i32) -> bool {
    let open = matches!((x, y), (2 | 4, -4));
    (x.abs() > 5 || y.abs() > 3) && x != 0 && y != 0 && !open
}

impl Game {
    pub fn new() -> Self {
        let mut game = Self {
            player: START,
            ..Self::default()
        };
        game.enemies.wild = true;
        for (x, y) in [(-2, -2), (-5, 1), (-4, -3), (5, 2), (5, -2)] {
            game.put(SourceKind::Tree, x, y);
        }
        for y in -EDGE..=EDGE {
            for x in -EDGE..=EDGE {
                if is_wild(x, y) && noise(x, y) % 100 < 21 {
                    game.put(SourceKind::Tree, x, y);
                }
            }
        }
        for (kind, x, y) in FIRST_FINDS {
            game.put(kind, x, y);
        }
        for p in game.scatter(3, 4) {
            game.put(SourceKind::Mushroom, p.0 as i32, p.1 as i32);
        }
        for p in game.scatter(5, 5) {
            let (x, y) = (p.0 as i32, p.1 as i32);
            let ore = noise(x + 7 * EDGE, y) % 5 < 2;
            let kind = if ore {
                SourceKind::BronzeRock
            } else {
                SourceKind::Rock
            };
            game.put(kind, x, y);
        }
        // Chosen by eye, so that several of each lie around the clearing.
        let loose = [(9, 5, SourceKind::Branch), (11, 3, SourceKind::Pebble)];
        for (use_number, percent, kind) in loose {
            for p in game.scatter(use_number, percent) {
                game.put(kind, p.0 as i32, p.1 as i32);
            }
        }
        game
    }

    // Free wild tiles that are in view, this many in a hundred. Each use needs an odd number
    // of its own, so that two of them do not pick the same tiles.
    fn scatter(&self, use_number: i32, percent: u32) -> Vec<Point> {
        let shift = use_number * EDGE;
        let tiles = (-EDGE..=EDGE).flat_map(|y| (-EDGE..=EDGE).map(move |x| (x, y)));
        tiles
            .filter(|&(x, y)| is_wild(x, y) && noise(x + shift, y - shift) % 100 < percent)
            .map(|(x, y)| Point(x as f32, y as f32))
            .filter(|&p| {
                // The crown of a tree hides the tile behind it.
                let crown = |s: &Source| s.kind.spec().tall > 1. && s.at == Point(p.0, p.1 - 1.);
                let hides = |s: &Source| s.at == p || crown(s);
                !self.sources.iter().any(hides) && self.free(p)
            })
            .collect()
    }

    // A save may be old or edited by hand. This refuses what would make the game panic or
    // hang later, and machines or belts that no player could have placed.
    pub fn is_sound(&self) -> bool {
        let time = |t: f32| t >= 0. && t.is_finite();
        self.player.on_map()
            && self.factory.is_sound()
            && self.enemies.is_sound()
            && self
                .sources
                .iter()
                .all(|s| s.at.on_map() && time(s.cooldown) && s.hits < s.kind.spec().hits)
            && self.drops.iter().all(|loot| {
                (1..=MOST).contains(&loot.count)
                    && loot.at.on_map()
                    && loot.from.is_finite()
                    && time(loot.wait)
                    && time(loot.speed)
            })
            && (0. ..=STARVING).contains(&self.hunger)
            && (0. ..MAX_HURT).contains(&self.hurt)
            && (0. ..=WAKING).contains(&self.safe)
            && self.shoved.distance(Point::default()) < 1.1
            && self.swing.as_ref().is_none_or(|s| {
                time(s.elapsed)
                    && s.aim.is_finite()
                    && s.from.is_finite()
                    && s.target.is_none_or(|target| match target {
                        Target::Source(i) => i < self.sources.len(),
                        Target::Machine(id) => self.factory.has_given(id),
                    })
            })
            && self.hotbar.is_sound()
            && self.worn.is_sound()
    }

    pub fn can_place(&self, p: Point) -> bool {
        self.free(p)
            && !self.enemies.touch(p)
            && !self.factory.belts.iter().any(|b| b.route.0.contains(&p))
            && self.factory.machines.iter().all(|m| m.at.distance(p) >= 2.)
    }

    // Puts a carried machine down.
    pub fn place(&mut self, kind: MachineKind, p: Point) -> bool {
        let item = kind.spec().item;
        if self.hotbar.count(item) == 0 || !self.set_up(kind, p) {
            return false;
        }
        self.hotbar.spend(item, 1);
        true
    }

    // Stands a machine where there is room, whether or not one is carried.
    pub fn set_up(&mut self, kind: MachineKind, p: Point) -> bool {
        if !self.can_place(p) {
            return false;
        }
        self.factory.place(kind, p);
        self.events.push(Event::Placed(p));
        true
    }

    // Whether a belt between these ends may cover this tile. It replaces any belt
    // that one of them has.
    pub fn allows_belt(&self, p: Point, ends: [Point; 2]) -> bool {
        let f = &self.factory;
        self.free(p)
            && !self.enemies.touch(p)
            && (ends.contains(&p) || f.machine_at(p).is_none())
            && !f.belts.iter().any(|b| {
                let replaced = b
                    .route
                    .ends()
                    .is_some_and(|e| e.iter().any(|p| ends.contains(p)));
                !replaced && b.route.tiles().contains(&p)
            })
    }

    // A tile on the map with nothing at all on it. Enemies do not count, as they move on, but what
    // is solid must also wait for them, or it would hold them for good.
    pub fn is_vacant(&self, p: Point) -> bool {
        self.free(p) && !self.factory.covers(p)
    }

    // The same, except that machines and belts do not count.
    fn free(&self, p: Point) -> bool {
        p.is_tile()
            && !self.player.overlaps(p)
            && !self.sources.iter().any(|s| s.stands() && s.at == p)
            && !self.drops.iter().any(|loot| loot.at.tile() == p)
    }

    // From a machine that feeds belts to one that takes them.
    pub fn connect(&mut self, route: Route) -> bool {
        let Some(ends) = route.ends() else {
            return false;
        };
        let f = &self.factory;
        let [Some(from), Some(to)] = ends.map(|p| f.machine_at(p)) else {
            return false;
        };
        if !f.get(from).is_some_and(|m| m.kind.feeds_belts())
            || !f.get(to).is_some_and(|m| m.kind.takes_belts())
            || !route.is_connected()
            || !route.0.iter().all(|&p| self.allows_belt(p, ends))
        {
            return false;
        }
        if !f.belts.iter().any(|b| b.route == route) {
            self.events.push(Event::Connected(ends[1]));
            self.factory.connect(from, to, route);
        }
        true
    }

    pub fn put(&mut self, kind: SourceKind, x: i32, y: i32) {
        self.sources.push(Source {
            kind,
            at: Point(x as f32, y as f32),
            cooldown: 0.,
            hits: 0,
        });
    }

    // Lies there at once.
    #[cfg(any(test, debug_assertions))]
    pub fn drop(&mut self, item: Item, at: Point) {
        self.throw(item, 1, at, at, 0.);
    }

    fn throw(&mut self, item: Item, count: u32, from: Point, at: Point, wait: f32) {
        self.drops.push(Loot {
            id: self.looted,
            item,
            count,
            at,
            from,
            wait,
            speed: 0.,
        });
        self.looted = self.looted.wrapping_add(1);
    }

    // The closest machine in reach.
    pub fn target(&self) -> Option<u32> {
        let machines = self.factory.machines.iter();
        machines
            .map(|m| (m.id, self.player.distance(m.at)))
            .filter(|&(_, distance)| distance <= REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    fn fits_hand(&self, source: usize) -> bool {
        let tool = self.sources[source].kind.spec().tool;
        tool.is_some_and(|tool| self.hotbar.held() == Some(tool))
    }

    // The standing source drawn in front at this point, in reach or not.
    fn front_source(&self, aim: Point) -> Option<usize> {
        (0..self.sources.len())
            .filter(|&i| self.sources[i].stands() && self.sources[i].drawn_over(aim))
            .min_by(|&a, &b| self.sources[a].at.1.total_cmp(&self.sources[b].at.1))
    }

    // What E would harvest by hand: the source in front at this point, in reach and in need of
    // no tool. What is held makes no difference.
    pub fn find_at(&self, aim: Point) -> Option<usize> {
        self.front_source(aim).filter(|&i| {
            let source = &self.sources[i];
            source.kind.spec().tool.is_none() && self.player.distance(source.at) <= REACH
        })
    }

    // Harvests it, and says whether there was something.
    pub fn harvest(&mut self, aim: Point) -> bool {
        let find = self.find_at(aim);
        if let Some(i) = find {
            self.strike(i);
        }
        find.is_some()
    }

    // Whether an enemy in reach of what is held is drawn over this point, in front of a row that
    // is this far up at most. Enemies are drawn over what stands on their own row.
    fn enemy_before(&self, aim: Point, row: f32) -> bool {
        let over = |e: &Enemy| (e.at.0 - aim.0).abs() <= 0.5 && (e.at.1 - aim.1).abs() <= 0.5;
        let near = |e: &Enemy| self.player.distance(e.at) <= REACH;
        let mut all = self.enemies.list.iter();
        self.damage().is_some() && all.any(|e| over(e) && near(e) && e.at.1 < row)
    }

    // Whether a swing of what is held goes for something drawn in front of a machine on this row:
    // an enemy, or a source that it fits.
    pub fn aims_before(&self, aim: Point, row: f32) -> bool {
        let source = self.front_source(aim);
        self.enemy_before(aim, row + OVER_MACHINES)
            || source.is_some_and(|i| self.fits_hand(i) && self.sources[i].at.1 <= row)
    }

    // Whether a swing of what is held takes such a machine apart, so that a click on one lays
    // no belt.
    pub fn takes_apart(&self, kind: MachineKind) -> bool {
        match self.hotbar.held() {
            Some(held) => held == MACHINE_TOOL,
            None => kind.is_handmade(),
        }
    }

    // What a swing of the held tool would hit. What is drawn in front takes the aim, even when
    // it is out of reach or needs another tool. Machines only count for what takes them apart.
    // An enemy in front is no target, because a swing hits all in its arc, but it keeps the swing
    // from what is behind it.
    pub fn target_at(&self, aim: Point) -> Option<Target> {
        let mut machines = self.factory.machines.iter();
        let machine = machines.find(|m| self.takes_apart(m.kind) && m.drawn_over(aim));
        let near = |at| self.player.distance(at) <= REACH;
        match self.front_source(aim) {
            // A source on the same row is drawn over the machine.
            Some(i) if machine.is_none_or(|m| self.sources[i].at.1 <= m.at.1) => {
                let at = self.sources[i].at;
                let hit =
                    self.fits_hand(i) && near(at) && !self.enemy_before(aim, at.1 + OVER_SOURCES);
                hit.then_some(Target::Source(i))
            }
            _ => machine
                .filter(|m| near(m.at) && !self.enemy_before(aim, m.at.1 + OVER_MACHINES))
                .map(|m| Target::Machine(m.id)),
        }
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

    // What a hit with what is held takes from an enemy. Nothing for what is not swung.
    fn damage(&self) -> Option<f32> {
        self.hotbar.held().map_or(Some(BARE_HANDS), Item::damage)
    }

    // Whether a swing at this point would hit an enemy, if none of them moved.
    pub fn threatens(&self, aim: Point) -> bool {
        let Point(x, y) = self.player;
        let toward = Point(aim.0 - x, aim.1 - y);
        self.damage().is_some() && self.enemies.in_arc(self.player, toward)
    }

    pub fn swing_at(&mut self, aim: Point) {
        let tool = self.hotbar.held();
        let target = self.target_at(aim);
        // Bare hands do not swing at the air.
        let swings = tool.map_or(target.is_some() || self.threatens(aim), Item::swings);
        if self.swing.is_none() && swings {
            self.swing = Some(Swing {
                tool,
                elapsed: 0.,
                aim,
                target,
                landed: false,
                from: self.player,
            });
            self.events.push(Event::Swung(aim));
        }
    }

    fn advance_swing(&mut self, dt: f32) {
        let Some(mut swing) = self.swing.take() else {
            return;
        };
        if self.hotbar.held() != swing.tool {
            return;
        }
        let before = swing.elapsed;
        swing.elapsed += dt;
        if before < IMPACT && swing.elapsed >= IMPACT {
            match swing.target {
                Some(Target::Source(i)) => self.strike(i),
                Some(Target::Machine(id)) => self.knock(id),
                None => {}
            }
            let toward = Point(swing.aim.0 - swing.from.0, swing.aim.1 - swing.from.1);
            swing.landed = self.fight(toward);
        }
        if swing.elapsed < SWING {
            self.swing = Some(swing);
        }
    }

    // Hits every enemy in this direction that is in reach now, and says whether there was one.
    fn fight(&mut self, toward: Point) -> bool {
        let Some(damage) = self.damage() else {
            return false;
        };
        let hit = self.enemies.hit(self.player, toward, damage);
        for enemy in &hit {
            self.events.push(Event::Hurt(enemy.kind, enemy.at));
            if enemy.is_slain() {
                self.slay(enemy);
            }
        }
        !hit.is_empty()
    }

    // All that follows from the end of an enemy, which is gone from the list by now.
    fn slay(&mut self, enemy: &Enemy) {
        self.events.push(Event::Slain(enemy.kind, enemy.at));
        let pieces = self.enemies.loot(enemy.kind);
        self.leave(&pieces, enemy.at);
    }

    // Throws the loot of an enemy to its tile, so that it blocks no other. They are of different
    // kinds, and lie in rows of two as far apart as the tile allows, from the far side on.
    fn leave(&mut self, pieces: &[Item], from: Point) {
        const APART: f32 = 0.43;
        let tile = from.tile();
        let (dx, dy) = (from.0 - self.player.0, from.1 - self.player.1);
        let (ax, ay) = if dx.abs() >= dy.abs() {
            (1_f32.copysign(dx), 0.)
        } else {
            (0., 1_f32.copysign(dy))
        };
        let back = 2. * APART / (pieces.len().div_ceil(2).max(2) - 1) as f32;
        let edge = EDGE as f32;
        for (i, &item) in pieces.iter().enumerate() {
            let alone = i % 2 == 0 && i + 1 == pieces.len();
            let across = if alone { 0. } else { [APART, -APART][i % 2] };
            let ahead = APART - (i / 2) as f32 * back;
            let at = Point(
                (tile.0 + ax * ahead - ay * across).clamp(-edge, edge),
                (tile.1 + ay * ahead + ax * across).clamp(-edge, edge),
            );
            self.throw(item, 1, from, at, TOSS + i as f32 * 0.06);
        }
    }

    fn strike(&mut self, i: usize) {
        let source = &mut self.sources[i];
        if !source.stands() {
            return;
        }
        let (kind, at) = (source.kind, source.at);
        source.hits += 1;
        self.events.push(Event::Struck(kind, at));
        if source.hits == kind.spec().hits {
            source.hits = 0;
            source.cooldown = kind.spec().regrow;
            self.events.push(Event::Broke(kind, at));
            self.spill(kind, at);
        }
    }

    fn knock(&mut self, id: u32) {
        let Some(machine) = self.factory.get_mut(id) else {
            return;
        };
        machine.hits += 1;
        machine.settles = MACHINE_SETTLES;
        let (hits, at) = (machine.hits, machine.at);
        self.events.push(Event::Knocked(at));
        if hits == MACHINE_HITS
            && let Some(machine) = self.factory.remove(id)
        {
            self.events.push(Event::Dismantled(at));
            self.dismantle(&machine);
        }
    }

    // Leaves a machine and all that it held on its tile, one piece for each kind. They lie in
    // zigzag rows of up to three, from the side of the player, so that each can be told apart
    // and little walking brings them in.
    fn dismantle(&mut self, machine: &Machine) {
        const ACROSS: f32 = 0.45;
        let from = machine.at;
        let (dx, dy) = (self.player.0 - from.0, self.player.1 - from.1);
        let (ax, ay) = if dx.abs() >= dy.abs() {
            (dx.signum(), 0.)
        } else {
            (0., dy.signum())
        };
        let contents = machine.contents();
        let pieces = contents.stacks();
        let rows = pieces.len().div_ceil(3);
        let back = 0.5 / (rows.max(3) - 1) as f32;
        let edge = EDGE as f32;
        for (i, &Stack { item, count }) in pieces.iter().enumerate() {
            let (row, column) = (i / 3, i % 3);
            let in_row = (pieces.len() - row * 3).min(3);
            let across = (column as f32 - (in_row - 1) as f32 / 2.) * ACROSS;
            let ahead = 0.42 - row as f32 * back - (column % 2) as f32 * 0.38;
            let at = Point(
                (from.0 + ax * ahead - ay * across).clamp(-edge, edge),
                (from.1 + ay * ahead + ax * across).clamp(-edge, edge),
            );
            self.throw(item, count, from, at, TOSS + i as f32 * 0.06);
        }
    }

    // Throws what was in a source over the far side of its own tile. What is harvested by hand
    // hops towards the player and then follows from any distance, so it is never left unnoticed.
    fn spill(&mut self, kind: SourceKind, from: Point) {
        let (dx, dy) = (from.0 - self.player.0, from.1 - self.player.1);
        let length = dx.hypot(dy);
        let (dx, dy) = if length > 0. {
            (dx / length, dy / length)
        } else {
            (0., 1.)
        };
        let by_hand = kind.spec().tool.is_none();
        let toward = if by_hand { -1. } else { 1. };
        let edge = EDGE as f32;
        let drops = kind.spec().drops.iter();
        let pieces: Vec<Item> = drops
            .flat_map(|&(item, count)| (0..count).map(move |_| item))
            .collect();
        for (i, &item) in pieces.iter().enumerate() {
            // From -1 on one side to 1 on the other. The middle one flies farthest.
            let side = if pieces.len() > 1 {
                i as f32 / (pieces.len() - 1) as f32 * 2. - 1.
            } else {
                0.
            };
            let (ahead, across) = (toward * (0.4 - 0.15 * side.abs()), 0.3 * side);
            let at = Point(
                (from.0 + dx * ahead - dy * across).clamp(-edge, edge),
                (from.1 + dy * ahead + dx * across).clamp(-edge, edge),
            );
            let wait = kind.spec().breaks + TOSS + i as f32 * 0.06;
            self.throw(item, 1, from, at, wait);
            if by_hand && let Some(loot) = self.drops.last_mut() {
                loot.speed = PULL_SPEED;
            }
        }
    }

    // Drops cargo that the machine at the end of a belt cannot use next to that machine.
    fn spill_over(&mut self, item: Item, belt: usize) {
        let belt = &self.factory.belts[belt];
        let Some(&Machine { at: machine, .. }) = self.factory.get(belt.to) else {
            return;
        };
        let end = belt.route.tiles().last().copied().unwrap_or(machine);
        let beside = [
            (1., 0.),
            (-1., 0.),
            (0., -1.),
            (0., 1.),
            (1., -1.),
            (-1., -1.),
            (1., 1.),
            (-1., 1.),
        ];
        let open = |p: &Point| {
            p.on_map()
                && !self.factory.covers(*p)
                && !self.sources.iter().any(|s| s.stands() && s.at == *p)
        };
        // With no room at all it stays on the end of the belt, where it can be reached too.
        let tile = beside
            .map(|(x, y)| Point(machine.0 + x, machine.1 + y))
            .into_iter()
            .find(open)
            .unwrap_or(end);
        // A loose pile, inside its tile and on the map.
        let n = noise(self.looted as i32, 0);
        let [x, y] = [0, 8].map(|shift| ((n >> shift) & 255) as f32 / 255. * 0.6 - 0.3);
        let edge = EDGE as f32;
        let at = Point(
            (tile.0 + x).clamp(-edge, edge),
            (tile.1 + y).clamp(-edge, edge),
        );
        self.throw(item, 1, end, at, TOSS);
        self.events.push(Event::Spilled(at));
    }

    // The only way to a list of recipes. A machine that is gone or does not craft has none.
    pub fn recipes_at(&self, workplace: Workplace) -> &'static [Recipe] {
        match workplace {
            Workplace::Hands => HAND_RECIPES,
            Workplace::Machine(id) => self.factory.get(id).map_or(&[], |m| m.kind.crafted()),
        }
    }

    // Where a product comes from, if the workplace is there and close enough to use.
    fn workbench(&self, workplace: Workplace) -> Option<Point> {
        match workplace {
            Workplace::Hands => Some(self.player),
            Workplace::Machine(id) => {
                let at = self.factory.get(id)?.at;
                (self.player.distance(at) <= REACH).then_some(at)
            }
        }
    }

    // Whether the player can use this workplace from where they stand.
    pub fn in_reach(&self, workplace: Workplace) -> bool {
        self.workbench(workplace).is_some()
    }

    // The recipe for this, if the player is at its workplace and has all it takes.
    fn craftable(&self, workplace: Workplace, output: Item) -> Option<(&'static Recipe, Point)> {
        let from = self.workbench(workplace)?;
        let mut recipes = self.recipes_at(workplace).iter();
        let recipe = recipes.find(|r| r.output.0 == output)?;
        let has = |&(item, count): &(Item, u32)| self.hotbar.count(item) >= count;
        recipe.inputs.iter().all(has).then_some((recipe, from))
    }

    pub fn can_craft(&self, workplace: Workplace, output: Item) -> bool {
        self.craftable(workplace, output).is_some()
    }

    // Spends the ingredients and throws the product to the player, who picks it up as loot. It
    // stays on the ground while the bar has no room, so nothing is lost.
    pub fn craft(&mut self, workplace: Workplace, output: Item) -> bool {
        let Some((recipe, from)) = self.craftable(workplace, output) else {
            return false;
        };
        for &(item, count) in recipe.inputs {
            self.hotbar.spend(item, count);
        }
        let (item, count) = recipe.output;
        self.throw(item, count, from, self.player, TOSS);
        // It follows a player who walks on, who would be out of its pull by the time it lands.
        if let Some(loot) = self.drops.last_mut() {
            loot.speed = PULL_SPEED;
        }
        self.events.push(Event::Crafted(from));
        true
    }

    // Collects what the machine in reach has made, and fills it from the bar.
    pub fn interact(&mut self) {
        let Some(id) = self.target() else { return };
        let Some(machine) = self.factory.get_mut(id) else {
            return;
        };
        // A kind that does not fit in the bar stays in the machine.
        let mut collected = false;
        for Stack { item, count } in machine.ready.stacks().to_vec() {
            if self.hotbar.add(item, count) {
                machine.ready.remove(item, count);
                collected = true;
            }
        }
        if collected {
            self.events.push(Event::Collected(machine.at));
        }
        // What is held goes in alone, as a whole stack. Otherwise a machine that processes takes
        // only complete rounds, and a feeder everything that is of use to the machine at the
        // other end of its belt.
        let kind = machine.kind;
        let far_end = self.factory.belt_at(id);
        let far_end = far_end.and_then(|belt| self.factory.get(belt.to));
        let user = far_end.map_or(kind, |m| m.kind);
        let Some(machine) = self.factory.get_mut(id) else {
            return;
        };
        let all = |item| (item, self.hotbar.count(item));
        let load: Vec<(Item, u32)> = match (self.hotbar.held(), kind.spec().work) {
            (Some(held), _) if kind.accepts(held) => vec![all(held)],
            (_, Work::Passes) => user.inputs().map(all).collect(),
            (_, Work::Processes { .. }) => {
                let rounds = whole_rounds(kind.spec().recipes, &machine.stock, &self.hotbar);
                rounds.stacks().iter().map(|s| (s.item, s.count)).collect()
            }
            (_, Work::Crafts) => Vec::new(),
        };
        let mut loaded = 0;
        for (item, count) in load {
            self.hotbar.spend(item, count);
            machine.stock.add(item, count);
            loaded += count;
        }
        if loaded > 0 {
            self.events.push(Event::Loaded(machine.at));
            machine.start();
            self.factory.feed();
        }
    }

    // Takes one of what is held. After the last one the hand is empty for good, or what is picked up
    // next would land in it, in the middle of a fight with bare hands.
    fn use_held(&mut self, item: Item) {
        self.hotbar.spend(item, 1);
        if self.hotbar.held().is_none() {
            self.hotbar.unequip();
        }
    }

    // Eats one of the held food.
    pub fn eat(&mut self) {
        let Some(item) = self.hotbar.held() else {
            return;
        };
        let Some(food) = item.food() else { return };
        if self.hunger >= PECKISH {
            self.use_held(item);
            self.hunger = (self.hunger - food).max(0.);
            self.events.push(Event::Ate);
        }
    }

    // Puts on one of the held gear. What was worn there goes to the bar, in place of the held
    // piece if that was the only one. Changes nothing when the bar has no room for it.
    pub fn wear(&mut self) {
        let Some((slot, item)) = self.hotbar.equipped.zip(self.hotbar.held()) else {
            return;
        };
        let Some((place, _)) = item.gear() else {
            return;
        };
        let old = self.worn.at(place);
        if old == Some(item) {
            return;
        }
        let bar = &mut self.hotbar;
        match old {
            Some(old) if bar.count(item) == 1 && bar.count(old) == 0 => {
                bar.slots[slot] = Some(Stack {
                    item: old,
                    count: 1,
                });
            }
            Some(old) if !bar.add(old, 1) => return,
            _ => self.use_held(item),
        }
        self.worn.put(place, Some(item));
        self.events.push(Event::Wore(item));
    }

    // Returns what is worn here to the bar. It stays on when the bar has no room.
    pub fn take_off(&mut self, place: Place) {
        if let Some(item) = self.worn.at(place)
            && self.hotbar.add(item, 1)
        {
            self.worn.put(place, None);
            self.events.push(Event::TookOff(item));
        }
    }

    pub fn clear(&self, p: Point) -> bool {
        !self.factory.tiles().any(|tile| p.overlaps(tile))
            && self
                .sources
                .iter()
                .all(|s| !s.stands() || p.distance(s.at) >= s.kind.spec().gap)
    }

    pub fn update(&mut self, dt: f32, input: Point) {
        for (item, belt) in self.factory.advance(dt) {
            self.spill_over(item, belt);
        }
        self.hunger = (self.hunger + APPETITE * dt).min(STARVING);
        for source in &mut self.sources {
            let gap = source.kind.spec().gap;
            if !source.stands()
                && self.player.distance(source.at) >= gap
                && self
                    .enemies
                    .list
                    .iter()
                    .all(|e| e.at.distance(source.at) >= gap)
                && !self.factory.covers(source.at)
                && !self.drops.iter().any(|loot| loot.at.tile() == source.at)
            {
                source.cooldown = (source.cooldown - dt).max(0.);
            }
        }
        self.walk(dt, input);
        self.gather(dt);
        self.advance_swing(dt);
        self.advance_enemies(dt);
    }

    fn advance_enemies(&mut self, dt: f32) {
        // Taken out, so that they can look at the rest of the game while they change.
        let mut enemies = std::mem::take(&mut self.enemies);
        enemies.pass(dt);
        while enemies.is_due() {
            // In the same steps, so that a slow frame holds as many hits as quick ones do.
            self.recover();
            let blows = enemies.advance(&Around {
                player: self.player,
                clear: &|p| self.clear(p),
                vacant: &|p| self.is_vacant(p),
            });
            for blow in blows {
                self.wound(blow.damage, blow.from);
            }
        }
        self.enemies = enemies;
    }

    // One step of what follows a hit: the push, a short time without another, and healing.
    fn recover(&mut self) {
        if self.safe > SAFE - SHOVE && self.shoved != Point::default() {
            let length = SHOVE_SPEED * ENEMY_STEP;
            self.shift(Point(self.shoved.0 * length, self.shoved.1 * length));
        }
        self.safe = (self.safe - ENEMY_STEP).max(0.);
        if self.hunger < NOURISHED {
            self.hurt = (self.hurt - HEALING * ENEMY_STEP).max(0.);
        }
    }

    // Everything that hurts the player goes through here. What they wear takes a part of it.
    fn wound(&mut self, amount: f32, from: Point) {
        if self.safe > 0. {
            return;
        }
        self.hurt += (amount - self.worn.protection()).max(LEAST_HURT);
        self.safe = SAFE;
        self.events.push(Event::Wounded(self.player));
        let (dx, dy) = (self.player.0 - from.0, self.player.1 - from.1);
        let length = dx.hypot(dy);
        self.shoved = if length > 0. {
            Point(dx / length, dy / length)
        } else {
            Point(0., -1.)
        };
        if self.hurt >= MAX_HURT {
            self.fall();
        }
    }

    // The player wakes at the start in good health and with everything they had.
    fn fall(&mut self) {
        self.events.push(Event::Fell(self.player));
        self.player = self.bed();
        self.hurt = 0.;
        self.safe = WAKING;
        self.shoved = Point::default();
        self.swing = None;
    }

    // The start, or the nearest free tile to it when something was built there.
    fn bed(&self) -> Point {
        let tiles = (-EDGE..=EDGE).flat_map(|y| (-EDGE..=EDGE).map(move |x| (x, y)));
        let tiles = tiles.map(|(x, y)| Point(x as f32, y as f32));
        let clear = tiles.filter(|&p| self.clear(p));
        clear
            .min_by(|a, b| a.distance(START).total_cmp(&b.distance(START)))
            .unwrap_or(START)
    }

    // Pulls loot that is close to the player and picks up what arrives.
    fn gather(&mut self, dt: f32) {
        let player = self.player;
        self.drops.retain_mut(|loot| {
            if loot.wait > 0. {
                loot.wait = (loot.wait - dt).max(0.);
                return true;
            }
            // It stays where it is while the bar is full.
            if !self.hotbar.has_room(loot.item) {
                loot.speed = 0.;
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
                self.hotbar.add(loot.item, loot.count);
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
        for _ in 0..steps as usize {
            self.shift(Point(input.0 * scale, input.1 * scale));
        }
    }

    // Moves the player this little, along each axis by itself to slide along what is solid.
    fn shift(&mut self, by: Point) {
        let edge = EDGE as f32;
        let Point(x, y) = self.player;
        let next = Point((x + by.0).clamp(-edge, edge), y);
        if self.clear(next) {
            self.player = next;
        }
        let next = Point(self.player.0, (y + by.1).clamp(-edge, edge));
        if self.clear(next) {
            self.player = next;
        }
    }
}

#[cfg(test)]
pub use crate::factory::{FEEDER, MACHINE, test_route};

// What most tests work with: a new game with two feeders and a mill in the bar, and tools and
// machines on the ground. Without the finds by the start, so that the tiles there are free, and
// without enemies.
#[cfg(test)]
pub fn kitted_game() -> Game {
    let mut game = Game::new();
    game.enemies.wild = false;
    let found = |s: &Source| {
        let mut finds = FIRST_FINDS.iter();
        finds.any(|&(kind, x, y)| s.kind == kind && s.at == Point(x as f32, y as f32))
    };
    game.sources.retain(|s| !found(s));
    game.hotbar.add(Item::Feeder, 2);
    game.hotbar.add(Item::Mill, 1);
    game.drop(Item::Axe, Point(2., -2.));
    game.drop(Item::Stove, Point(-1., -3.));
    game.drop(Item::Pickaxe, Point(2., -4.));
    game.drop(Item::Furnace, Point(4., -4.));
    game
}

// The same with the feeder and the mill in place.
#[cfg(test)]
pub fn test_game() -> Game {
    let mut game = kitted_game();
    game.install(FEEDER, MACHINE);
    game
}

// The same with a belt between them, and the player at the feeder.
#[cfg(test)]
pub fn test_line() -> Game {
    let mut game = test_game();
    game.factory.connect(0, 1, test_route());
    game.player = Point(FEEDER.0, FEEDER.1 - 1.);
    game
}

#[cfg(test)]
impl Game {
    // Puts a feeder and a mill here without a look at what is in the way.
    pub fn install(&mut self, feeder: Point, mill: Point) {
        self.factory.place(MachineKind::Feeder, feeder);
        self.factory.place(MachineKind::Mill, mill);
    }

    // Where the feeder and the mill are.
    pub fn spots(&self) -> [Option<Point>; 2] {
        [MachineKind::Feeder, MachineKind::Mill].map(|k| self.factory.machine(k).map(|m| m.at))
    }

    pub fn machine(&self, kind: MachineKind) -> &Machine {
        self.factory.machine(kind).unwrap()
    }

    // Takes an item from the bar in hand.
    fn hold(&mut self, item: Item) {
        let held = |s: &Option<Stack>| s.is_some_and(|s| s.item == item);
        let slot = self.hotbar.slots.iter().position(held).unwrap();
        self.hotbar.equipped = Some(slot);
    }

    // The wood in the feeder.
    pub fn stored(&self) -> u32 {
        self.machine(MachineKind::Feeder).stock.count(Item::Wood)
    }

    pub fn mill(&self) -> &Machine {
        self.machine(MachineKind::Mill)
    }

    // The belt that was laid last.
    pub fn belt(&self) -> &crate::factory::Belt {
        self.factory.belts.last().unwrap()
    }

    // Whether the machine closest to the player is of this kind.
    fn targets(&self, kind: MachineKind) -> bool {
        self.target() == self.factory.find(kind)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{SourceSpec, Stack};
    use crate::enemies::{Mind, STRIKE, STUN};
    use crate::factory::{BELT_LEN, ROUTE, STEP, TICKS_PER_TILE};
    use crate::hotbar::SLOTS;
    const END: usize = TICKS_PER_TILE * BELT_LEN;
    const LAST_CENTER: usize = END - TICKS_PER_TILE / 2;
    const TREE: &SourceSpec = SourceKind::Tree.spec();
    const LOGS: u32 = TREE.drops[0].1;
    const COOK: f32 = MachineKind::Stove.spec().recipes[0].seconds;
    const CYCLE: f32 = MachineKind::Mill.spec().recipes[0].seconds;
    const PLANKS_PER_LOG: u32 = MachineKind::Mill.spec().recipes[0].output.1;
    #[test]
    fn harvest_load_leave_return_collect() {
        let mut g = test_line();
        g.player = Point(0., -2.);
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
        assert!(g.targets(MachineKind::Feeder));
        g.interact();
        assert_eq!((g.hotbar.count(Item::Wood), g.belt().cargo.len()), (0, 1));
        g.update(1., Point(0., -1.));
        g.update(6., Point::default());
        g.interact();
        assert_eq!(
            (
                g.mill().ready.count(Item::Planks),
                g.hotbar.count(Item::Planks)
            ),
            (2, 0)
        );
        g.player = Point(MACHINE.0, MACHINE.1 - 1.);
        g.hotbar.take(Item::Wood);
        g.hotbar.add(Item::Wood, 1);
        g.interact();
        g.interact();
        // The same press that collects puts the carried log in.
        assert_eq!(
            (
                g.mill().ready.count(Item::Planks),
                g.hotbar.count(Item::Planks),
                g.hotbar.count(Item::Wood)
            ),
            (0, 2, 0)
        );
        assert!(g.mill().working.is_some());
    }

    #[test]
    fn every_action_is_reported_once_and_idle_ones_are_not() {
        use Event::*;
        let mut g = kitted_game();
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
        for _ in 1..TREE.hits {
            chop(&mut g, aim);
            assert_eq!(happened(&mut g), [Swung(aim), Struck(SourceKind::Tree, at)]);
        }
        chop(&mut g, aim);
        assert_eq!(
            happened(&mut g),
            [
                Swung(aim),
                Struck(SourceKind::Tree, at),
                Broke(SourceKind::Tree, at)
            ]
        );
        g.player = at;
        rest(&mut g, 2.);
        let picked = happened(&mut g);
        assert_eq!(picked.len(), LOGS as usize);
        assert!(picked.iter().all(|e| matches!(e, PickedUp(_))));

        assert!(g.place(MachineKind::Feeder, FEEDER));
        assert!(g.place(MachineKind::Mill, MACHINE));
        assert!(!g.place(MachineKind::Mill, FEEDER));
        assert_eq!(happened(&mut g), [Placed(FEEDER), Placed(MACHINE)]);
        assert!(g.connect(test_route()));
        assert!(g.connect(test_route()));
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
        g.hold(Item::Wood);
        g.interact();
        assert!(
            !g.hotbar
                .slots
                .iter()
                .flatten()
                .any(|s| s.item == Item::Wood)
        );
        assert_eq!(g.stored(), 3);
    }

    // A stove next to the player, nothing else around and some hunger.
    fn kitchen() -> Game {
        let mut g = Game {
            hunger: 60.,
            ..Game::default()
        };
        assert!(g.set_up(MachineKind::Stove, Point(1., 0.)));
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
    fn a_mushroom_is_harvested_by_hand_under_the_cursor_and_comes_back() {
        let spec = SourceKind::Mushroom.spec();
        let at = Point(1., 0.);
        let mut g = beside(SourceKind::Mushroom, Item::Axe);
        // Walking over it and a swing both leave it.
        g.player = at;
        rest(&mut g, 1.);
        g.player = Point::default();
        assert_eq!(g.target_at(at), None);
        chop(&mut g, at);
        assert!(g.sources[0].stands() && g.drops.is_empty());
        // The cursor beside it, and the player too far from it.
        assert!(!g.harvest(Point(2., 0.)));
        g.player = Point(1., -2.);
        assert!(!g.harvest(at));
        // Whatever is in the hand.
        g.player = Point(1., -REACH);
        g.events.clear();
        assert!(g.harvest(at));
        assert_eq!(
            g.events,
            [
                Event::Struck(SourceKind::Mushroom, at),
                Event::Broke(SourceKind::Mushroom, at)
            ]
        );
        assert!(!g.harvest(at));
        // The loot follows a player who walks on at once.
        g.player = Point(-6., 0.);
        rest(&mut g, 2.);
        assert_eq!(g.hotbar.count(Item::Mushroom), 1);
        // It comes back under the player's feet too.
        g.player = at;
        g.update(spec.regrow, Point::default());
        assert!(g.sources[0].stands());
        assert_eq!(g.hotbar.count(Item::Mushroom), 1);
    }

    #[test]
    fn a_mushroom_beside_a_machine_comes_first_only_under_the_cursor() {
        let mut g = test_game();
        g.player = Point(MACHINE.0, MACHINE.1 - 1.);
        let at = Point(MACHINE.0 - 1., MACHINE.1);
        g.put(SourceKind::Mushroom, at.0 as i32, at.1 as i32);
        let find = g.sources.len() - 1;
        assert_eq!(g.find_at(at), Some(find));
        assert_eq!(g.find_at(MACHINE), None);
        // The pickaxe does not see the machine through it.
        g.hotbar.add(Item::Pickaxe, 1);
        g.hold(Item::Pickaxe);
        assert_eq!(g.find_at(at), Some(find));
        assert_eq!(g.target_at(at), None);
    }

    #[test]
    fn a_full_bar_leaves_the_harvest_on_the_ground() {
        let mut g = beside(SourceKind::Mushroom, Item::Axe);
        g.hotbar.slots.fill(Some(Stack {
            item: Item::Axe,
            count: 1,
        }));
        assert!(g.harvest(Point(1., 0.)));
        rest(&mut g, 2.);
        assert_eq!(lying(&g), [(Item::Mushroom, 1)]);
        assert!(g.drops[0].at.distance(g.player) <= PULL);
        g.hotbar.slots[17] = None;
        rest(&mut g, 2.);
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
        // Raw meat is worse than a mushroom and a roast better than a stew.
        for (food, left) in [(Item::RawMeat, 64.), (Item::Roast, 10.)] {
            g.hunger = 70.;
            g.hotbar.add(food, 1);
            g.hold(food);
            g.eat();
            assert_eq!((g.hunger, g.hotbar.held()), (left, None), "{food:?}");
        }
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
        let inside = |g: &Game| {
            let stove = g.machine(MachineKind::Stove);
            let count = |item| stove.stock.count(item);
            (
                count(Item::Wood),
                count(Item::Mushroom),
                stove.ready.count(Item::Stew),
            )
        };
        // Mushrooms wait for wood.
        g.hotbar.add(Item::Mushroom, 2);
        g.hold(Item::Mushroom);
        g.interact();
        g.update(COOK * 2., Point::default());
        assert_eq!(
            (inside(&g), g.machine(MachineKind::Stove).working),
            ((0, 2, 0), None)
        );
        g.hotbar.add(Item::Wood, 5);
        g.interact();
        g.interact();
        assert_eq!(g.events, [Event::Loaded(at), Event::Loaded(at)]);
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        g.update(0., Point::default());
        assert_eq!(
            (inside(&g), g.machine(MachineKind::Stove).working),
            ((4, 1, 0), Some(Item::Stew))
        );
        g.update(COOK * 0.9, Point::default());
        assert_eq!(inside(&g), (4, 1, 0));
        g.update(COOK * 0.2, Point::default());
        assert_eq!(inside(&g), (3, 0, 1));
        // Then wood waits for mushrooms.
        g.update(COOK, Point::default());
        assert_eq!(
            (inside(&g), g.machine(MachineKind::Stove).working),
            ((3, 0, 2), None)
        );
        assert_eq!(g.machine(MachineKind::Stove).elapsed, 0.);
        g.events.clear();
        g.interact();
        g.interact();
        assert_eq!(g.hotbar.count(Item::Stew), 2);
        assert_eq!(g.events, [Event::Collected(at)]);
    }

    #[test]
    fn the_stove_makes_stew_before_it_roasts_meat() {
        let mut g = kitchen();
        g.hotbar.add(Item::RawMeat, 1);
        g.hotbar.add(Item::Mushroom, 1);
        g.hotbar.add(Item::Wood, 3);
        g.interact();
        // One wood for each of them, and one is left over.
        assert_eq!(g.hotbar.count(Item::Wood), 1);
        for food in [Item::Stew, Item::Roast] {
            assert_eq!(g.machine(MachineKind::Stove).working, Some(food));
            g.update(COOK + 0.1, Point::default());
            assert_eq!(g.machine(MachineKind::Stove).ready.count(food), 1);
        }
        g.interact();
        assert_eq!(g.hotbar.count(Item::Roast), 1);
    }

    #[test]
    fn a_held_ingredient_goes_into_the_stove_alone() {
        let mut g = kitchen();
        g.hotbar.add(Item::Wood, 3);
        g.hotbar.add(Item::Mushroom, 2);
        g.hotbar.add(Item::Axe, 1);
        let inside = |g: &Game| {
            let stock = &g.machine(MachineKind::Stove).stock;
            (stock.count(Item::Wood), stock.count(Item::Mushroom))
        };
        g.equip(1);
        g.interact();
        assert_eq!(inside(&g), (0, 2));
        assert_eq!(g.hotbar.count(Item::Wood), 3);
        // The axe does not fit, so it changes nothing.
        g.hotbar.add(Item::Mushroom, 1);
        g.equip(2);
        g.interact();
        // One of each is on the fire.
        assert_eq!(inside(&g), (2, 2));
        assert!(g.machine(MachineKind::Stove).working.is_some());
    }

    #[test]
    fn e_fills_a_furnace_whether_or_not_a_belt_reaches_it() {
        for belted in [false, true] {
            let mut g = two_belts();
            if !belted {
                g.factory.belts.retain(|b| b.to != 3);
            }
            assert_eq!(g.factory.belt_at(3).is_some(), belted);
            g.player = Point(g.factory.machines[3].at.0, g.factory.machines[3].at.1 + 1.);
            g.hotbar.add(Item::BronzeOre, 3);
            g.interact();
            assert_eq!(g.hotbar.count(Item::BronzeOre), 0, "{belted}");
            run(&mut g, 10);
            g.interact();
            assert_eq!(g.hotbar.count(Item::BronzeBar), 3, "{belted}");
        }
    }

    #[test]
    fn e_loads_the_stove_with_complete_rounds_only() {
        let mut g = kitchen();
        let inside = |g: &Game| {
            let stock = &g.machine(MachineKind::Stove).stock;
            [Item::Wood, Item::Mushroom].map(|item| stock.count(item))
        };
        let carried = |g: &Game| [Item::Wood, Item::Mushroom].map(|item| g.hotbar.count(item));
        // Wood alone stays in the bar.
        g.hotbar.add(Item::Wood, 8);
        g.interact();
        assert_eq!((carried(&g), g.events.len()), ([8, 0], 0));
        g.hotbar.add(Item::Mushroom, 3);
        g.interact();
        assert_eq!(carried(&g), [5, 0]);
        // One round is on the fire.
        assert_eq!(inside(&g), [2, 2]);
    }

    #[test]
    fn a_held_stack_goes_in_whole() {
        let mut g = kitchen();
        g.hotbar.add(Item::Wood, 8);
        g.equip(0);
        g.interact();
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        assert_eq!(g.machine(MachineKind::Stove).stock.count(Item::Wood), 8);
    }

    #[test]
    fn the_stove_is_solid_keeps_its_distance_and_blocks_belts() {
        let mut g = kitchen();
        g.hotbar.add(Item::Wood, 1);
        g.hotbar.add(Item::Mushroom, 1);
        g.interact();
        g.update(1., Point(1., 0.));
        assert!(g.player.0 <= 1. - SOLID_GAP);
        assert!(!g.allows_belt(Point(1., 0.), [Point(5., 0.); 2]));
        assert!(!g.can_place(Point(2., 0.)));
        assert!(g.set_up(MachineKind::Mill, Point(3., 0.)));
        assert!(!g.can_place(Point(2., 0.)));
        assert!(g.is_sound());
    }

    #[test]
    fn a_new_game_has_all_that_hands_can_gather_in_sight_of_the_clearing() {
        let g = Game::new();
        for kind in [SourceKind::Mushroom, SourceKind::Branch, SourceKind::Pebble] {
            let all = g.sources.iter().filter(|s| s.kind == kind);
            let near = |s: &&Source| s.at.0.abs() <= 12. && s.at.1.abs() <= 8.;
            let near = all.clone().filter(near).count();
            assert!(near >= 4, "{kind:?}: {near} of {}", all.clone().count());
            for find in all {
                let behind = Point(find.at.0, find.at.1 - 1.);
                let hides = |s: &Source| s.kind == SourceKind::Tree && s.at == behind;
                assert!(!g.sources.iter().any(hides), "{kind:?}");
            }
        }
    }

    #[test]
    fn a_new_game_starts_empty_handed_with_the_first_tools_close_by() {
        let g = Game::new();
        assert!(g.drops.is_empty() && g.hotbar.slots.iter().all(Option::is_none));
        // Enough lies around for the axe and the pickaxe.
        for (item, needed) in [(Item::Wood, 4), (Item::Stone, 5)] {
            let near = g.sources.iter().filter(|s| {
                let spec = s.kind.spec();
                spec.tool.is_none() && s.at.distance(g.player) <= 8.
            });
            let drops = near.flat_map(|s| s.kind.spec().drops);
            let found: u32 = drops.filter(|d| d.0 == item).map(|d| d.1).sum();
            assert!(found >= needed, "{item:?}: {found}");
        }
        // And the first of each is a few steps away.
        for kind in [SourceKind::Branch, SourceKind::Pebble] {
            let close = |s: &&Source| s.kind == kind && s.at.distance(g.player) <= 4.5;
            assert!(g.sources.iter().filter(close).count() >= 3, "{kind:?}");
        }
    }

    #[test]
    fn processing_starts_only_after_delivery() {
        let mut g = test_line();
        g.hotbar.add(Item::Wood, 1);
        g.interact();
        g.update(1.25, Point::default());
        assert_eq!(g.belt().cargo_pose(0), Some((Point(-0.5, 0.), 0.)));
        assert!(g.mill().working.is_none());
        g.update(3.125, Point::default());
        assert!(g.mill().working.is_some());
        assert!(g.belt().cargo.is_empty());
        g.update(CYCLE - STEP, Point::default());
        assert_eq!(g.mill().ready.count(Item::Planks), 0);
        g.update(STEP, Point::default());
        assert_eq!(g.mill().ready.count(Item::Planks), 2);
    }

    #[test]
    fn backed_up_belt_drains_without_loss_or_overlap() {
        let mut g = test_line();
        g.hotbar.add(Item::Wood, 20);
        g.interact();
        for tick in 0..(47 * 64) {
            if tick == 640 {
                assert!(g.stored() > 0);
                assert_eq!(g.belt().cargo.len(), BELT_LEN);
                for (i, cargo) in g.belt().cargo.iter().enumerate() {
                    assert_eq!(cargo.ticks, LAST_CENTER - i * TICKS_PER_TILE);
                }
                g.hotbar.add(Item::Wood, 1);
                g.interact();
            }
            let previous = g.belt().cargo.clone();
            g.update(STEP, Point::default());
            let (cargo, mill) = (&g.belt().cargo, g.mill());
            assert!(cargo.len() <= BELT_LEN);
            for (before, after) in previous.iter().zip(cargo) {
                if before == after {
                    assert_eq!(after.ticks % TICKS_PER_TILE, TICKS_PER_TILE / 2);
                }
            }
            // Once saturated the mill still completes one log per cycle.
            let cycles = ((tick + 1_usize).saturating_sub(END)) / (CYCLE / STEP) as usize;
            assert_eq!(
                mill.ready.count(Item::Planks),
                cycles.min(21) as u32 * PLANKS_PER_LOG
            );
            assert_eq!(
                g.stored()
                    + cargo.len() as u32
                    + mill.working.is_some() as u32
                    + mill.ready.count(Item::Planks) / PLANKS_PER_LOG,
                if tick < 640 { 20 } else { 21 }
            );
            for (index, piece) in cargo.iter().enumerate() {
                assert_eq!(
                    g.belt().visible_cargo_pose(index).is_none(),
                    matches!(piece.ticks / TICKS_PER_TILE, 2 | 4)
                );
            }
            for (a, b) in cargo.iter().zip(cargo.iter().skip(1)) {
                assert!(a.ticks >= b.ticks + TICKS_PER_TILE);
            }
        }
        assert_eq!(g.mill().ready.count(Item::Planks), 42);
    }

    #[test]
    fn rerouting_requeues_cargo_and_preserves_mill_progress() {
        let mut game = Game {
            player: Point(-3., -1.),
            ..test_game()
        };
        game.hotbar.add(Item::Wood, 12);
        game.hold(Item::Wood);
        game.interact();
        game.update(10., Point::default());
        assert_eq!(game.stored(), 12);
        assert!(game.connect(test_route()));
        game.update(7., Point::default());
        assert!(game.mill().working.is_some());
        let elapsed = game.mill().elapsed;
        let old = game.belt().cargo.clone();
        assert!(game.connect(test_route()));
        assert_eq!(game.belt().cargo, old);
        assert!(!game.connect(Route(vec![FEEDER, MACHINE])));
        assert_eq!(game.belt().cargo, old);
        game.player = Point(-4., 0.);
        let mut reroute = ROUTE.to_vec();
        reroute.splice(1..2, [Point(-3., -1.), Point(-2., -1.), Point(-2., 0.)]);
        assert!(game.connect(Route(reroute)));
        assert_eq!(game.mill().elapsed, elapsed);
        assert_eq!(game.mill().ready.count(Item::Planks), 2);
        assert_eq!(game.belt().cargo.len(), 1);
        assert_eq!(game.stored(), 9);
        game.update(40., Point::default());
        assert_eq!(game.mill().ready.count(Item::Planks), 24);
    }

    #[test]
    fn walking_over_the_axe_picks_it_up_once() {
        let mut g = kitted_game();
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
        let mut g = kitted_game();
        g.player = g.drops[0].at;
        g.update(0., Point::default());
        assert_eq!(g.hotbar.count(Item::Axe), 1);
    }

    #[test]
    fn machines_and_belts_cannot_cover_the_axe() {
        let mut g = kitted_game();
        let axe = g.drops[0].at;
        assert!(!g.place(MachineKind::Feeder, axe));
        assert!(!g.allows_belt(axe, [FEEDER, MACHINE]));
        g.drops.clear();
        assert!(g.place(MachineKind::Feeder, axe));
    }

    // A player at the origin holding the axe, among the given trees.
    fn lumberjack(trees: &[(i32, i32)]) -> Game {
        let mut g = Game::default();
        for &(x, y) in trees {
            g.put(SourceKind::Tree, x, y);
        }
        g.hotbar.add(Item::Axe, 1);
        g.hotbar.equip(0);
        g
    }

    // Swing at a point and run the swing out, returning the trees hit so far.
    fn chop(g: &mut Game, aim: Point) -> Vec<usize> {
        g.swing_at(aim);
        g.update(SWING, Point::default());
        (0..g.sources.len())
            .filter(|&i| g.sources[i].hits > 0 || g.sources[i].cooldown > 0.)
            .collect()
    }

    // Swing as often as a tree takes, returning the trees down afterwards.
    fn fell(g: &mut Game, aim: Point) -> Vec<usize> {
        for _ in 0..TREE.hits {
            chop(g, aim);
        }
        (0..g.sources.len())
            .filter(|&i| g.sources[i].cooldown > 0.)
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
        assert_eq!(g.sources[0].hits, 0);
        g.update(IMPACT * 0.2, Point::default());
        assert_eq!(g.sources[0].hits, 1);
        assert!(g.swing.is_some());
        g.update(SWING, Point::default());
        assert_eq!(g.sources[0].hits, 1);
        assert!(g.swing.is_none());
    }

    #[test]
    fn wood_drops_only_on_the_last_hit_and_lands_behind_the_tree() {
        let mut g = lumberjack(&[(1, 0)]);
        for hits in 1..TREE.hits {
            chop(&mut g, Point(1., 0.));
            assert_eq!((g.sources[0].hits, g.sources[0].cooldown), (hits, 0.));
            assert!(g.drops.is_empty());
        }
        g.swing_at(Point(1., 0.));
        g.update(IMPACT, Point::default());
        assert_eq!((g.sources[0].hits, g.sources[0].cooldown), (0, TREE.regrow));
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        assert_eq!(g.drops.len(), LOGS as usize);
        for (i, log) in g.drops.iter().enumerate() {
            assert_eq!((log.item, log.from), (Item::Wood, Point(1., 0.)));
            assert!(log.at.0 > 1. && log.at.tile() == Point(1., 0.), "{log:?}");
            assert_eq!(log.wait, TREE.breaks + TOSS + i as f32 * 0.06);
            assert!(g.drops[..i].iter().all(|other| other.id != log.id));
        }
        assert!(g.is_sound());
        // The rest of the swing throws nothing more, even at a tree that stands again.
        g.sources[0].cooldown = 0.;
        g.update(SWING, Point::default());
        assert_eq!(g.drops.len(), LOGS as usize);
        assert_eq!(g.sources[0].hits, 0);
    }

    #[test]
    fn one_slow_frame_covers_the_whole_swing() {
        let mut g = lumberjack(&[(1, 0)]);
        g.swing_at(Point(1., 0.));
        g.update(5., Point::default());
        assert_eq!(g.sources[0].hits, 1);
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
        assert_eq!((g.sources[0].hits, g.sources[1].hits), (1, 0));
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
        assert_eq!(g.sources[0].hits, 0);
    }

    #[test]
    fn reach_is_decided_at_the_click() {
        let mut g = lumberjack(&[(2, 0)]);
        assert!(chop(&mut g, Point(2., 0.)).is_empty());
        g.player = Point(0.5, 0.);
        g.swing_at(Point(2., 0.));
        assert!(g.swing.as_ref().unwrap().hits());
        g.update(IMPACT, Point(-1., 0.));
        assert_eq!(g.target_at(Point(2., 0.)), None);
        assert_eq!(g.sources[0].hits, 1);
        // Walking into reach does not rescue a miss.
        let mut g = lumberjack(&[(2, 0)]);
        g.swing_at(Point(2., 0.));
        assert!(!g.swing.as_ref().unwrap().hits());
        g.update(IMPACT, Point(1., 0.));
        assert_eq!(g.target_at(Point(2., 0.)), Some(Target::Source(0)));
        assert_eq!(g.sources[0].hits, 0);
    }

    #[test]
    fn only_the_aimed_tree_is_felled() {
        let mut g = lumberjack(&[(-1, 1), (0, 1)]);
        assert_eq!(fell(&mut g, Point(-1., 1.)), [0]);
        assert_eq!(g.sources[1].hits, 0);
    }

    #[test]
    fn missing_swings_give_nothing() {
        let mut g = lumberjack(&[(1, 0), (4, 0)]);
        assert!(chop(&mut g, Point(-1., 0.)).is_empty());
        assert!(chop(&mut g, Point(4., 0.)).is_empty());
        g.sources[0].cooldown = 1.;
        assert_eq!(g.target_at(Point(1., 0.)), None);
        chop(&mut g, Point(1., 0.));
        assert_eq!(g.sources[0].hits, 0);
        // A tree that goes down before the axe arrives is not hit.
        g.sources[0].cooldown = 0.;
        g.swing_at(Point(1., 0.));
        g.events.clear();
        g.sources[0].cooldown = 1.;
        g.update(SWING, Point::default());
        assert_eq!((g.sources[0].hits, g.events.len()), (0, 0));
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
        rest(&mut g, TREE.breaks + TOSS - SWING);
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
        g.update(TREE.regrow, Point::default());
        assert_eq!(g.drops.len(), LOGS as usize);
        assert!(g.sources[0].cooldown > 0.);
        g.drops.clear();
        g.update(TREE.regrow, Point::default());
        assert_eq!(g.sources[0].cooldown, 0.);
    }

    #[test]
    fn felling_at_the_edge_of_the_map_leaves_a_sound_game() {
        let mut g = lumberjack(&[(EDGE, EDGE)]);
        let tree = g.sources[0].at;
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
        assert!(!g.can_place(Point(2., 0.)));
        assert!(!g.allows_belt(Point(2., 0.), [FEEDER, MACHINE]));
        assert!(g.allows_belt(Point(3., 0.), [FEEDER, MACHINE]));
    }

    #[test]
    fn the_whole_sprite_is_clickable() {
        let g = lumberjack(&[(0, 1)]);
        for aim in [Point(0., 2.45), Point(0.45, 0.5), Point(-0.45, 1.)] {
            assert_eq!(g.target_at(aim), Some(Target::Source(0)), "{aim:?}");
        }
        for aim in [Point(0., 2.5), Point(0., 0.45), Point(0.55, 1.)] {
            assert_eq!(g.target_at(aim), None, "{aim:?}");
        }
    }

    #[test]
    fn the_front_tree_wins_where_sprites_overlap() {
        let mut g = lumberjack(&[(0, 2), (0, 1)]);
        assert_eq!(fell(&mut g, Point(0., 2.)), [1]);
        // With the front tree gone, the one behind is exposed, but it is too far.
        assert_eq!(g.target_at(Point(0., 2.)), None);
        g.player = Point(0., 1.);
        assert_eq!(g.target_at(Point(0., 2.)), Some(Target::Source(0)));
        // A front tree out of reach still hides the reachable one behind it.
        let g = lumberjack(&[(0, -1), (0, -2)]);
        assert_eq!(g.target_at(Point(0., -0.8)), None);
        assert_eq!(g.target_at(Point(0., 0.)), Some(Target::Source(0)));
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
        g.player = g.sources[0].at;
        g.update(TREE.regrow, Point::default());
        assert!(g.sources[0].cooldown > 0.);
        g.player = Point::default();
        g.update(TREE.regrow, Point::default());
        assert_eq!(g.sources[0].cooldown, 0.);
    }

    #[test]
    fn a_sword_swings_but_leaves_a_tree_alone() {
        let mut g = lumberjack(&[(1, 0)]);
        g.hotbar.add(Item::BronzeSword, 1);
        g.hotbar.equip(1);
        assert_eq!(g.target_at(Point(1., 0.)), None);
        assert!(chop(&mut g, Point(1., 0.)).is_empty());
        assert_eq!(g.events, [Event::Swung(Point(1., 0.))]);
        assert_eq!((g.sources[0].cooldown, g.sources[0].hits), (0., 0));
    }

    // A player out in the open with this in hand and these enemies around.
    fn fighter(held: Option<Item>, enemies: &[(EnemyKind, f32, f32)]) -> Game {
        let mut g = Game {
            player: Point(22., 0.),
            ..Game::default()
        };
        if let Some(item) = held {
            g.hotbar.add(item, 1);
            g.hotbar.equip(0);
        }
        for &(kind, x, y) in enemies {
            g.enemies.add(kind, Point(22. + x, y));
        }
        g
    }

    const EAST: Point = Point(23., 0.);

    // Swings once and returns what was hit.
    fn fight(g: &mut Game, aim: Point) -> Vec<Event> {
        g.events.clear();
        g.swing_at(aim);
        g.update(IMPACT, Point::default());
        let fought = |e: &Event| matches!(e, Event::Hurt(..) | Event::Slain(..));
        let mut events = std::mem::take(&mut g.events);
        g.update(SWING, Point::default());
        events.append(&mut g.events);
        events.retain(fought);
        events
    }

    #[test]
    fn each_weapon_slays_each_kind_in_its_own_number_of_swings() {
        for (held, damage) in [
            (None, 1.),
            (Some(Item::Axe), 1.),
            (Some(Item::Pickaxe), 1.),
            (Some(Item::BoneClub), 2.),
            (Some(Item::RustySword), 3.),
            (Some(Item::BronzeSword), 4.),
        ] {
            for kind in EnemyKind::ALL {
                let mut g = fighter(held, &[(kind, 1., 0.)]);
                let swings = (kind.spec().health / damage).ceil() as usize;
                for swing in 1..=swings {
                    // One of the two was pushed away.
                    g.player = Point(22., 0.);
                    g.enemies.list[0].at = EAST;
                    let events = fight(&mut g, EAST);
                    let mut expected = vec![Event::Hurt(kind, EAST)];
                    if swing == swings {
                        expected.push(Event::Slain(kind, EAST));
                    }
                    assert_eq!(events, expected, "{held:?} {kind:?} {swing}");
                }
                assert!(g.enemies.list.is_empty(), "{held:?} {kind:?}");
            }
        }
    }

    #[test]
    fn a_slain_enemy_throws_its_loot_onto_its_own_tile() {
        // Near a tile's corner, and in the corner of the map.
        for (player, at) in [
            (Point(22., 0.), Point(23.4, 0.45)),
            (Point(24.6, 26.), Point(26., 26.)),
        ] {
            let mut g = fighter(Some(Item::BronzeSword), &[]);
            g.player = player;
            g.enemies.add(EnemyKind::Slime, at);
            fight(&mut g, at);
            assert_eq!(lying(&g), [(Item::Gel, 1)]);
            assert_eq!(g.drops[0].from, at);
            // The way a log does: not through the air into the bar, but for the player to get.
            rest(&mut g, 2.);
            let lies = g.drops[0].at;
            assert!(lies.on_map() && lies.tile() == at.tile(), "{lies:?}");
            assert!(!g.can_place(at.tile()) && g.is_sound());
            g.player = lies;
            rest(&mut g, 0.1);
            assert_eq!(g.hotbar.count(Item::Gel), 1);
        }
    }

    #[test]
    fn the_loot_of_an_enemy_lies_apart_on_one_tile() {
        let at = Point(23.3, 0.4);
        for player in [(22., 0.), (24., 1.), (23.3, 1.5), (23.2, -1.), (23.3, 0.4)] {
            for count in 1..=6 {
                let mut g = fighter(None, &[]);
                g.player = Point(player.0, player.1);
                g.leave(&vec![Item::Bone; count], at);
                assert_eq!(g.drops.len(), count);
                for (i, loot) in g.drops.iter().enumerate() {
                    assert_eq!(loot.at.tile(), at.tile(), "{player:?} {count}");
                    let apart = if count <= 4 { 0.8 } else { 0.4 };
                    let mut before = g.drops[..i].iter();
                    assert!(before.all(|o| o.at.distance(loot.at) > apart), "{count}");
                }
            }
        }
    }

    #[test]
    fn a_full_bar_leaves_the_loot_of_an_enemy_on_the_ground() {
        let mut g = fighter(Some(Item::BronzeSword), &[(EnemyKind::Slime, 1., 0.)]);
        // All different, as in play.
        let others = Item::ALL.into_iter().filter(|i| *i != Item::Gel);
        for item in others {
            g.hotbar.add(item, 1);
        }
        assert!(!g.hotbar.has_room(Item::Gel));
        let bar = g.hotbar.clone();
        fight(&mut g, EAST);
        g.player = EAST;
        rest(&mut g, 2.);
        assert_eq!((lying(&g), &g.hotbar), (vec![(Item::Gel, 1)], &bar));
        assert!(g.is_sound());
        g.hotbar.slots[17] = None;
        rest(&mut g, 2.);
        assert_eq!((lying(&g), g.hotbar.count(Item::Gel)), (vec![], 1));
    }

    #[test]
    fn a_swing_hits_all_that_is_in_front_and_in_reach() {
        use EnemyKind::*;
        let sword = Some(Item::BronzeSword);
        let all = [
            (Boar, 1.2, 0.3),
            (Goblin, 0.6, -0.8),
            (Wolf, -1., 0.),
            (Skeleton, 0.2, 1.3),
            (Slime, REACH + 0.1, 0.),
        ];
        let mut g = fighter(sword, &all);
        let hit = fight(&mut g, EAST);
        let hit: Vec<_> = hit
            .iter()
            .map(|e| match e {
                Event::Hurt(kind, _) => *kind,
                _ => panic!("{e:?}"),
            })
            .collect();
        assert_eq!(hit, [Boar, Goblin]);
        // The aim only gives the direction.
        let mut g = fighter(sword, &[(Boar, 1., 0.)]);
        assert_eq!(fight(&mut g, Point(26., 0.)).len(), 1);
        // One that stands on the player is hit whatever the aim.
        let mut g = fighter(sword, &[(Boar, 0., 0.)]);
        assert_eq!(fight(&mut g, EAST).len(), 1);
        assert!(g.is_sound());
    }

    #[test]
    fn an_enemy_is_hit_where_it_is_at_the_impact() {
        let sword = Some(Item::BronzeSword);
        for (before, after, hits) in [(1.5, 1.8, false), (1.8, 1.5, true)] {
            let mut g = fighter(sword, &[(EnemyKind::Boar, before, 0.)]);
            g.swing_at(EAST);
            g.update(IMPACT * 0.9, Point::default());
            assert!(!g.swing.as_ref().unwrap().hits());
            g.enemies.list[0].at.0 = 22. + after;
            g.update(IMPACT * 0.2, Point::default());
            assert_eq!(g.enemies.list[0].hurt > 0., hits);
            assert_eq!(g.swing.as_ref().unwrap().hits(), hits);
        }
    }

    #[test]
    fn a_hit_enemy_is_pushed_back_but_not_into_what_is_solid() {
        let club = Some(Item::BoneClub);
        let mut g = fighter(club, &[(EnemyKind::Boar, 1., 0.)]);
        g.swing_at(EAST);
        g.update(IMPACT, Point::default());
        rest(&mut g, STUN - 0.05);
        let Point(x, y) = g.enemies.list[0].at;
        assert!((23.6..24.).contains(&x) && y == 0., "{x},{y}");
        let mut g = fighter(club, &[(EnemyKind::Boar, 1., 0.)]);
        g.put(SourceKind::Rock, 24, 0);
        fight(&mut g, EAST);
        assert!(g.clear(g.enemies.list[0].at));
    }

    #[test]
    fn bare_hands_swing_at_an_enemy_and_food_never_does() {
        let boar = [(EnemyKind::Boar, 1., 0.)];
        let mut g = fighter(None, &boar);
        assert!(g.threatens(EAST) && !g.threatens(Point(21., 0.)));
        g.swing_at(Point(21., 0.));
        assert!(g.swing.is_none());
        g.swing_at(EAST);
        assert!(g.swing.is_some());
        let mut g = fighter(Some(Item::Mushroom), &boar);
        assert!(!g.threatens(EAST));
        g.swing_at(EAST);
        assert!(g.swing.is_none());
    }

    // Lets the player stand or walk until the end of an attack, and says whether it hurt.
    fn face_attack(g: &mut Game, walk: Point) -> bool {
        let ready = |g: &Game| matches!(g.enemies.list[0].mind, Mind::WindUp { .. });
        let mut frames = 0;
        while !ready(g) {
            rest(g, 1. / 60.);
            frames += 1;
            assert!(frames < 600, "{:?}", g.enemies.list[0]);
        }
        g.events.clear();
        while ready(g) {
            g.update(1. / 60., walk);
        }
        g.events.iter().any(|e| matches!(e, Event::Wounded(_)))
    }

    #[test]
    fn a_player_who_stands_still_is_hit_at_the_pace_of_the_kind() {
        for kind in EnemyKind::ALL {
            let spec = kind.spec();
            let mut g = fighter(None, &[(kind, 2., 0.)]);
            g.enemies.hit(Point(23., 0.), Point(1., 0.), 0.);
            let mut hits = vec![];
            for frame in 0..1200 {
                g.events.clear();
                let before = g.hurt;
                g.update(1. / 60., Point::default());
                g.hunger = STARVING / 2.;
                if g.events.iter().any(|e| matches!(e, Event::Fell(_))) {
                    break;
                }
                if g.events.iter().any(|e| matches!(e, Event::Wounded(_))) {
                    assert_eq!(g.hurt, before + spec.damage);
                    hits.push(frame as f32 / 60.);
                }
            }
            assert!(hits.len() > 2, "{kind:?}: {hits:?}");
            let pace = spec.wind_up + STRIKE + spec.rest;
            for pair in hits.windows(2) {
                let gap = pair[1] - pair[0];
                // It has to come after the player, who was pushed away.
                assert!((pace - 0.05..pace + 1.5).contains(&gap), "{kind:?}: {gap}");
            }
        }
    }

    #[test]
    fn who_steps_back_while_an_enemy_winds_up_is_missed() {
        for kind in EnemyKind::ALL {
            for (walk, hit) in [(Point(-1., 0.), false), (Point::default(), true)] {
                let mut g = fighter(None, &[(kind, 2., 0.)]);
                g.enemies.hit(Point(23., 0.), Point(1., 0.), 0.);
                assert_eq!(face_attack(&mut g, walk), hit, "{kind:?}");
                assert_eq!(g.hurt > 0., hit);
            }
        }
    }

    #[test]
    fn a_spear_reaches_farther_than_a_slime() {
        for (kind, hit) in [(EnemyKind::Goblin, true), (EnemyKind::Slime, false)] {
            let mut g = fighter(None, &[(kind, 0.5, 0.)]);
            while !matches!(g.enemies.list[0].mind, Mind::WindUp { .. }) {
                g.update(1. / 60., Point::default());
            }
            g.player = Point(g.enemies.list[0].at.0 - 1.5, 0.);
            rest(&mut g, 0.7);
            assert_eq!(g.hurt > 0., hit, "{kind:?}");
        }
    }

    #[test]
    fn a_boar_leaves_the_player_alone_until_it_is_hit() {
        let mut g = fighter(None, &[(EnemyKind::Boar, 1., 0.)]);
        rest(&mut g, 20.);
        assert_eq!(g.hurt, 0.);
        g.player = Point(g.enemies.list[0].at.0 - 1., g.enemies.list[0].at.1);
        let at = g.enemies.list[0].at;
        assert_eq!(fight(&mut g, at).len(), 1);
        rest(&mut g, 3.);
        assert!(g.hurt > 0.);
    }

    #[test]
    fn an_enemy_gives_up_on_a_player_who_gets_away_and_walks_home() {
        let mut g = fighter(None, &[(EnemyKind::Wolf, -2., 0.)]);
        let home = g.enemies.list[0].home;
        let hunts = |g: &Game| matches!(g.enemies.list[0].mind, Mind::Hunt { .. });
        g.update(0.1, Point::default());
        assert!(hunts(&g));
        // Away from home but still in sight, at a distance that it cannot close.
        for _ in 0..600 {
            g.player = Point(20., g.enemies.list[0].at.1 + 3.);
            g.update(1. / 60., Point::default());
            if !hunts(&g) {
                break;
            }
        }
        let far = g.enemies.list[0].at.distance(home);
        assert!(!hunts(&g) && far > 5., "{far}");
        rest(&mut g, 10.);
        assert!(g.enemies.list[0].at.distance(home) < 5.);
        assert_eq!(g.hurt, 0.);
    }

    #[test]
    fn who_hits_an_enemy_from_just_inside_its_ring_is_hit_back() {
        for kind in EnemyKind::ALL {
            let ring = kind.spec().ring;
            let mut g = fighter(None, &[]);
            g.enemies.add(kind, Point(ring + 0.9, START.1));
            g.hunger = NOURISHED;
            let mut wounded = false;
            for _ in 0..20 * 60 {
                g.player = Point(ring - 0.1, START.1);
                let Some(enemy) = g.enemies.list.first() else {
                    break;
                };
                g.swing_at(enemy.at);
                g.update(1. / 60., Point::default());
                let mut all = g.enemies.list.iter();
                assert!(all.all(|e| e.at.distance(START) >= ring), "{kind:?}");
                wounded |= g.hurt > 0.;
            }
            // Bare hands hold off a slime anywhere.
            assert_eq!(wounded, kind != EnemyKind::Slime, "{kind:?}");
        }
    }

    #[test]
    fn an_enemy_in_front_takes_the_swing_from_a_machine_or_a_tree() {
        use EnemyKind::Boar;
        let at = Point(23.2, 0.);
        let between = Point(23.5, 0.1);
        for tool in [None, Some(Item::Pickaxe)] {
            let mut g = fighter(tool, &[(Boar, 1.2, 0.)]);
            g.factory.place(MachineKind::Bench, Point(24., 0.));
            g.player = Point(22.5, 0.);
            g.swing_at(between);
            assert_eq!(g.swing.as_ref().unwrap().target, None, "{tool:?}");
            g.update(IMPACT, Point::default());
            assert!(g.enemies.list[0].hurt > 0.);
            assert_eq!(g.factory.machines[0].hits, 0);
            // Not when it stands behind the bench, or out of reach, or beside the cursor.
            let bench = Some(Target::Machine(0));
            assert_eq!(g.target_at(Point(24.2, 0.1)), bench);
            g.enemies.list[0].at = Point(23.5, 0.55);
            assert_eq!(g.target_at(between), bench);
            g.player = Point(24., -1.5);
            g.enemies.list[0].at = Point(22.9, 0.3);
            assert!(g.player.distance(g.enemies.list[0].at) > REACH);
            assert_eq!(g.target_at(Point(23.4, 0.1)), bench);
        }
        let mut g = fighter(Some(Item::Axe), &[(Boar, 1.2, 0.)]);
        g.put(SourceKind::Tree, 23, 0);
        assert_eq!(g.target_at(at), None);
        // The crown above it is the tree's.
        assert_eq!(g.target_at(Point(23.2, 1.)), Some(Target::Source(0)));
    }

    #[test]
    fn what_is_picked_up_never_lands_in_a_hand_that_has_just_been_emptied() {
        // Only the one that fits what is held does something.
        let use_up = |g: &mut Game| {
            g.wear();
            g.eat();
        };
        for item in [Item::HideCap, Item::Mushroom] {
            let mut g = fighter(Some(item), &[(EnemyKind::Boar, 1., 0.)]);
            g.hunger = 50.;
            use_up(&mut g);
            g.drop(Item::Bone, g.player);
            g.update(0.1, Point::default());
            assert_eq!(g.hotbar.count(Item::Bone), 1);
            assert_eq!(g.hotbar.held(), None, "{item:?}");
            assert!(g.threatens(EAST));
            // More of it stays in the hand.
            let mut g = fighter(Some(item), &[]);
            g.hotbar.add(item, 1);
            g.hunger = 50.;
            use_up(&mut g);
            assert_eq!(g.hotbar.held(), Some(item));
            assert!(!g.events.contains(&Event::Equipped));
        }
    }

    #[test]
    fn no_enemy_follows_the_player_to_the_start() {
        for kind in EnemyKind::ALL {
            let ring = kind.spec().ring;
            let mut g = fighter(None, &[]);
            g.enemies.add(kind, Point(ring + 2., -2.));
            g.player = Point(ring + 1.5, -2.);
            g.enemies.hit(Point(ring + 1.5, -2.), Point(1., 0.), 0.);
            for frame in 0..1200 {
                // In and out of the ring, and up and down along it.
                let t = frame as f32 / 60.;
                g.player = Point(ring + 1.5 * (t * 0.9).sin(), -2. + 2. * (t * 0.5).sin());
                g.update(1. / 60., Point::default());
                let at = g.enemies.list[0].at;
                assert!(at.distance(START) >= ring, "{kind:?} {at:?}");
            }
            g.player = START;
            g.hurt = 0.;
            rest(&mut g, 20.);
            assert_eq!(g.hurt, 0.);
        }
    }

    #[test]
    fn one_hit_protects_from_the_next_for_a_moment_and_pushes_away() {
        let mut g = fighter(None, &[]);
        let from = Point(21., 0.);
        g.wound(2., from);
        g.wound(2., from);
        assert_eq!((g.hurt, g.safe), (2., SAFE));
        rest(&mut g, SAFE + 0.05);
        assert!((22.5..23.).contains(&g.player.0), "{:?}", g.player);
        g.wound(2., from);
        assert!((3.8..4.).contains(&g.hurt));
        // Not into a tree.
        g.put(SourceKind::Tree, 24, 0);
        rest(&mut g, SAFE);
        assert!(g.clear(g.player) && g.player.0 > 23.);
    }

    // A player with these in the bar, and the first of them in hand.
    fn dresser(items: &[(Item, u32)]) -> Game {
        let mut g = with(items);
        g.equip(0);
        g.events.clear();
        g
    }

    // A bar with these first and no room for anything else.
    fn full(items: &[(Item, u32)]) -> Game {
        let others = Item::ALL.into_iter().filter(|i| i.gear().is_none());
        let mut g = dresser(items);
        for item in others.take(SLOTS - items.len()) {
            g.hotbar.add(item, 1);
        }
        assert!(g.hotbar.slots.iter().all(Option::is_some) && g.is_sound());
        g
    }

    #[test]
    fn wearing_takes_one_held_piece_out_of_the_bar() {
        let mut g = dresser(&[(Item::HideCap, 2), (Item::HideVest, 1), (Item::Axe, 1)]);
        g.wear();
        assert_eq!(g.worn.head, Some(Item::HideCap));
        assert_eq!(g.hotbar.count(Item::HideCap), 1);
        // The same piece again changes nothing.
        g.wear();
        assert_eq!(g.hotbar.count(Item::HideCap), 1);
        assert_eq!(g.events, [Event::Wore(Item::HideCap)]);
        g.hold(Item::HideVest);
        g.wear();
        let both = Worn {
            head: Some(Item::HideCap),
            body: Some(Item::HideVest),
        };
        assert_eq!((g.worn, g.hotbar.count(Item::HideVest)), (both, 0));
        assert!(g.is_sound());
        // Neither an axe nor an empty hand is worn.
        g.events.clear();
        g.hold(Item::Axe);
        g.wear();
        g.hotbar.unequip();
        g.wear();
        assert_eq!((g.worn, g.hotbar.count(Item::Axe)), (both, 1));
        assert_eq!(g.events, []);
    }

    #[test]
    fn a_worn_piece_makes_way_for_another_and_returns_to_the_bar() {
        // The two change places, also in a full bar.
        for mut g in [
            dresser(&[(Item::BoneHelm, 1)]),
            full(&[(Item::BoneHelm, 1)]),
        ] {
            g.worn.head = Some(Item::HideCap);
            g.wear();
            assert_eq!(g.worn.head, Some(Item::BoneHelm));
            assert_eq!(g.hotbar.held(), Some(Item::HideCap));
            assert_eq!(g.hotbar.count(Item::HideCap), 1);
            assert_eq!(g.hotbar.count(Item::BoneHelm), 0);
            assert!(g.is_sound());
        }
        // Or it joins the others of its kind, also in a full bar.
        for helms in [1, 2] {
            let mut g = full(&[(Item::BoneHelm, helms), (Item::HideCap, 3)]);
            g.worn.head = Some(Item::HideCap);
            g.wear();
            assert_eq!(g.worn.head, Some(Item::BoneHelm));
            assert_eq!(g.hotbar.count(Item::HideCap), 4);
            assert_eq!(g.hotbar.count(Item::BoneHelm), helms - 1);
            assert!(g.is_sound());
        }
        // Without room for it nothing changes, and nothing is lost.
        let mut g = full(&[(Item::BoneHelm, 2)]);
        g.worn.head = Some(Item::HideCap);
        let before = g.hotbar.clone();
        g.wear();
        assert_eq!((g.worn.head, &g.hotbar), (Some(Item::HideCap), &before));
        assert_eq!(g.events, []);
        g.hotbar.slots[17] = None;
        g.wear();
        assert_eq!(g.worn.head, Some(Item::BoneHelm));
        assert_eq!(g.hotbar.slots[17].map(|s| s.item), Some(Item::HideCap));
        assert_eq!(g.hotbar.count(Item::BoneHelm), 1);
    }

    #[test]
    fn taking_off_needs_room_in_the_bar() {
        let mut g = full(&[(Item::HideCap, 1)]);
        g.worn.body = Some(Item::HideVest);
        let before = g.hotbar.clone();
        g.take_off(Place::Body);
        g.take_off(Place::Head);
        assert_eq!((g.worn.body, &g.hotbar), (Some(Item::HideVest), &before));
        assert_eq!(g.events, []);
        g.hotbar.slots[9] = None;
        g.take_off(Place::Body);
        assert_eq!(
            (g.worn, g.hotbar.count(Item::HideVest)),
            (Worn::default(), 1)
        );
        // On its own stack there is always room.
        g.worn.head = Some(Item::HideCap);
        g.take_off(Place::Head);
        assert_eq!(
            (g.worn, g.hotbar.count(Item::HideCap)),
            (Worn::default(), 2)
        );
        assert_eq!(
            g.events,
            [
                Event::TookOff(Item::HideVest),
                Event::TookOff(Item::HideCap)
            ]
        );
    }

    #[test]
    fn each_worn_piece_lowers_a_hit_that_always_hurts_a_little() {
        let hit = |head, body, damage| {
            let mut g = fighter(None, &[]);
            g.worn = Worn { head, body };
            g.wound(damage, EAST);
            g.hurt
        };
        let (cap, helm) = (Some(Item::HideCap), Some(Item::BoneHelm));
        let vest = Some(Item::HideVest);
        for (head, body, left) in [
            (None, None, 3.),
            (cap, None, 2.5),
            (helm, None, 2.),
            (None, vest, 2.),
            (cap, vest, 1.5),
            (helm, vest, 1.),
        ] {
            assert_eq!(hit(head, body, 3.), left, "{head:?} {body:?}");
        }
        assert_eq!(hit(helm, vest, 1.), LEAST_HURT);
    }

    #[test]
    fn health_comes_back_up_to_full_unless_the_player_is_hungry() {
        let mut g = fighter(None, &[]);
        g.hurt = 3.;
        rest(&mut g, 6.);
        assert!((g.hurt - 2.).abs() < 0.05, "{}", g.hurt);
        rest(&mut g, 30.);
        assert_eq!(g.hurt, 0.);
        (g.hurt, g.hunger) = (3., STARVING / 2.);
        rest(&mut g, 30.);
        assert_eq!(g.hurt, 3.);
    }

    #[test]
    fn a_player_who_falls_wakes_at_the_start_with_everything() {
        let mut g = fighter(Some(Item::BronzeSword), &[(EnemyKind::Goblin, 1., 0.)]);
        g.hotbar.add(Item::Wood, 7);
        g.worn.body = Some(Item::HideVest);
        g.hunger = 30.;
        g.hurt = MAX_HURT - 1.;
        g.swing_at(EAST);
        g.events.clear();
        g.wound(3., EAST);
        let at = Point(22., 0.);
        assert_eq!(g.events, [Event::Wounded(at), Event::Fell(at)]);
        assert_eq!((g.player, g.hurt, g.hunger), (START, 0., 30.));
        assert!(g.swing.is_none() && g.is_sound());
        assert_eq!(g.hotbar.held(), Some(Item::BronzeSword));
        assert_eq!(g.hotbar.count(Item::Wood), 7);
        assert_eq!(g.worn.body, Some(Item::HideVest));
        rest(&mut g, 5.);
        assert_eq!((g.player, g.hurt), (START, 0.));
        // Beside what was built there meanwhile.
        g.player = EAST;
        assert!(g.set_up(MachineKind::Mill, START));
        g.safe = 0.;
        g.wound(2. * MAX_HURT, at);
        assert!(g.clear(g.player) && g.player.distance(START) < 1.5);
    }

    #[test]
    fn a_fight_goes_the_same_in_long_frames_and_in_short_ones() {
        let fight = |frames: usize| {
            let mut g = fighter(
                None,
                &[(EnemyKind::Goblin, 2., 0.), (EnemyKind::Wolf, 3., 1.)],
            );
            g.hunger = 90.;
            for _ in 0..frames {
                g.update(4. / frames as f32, Point::default());
            }
            (g.hurt, g.player, g.enemies.list[0].at)
        };
        assert!(fight(1).0 > 2.);
        assert_eq!(fight(1), fight(256));
        assert_eq!(fight(1), fight(32));
    }

    #[test]
    fn nothing_solid_appears_on_an_enemy() {
        // In the middle of the tile, and on the tile beside it with a foot over the line.
        for at in [Point(24., 2.), Point(24.7, 2.7)] {
            let boar = [(EnemyKind::Boar, at.0 - 22., at.1)];
            let here = Point(24., 2.);
            let mut g = fighter(None, &boar);
            assert!(!g.set_up(MachineKind::Mill, here) && g.is_vacant(here));
            g.enemies.list.clear();
            assert!(g.set_up(MachineKind::Mill, here));

            let mut g = fighter(None, &boar);
            g.install(Point(21., 2.), Point(26., 2.));
            let belt = || Route((21..=26).map(|x| Point(x as f32, 2.)).collect());
            assert!(!g.connect(belt()) && g.factory.belts.is_empty());
            g.enemies.list.clear();
            assert!(g.connect(belt()));
        }
        for kind in SourceKind::ALL.into_iter().filter(|k| k.spec().gap > 0.) {
            let mut g = fighter(None, &[(EnemyKind::Boar, 2., 2.)]);
            g.put(kind, 24, 2);
            g.sources[0].cooldown = 0.5;
            let boar = g.enemies.list[0].clone();
            for _ in 0..100 {
                g.enemies.list[0] = boar.clone();
                g.update(0.1, Point::default());
            }
            assert!(!g.sources[0].stands(), "{kind:?}");
            for _ in 0..1200 {
                g.update(0.1, Point::default());
                assert!(g.clear(g.enemies.list[0].at), "{kind:?}");
            }
            assert!(g.sources[0].stands(), "{kind:?}");
        }
    }

    #[test]
    fn loot_under_an_enemy_can_be_picked_up() {
        let mut g = fighter(None, &[(EnemyKind::Boar, 1., 0.)]);
        g.drop(Item::Bone, EAST);
        g.player = EAST;
        g.update(0.1, Point::default());
        assert_eq!(g.hotbar.count(Item::Bone), 1);
        // Enemies are not solid, so a herd does not shut the player in.
        for (x, y) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
            g.enemies.add(EnemyKind::Boar, Point(23. + x, y));
        }
        g.update(0.5, Point(-1., 0.));
        assert!(g.player.0 < 21.);
    }

    // Stands still and swings at the one enemy as fast as it can. Returns the damage taken
    // until one of the two is beaten.
    fn only_click(held: Option<Item>, kind: EnemyKind) -> f32 {
        let mut g = fighter(held, &[(kind, 1.5, 0.)]);
        // Nothing heals.
        g.hunger = NOURISHED;
        let mut taken = 0.;
        for _ in 0..60 * 60 {
            let Some(enemy) = g.enemies.list.first() else {
                return taken;
            };
            g.swing_at(enemy.at);
            g.update(1. / 60., Point::default());
            if g.events.drain(..).any(|e| matches!(e, Event::Fell(_))) {
                return MAX_HURT;
            }
            taken = g.hurt;
        }
        panic!("{held:?} {kind:?} never ends");
    }

    #[test]
    fn only_a_weapon_that_is_heavy_enough_holds_an_enemy_off() {
        use EnemyKind::*;
        let (club, rusty, sword) = (Item::BoneClub, Item::RustySword, Item::BronzeSword);
        for kind in EnemyKind::ALL {
            assert_eq!(only_click(Some(sword), kind), 0., "{kind:?}");
            assert_eq!(only_click(Some(rusty), kind), 0., "{kind:?}");
            let by_club = only_click(Some(club), kind);
            assert_eq!(by_club > 0., kind == Skeleton, "{kind:?}");
            // The first enemy that a new player meets gives way to bare hands.
            let by_hand = only_click(None, kind);
            assert_eq!(by_hand > 0., kind != Slime, "{kind:?}");
        }
    }

    #[test]
    fn enemies_that_hunt_together_stand_apart() {
        // From the same spot, and in a herd.
        for count in [2, 5] {
            let all = vec![(EnemyKind::Wolf, 3., 0.); count];
            let mut g = fighter(None, &all);
            g.hunger = NOURISHED;
            g.put(SourceKind::Rock, 23, 1);
            let mut closest = f32::MAX;
            for frame in 0..8 * 60 {
                g.update(1. / 60., Point::default());
                (g.player, g.hurt) = (Point(22., 0.), 0.);
                let calm = |e: &&Enemy| matches!(e.mind, Mind::Idle { .. } | Mind::Roam { .. });
                let all = g.enemies.list.iter().filter(|e| !calm(e));
                let list: Vec<&Enemy> = all.collect();
                for (i, a) in list.iter().enumerate() {
                    assert!(g.clear(a.at), "{a:?}");
                    for b in list[..i].iter().filter(|_| frame > 120) {
                        closest = closest.min(a.at.distance(b.at));
                    }
                }
            }
            assert!((0.3..2.).contains(&closest), "{count}: {closest}");
        }
    }

    #[test]
    fn a_swing_at_a_tree_also_hits_the_enemy_beside_it() {
        let mut g = fighter(Some(Item::Axe), &[(EnemyKind::Boar, 1., -0.7)]);
        g.put(SourceKind::Tree, 23, 0);
        assert_eq!(fight(&mut g, EAST).len(), 1);
        assert_eq!(g.sources[0].hits, 1);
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
            assert_eq!((g.sources[0].cooldown, g.sources[0].hits), (0., 0));
        }
    }

    #[test]
    fn placed_machines_have_solid_footprints_and_reachable_interactions() {
        let mut game = kitted_game();
        assert!(game.factory.machines.is_empty());
        assert!(!game.place(MachineKind::Feeder, game.player));
        assert!(!game.place(MachineKind::Feeder, game.sources[0].at));
        assert!(!game.place(MachineKind::Feeder, Point(27., 0.)));
        assert!(game.place(MachineKind::Feeder, Point(0., 0.)));
        assert!(!game.place(MachineKind::Mill, Point(0., 0.)));
        assert!(game.place(MachineKind::Mill, Point(2., 0.)));
        game.update(1., Point(0., 1.));
        assert!(game.player.1 <= -0.8);
        assert!(game.targets(MachineKind::Feeder));
        game.update(0.45, Point(1., 1.));
        assert!(game.clear(game.player));
        assert!(game.targets(MachineKind::Mill));
        let route = Route(vec![Point(0., 0.), Point(1., 0.), Point(2., 0.)]);
        game.player = Point(1., 0.);
        assert!(!game.connect(route.clone()));
        game.player = Point(1., -1.);
        assert!(game.connect(route));
        assert!(!game.place(MachineKind::Mill, Point(1., 0.)));
    }

    #[test]
    fn straight_belts_and_turns_block_movement() {
        let mut game = test_game();
        assert!(game.connect(test_route()));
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
        assert!(game.targets(MachineKind::Mill));
        game.interact();
        game.update(CYCLE * 3., Point::default());
        assert_eq!(game.mill().ready.count(Item::Planks), 0);
    }

    // A player at the origin with a tool in hand, beside one source.
    fn beside(kind: SourceKind, tool: Item) -> Game {
        let mut g = Game::default();
        g.put(kind, 1, 0);
        g.hotbar.add(tool, 1);
        g.hotbar.equip(0);
        g
    }

    #[test]
    fn every_source_breaks_under_its_own_tool_into_its_own_loot() {
        let at = Point(1., 0.);
        for kind in SourceKind::ALL {
            let spec = kind.spec();
            for tool in Item::ALL.into_iter().filter(|&i| Some(i) != spec.tool) {
                let mut g = beside(kind, tool);
                assert_eq!(g.target_at(at), None, "{kind:?} {tool:?}");
                chop(&mut g, at);
                assert_eq!(g.sources[0].hits, 0, "{kind:?} {tool:?}");
            }
            let mut g = beside(kind, spec.tool.unwrap_or_default());
            if spec.tool.is_some() {
                for _ in 1..spec.hits {
                    chop(&mut g, at);
                    assert!(g.sources[0].stands() && g.drops.is_empty(), "{kind:?}");
                }
                chop(&mut g, at);
            } else {
                assert!(g.harvest(at), "{kind:?}");
                // The one wood that was held to swing at it.
                g.hotbar = Hotbar::default();
            }
            assert_eq!(g.sources[0].cooldown, spec.regrow, "{kind:?}");
            assert!(g.drops.iter().all(|loot| loot.at.tile() == at));
            assert!(g.is_sound());
            g.player = at;
            rest(&mut g, 2.);
            for &(item, count) in spec.drops {
                assert_eq!(g.hotbar.count(item), count, "{kind:?}");
            }
            g.player = Point::default();
            g.update(spec.regrow, Point::default());
            assert!(g.sources[0].stands(), "{kind:?}");
        }
    }

    #[test]
    fn a_station_takes_nothing_and_no_belt_reaches_it() {
        for kind in [MachineKind::Bench, MachineKind::Anvil] {
            let mut g = Game::default();
            assert!(g.set_up(MachineKind::Feeder, Point(-3., 0.)));
            assert!(g.set_up(kind, Point(1., 0.)));
            assert!(g.factory.partners(0).is_empty() && g.factory.partners(1).is_empty());
            // A resource in the hand and more in the bar.
            g.hotbar.add(Item::Wood, 8);
            g.hotbar.add(Item::BronzeBar, 5);
            g.events.clear();
            for held in [Item::Wood, Item::BronzeBar] {
                g.hold(held);
                g.interact();
            }
            assert_eq!(g.hotbar.count(Item::Wood), 8);
            assert_eq!(g.hotbar.count(Item::BronzeBar), 5);
            assert!(g.events.iter().all(|e| *e != Event::Loaded(Point(1., 0.))));
            let station = g.machine(kind);
            assert!(station.stock.stacks().is_empty() && station.working.is_none());
        }
    }

    // A feeder with a belt to the mill, and above it another one with a belt to the furnace.
    fn two_belts() -> Game {
        let mut g = Game {
            player: Point(-1., 0.),
            ..Game::default()
        };
        for (kind, y) in [(MachineKind::Mill, 0.), (MachineKind::Furnace, 3.)] {
            assert!(g.set_up(MachineKind::Feeder, Point(0., y)));
            assert!(g.set_up(kind, Point(3., y)));
            assert!(g.connect(straight(y)));
        }
        g.events.clear();
        g
    }

    fn straight(y: f32) -> Route {
        Route([0., 1., 2., 3.].map(|x| Point(x, y)).to_vec())
    }

    fn run(g: &mut Game, seconds: usize) {
        for _ in 0..seconds * 60 {
            g.update(1. / 60., Point::default());
            assert!(g.is_sound());
        }
    }

    #[test]
    fn two_lines_run_on_their_own() {
        let mut g = two_belts();
        for item in [Item::Wood, Item::BronzeOre, Item::Stone] {
            g.hotbar.add(item, 3);
        }
        // With nothing held, E loads what the machine at the end of the belt uses.
        g.interact();
        assert_eq!(g.hotbar.count(Item::Wood), 0);
        assert_eq!(g.hotbar.count(Item::BronzeOre), 3);
        g.player = Point(-1., 3.);
        g.interact();
        assert_eq!(g.hotbar.count(Item::BronzeOre), 0);
        assert_eq!(g.hotbar.count(Item::Stone), 3);
        run(&mut g, 20);
        assert_eq!(
            (
                g.mill().ready.count(Item::Planks),
                g.machine(MachineKind::Furnace).ready.count(Item::BronzeBar)
            ),
            (6, 3)
        );
        assert!(g.drops.is_empty());
        g.player = Point(3., 4.);
        g.interact();
        assert_eq!(g.hotbar.count(Item::BronzeBar), 3);
    }

    #[test]
    fn any_resource_goes_on_a_belt_and_falls_off_where_it_is_of_no_use() {
        let mut g = two_belts();
        g.hotbar.add(Item::Axe, 1);
        g.hold(Item::Axe);
        g.interact();
        assert!(g.events.is_empty());
        // The stone and the mushroom are in front of the wood, and do not hold it up.
        for (item, count) in [(Item::Stone, 2), (Item::Mushroom, 1), (Item::Wood, 2)] {
            g.hotbar.add(item, count);
            g.hold(item);
            g.interact();
            assert_eq!(g.hotbar.count(item), 0, "{item:?}");
        }
        g.events.clear();
        run(&mut g, 20);
        assert_eq!(g.mill().ready.count(Item::Planks), 4);
        assert!(g.factory.belts[0].cargo.is_empty());
        let fallen: Vec<Item> = g.drops.iter().map(|d| d.item).collect();
        assert_eq!(fallen, [Item::Stone, Item::Stone, Item::Mushroom]);
        for loot in &g.drops {
            assert_eq!(loot.at.tile(), Point(4., 0.));
            assert!(g.events.contains(&Event::Spilled(loot.at)));
        }
        g.player = Point(4., -1.);
        run(&mut g, 2);
        assert_eq!(
            (g.hotbar.count(Item::Stone), g.hotbar.count(Item::Mushroom)),
            (2, 1)
        );
    }

    #[test]
    fn cargo_falls_on_the_end_of_the_belt_when_the_machine_is_closed_in() {
        let mut g = two_belts();
        for (x, y) in [(2, -1), (3, -1), (4, -1), (4, 0), (4, 1), (3, 1), (2, 1)] {
            g.put(SourceKind::Tree, x, y);
        }
        g.hotbar.add(Item::Stone, 1);
        g.hold(Item::Stone);
        g.interact();
        run(&mut g, 10);
        assert_eq!(g.drops[0].at.tile(), Point(2., 0.));
        g.player = Point(1.5, -1.);
        run(&mut g, 2);
        assert_eq!(g.hotbar.count(Item::Stone), 1);
    }

    #[test]
    fn placing_takes_the_machine_from_the_bar_and_fails_without_one() {
        let mut g = Game::default();
        assert!(!g.place(MachineKind::Feeder, Point(0., 1.)));
        g.hotbar.add(Item::Feeder, 2);
        assert!(g.place(MachineKind::Feeder, Point(0., 1.)));
        // No room, so it stays in the bar.
        assert!(!g.place(MachineKind::Feeder, Point(1., 1.)));
        assert_eq!(g.hotbar.count(Item::Feeder), 1);
        assert!(g.place(MachineKind::Feeder, Point(6., 1.)));
        assert_eq!(g.hotbar.count(Item::Feeder), 0);
        assert!(!g.place(MachineKind::Feeder, Point(3., 1.)));
        assert_eq!(g.factory.machines.len(), 2);
    }

    // A machine at the origin, and a player below it with the pickaxe in hand.
    fn wrecker(kind: MachineKind) -> Game {
        let mut g = Game {
            player: Point(0., -1.),
            ..Game::default()
        };
        assert!(g.set_up(kind, Point::default()));
        g.hotbar.add(Item::Pickaxe, 1);
        g.equip(0);
        g.events.clear();
        g
    }

    // Swings at the origin this many times.
    fn knock(g: &mut Game, times: u32) {
        for _ in 0..times {
            g.swing_at(Point::default());
            g.update(SWING, Point::default());
        }
    }

    fn lying(g: &Game) -> Vec<(Item, u32)> {
        g.drops.iter().map(|l| (l.item, l.count)).collect()
    }

    #[test]
    fn the_last_hit_takes_a_machine_back_to_be_placed_again() {
        use Event::*;
        let mut g = wrecker(MachineKind::Mill);
        let at = Point::default();
        knock(&mut g, MACHINE_HITS - 1);
        assert_eq!(g.factory.machines[0].hits, MACHINE_HITS - 1);
        assert_eq!(g.events, [Swung(at), Knocked(at), Swung(at), Knocked(at)]);
        assert!(g.is_sound());
        g.events.clear();
        knock(&mut g, 1);
        assert_eq!(g.events, [Swung(at), Knocked(at), Dismantled(at)]);
        assert!(g.factory.machines.is_empty());
        assert_eq!(lying(&g), [(Item::Mill, 1)]);
        assert!(g.is_sound());
        rest(&mut g, 2.);
        assert_eq!(g.hotbar.count(Item::Mill), 1);
        assert!(g.place(MachineKind::Mill, Point(3., 0.)));
        assert_eq!(g.hotbar.count(Item::Mill), 0);
        let mill = g.mill();
        assert_eq!((mill.id, mill.hits), (1, 0));
    }

    #[test]
    fn bare_hands_take_back_only_what_they_can_make() {
        for kind in MachineKind::ALL {
            let mut g = wrecker(kind);
            g.hotbar.unequip();
            knock(&mut g, MACHINE_HITS);
            let back = kind == MachineKind::Bench;
            assert_eq!(g.factory.machines.is_empty(), back, "{kind:?}");
            assert_eq!(g.events.is_empty(), !back, "{kind:?}");
        }
        // Not with something else in the hand, nor at the air.
        let mut g = wrecker(MachineKind::Bench);
        g.hotbar.add(Item::Wood, 1);
        g.hold(Item::Wood);
        knock(&mut g, MACHINE_HITS);
        g.hotbar.unequip();
        g.swing_at(Point(1., -1.));
        assert!(g.swing.is_none());
        assert_eq!(g.factory.machines[0].hits, 0);
    }

    #[test]
    fn stray_hits_on_a_machine_do_not_add_up() {
        let mut g = wrecker(MachineKind::Bench);
        for _ in 0..MACHINE_HITS {
            knock(&mut g, 1);
            assert_eq!(g.factory.machines[0].hits, 1);
            assert!(g.is_sound());
            rest(&mut g, MACHINE_SETTLES);
            assert_eq!(g.factory.machines[0].hits, 0);
        }
    }

    #[test]
    fn every_kind_of_machine_can_be_taken_back() {
        for kind in MachineKind::ALL {
            let mut g = wrecker(kind);
            knock(&mut g, MACHINE_HITS);
            assert_eq!(lying(&g), [(kind.spec().item, 1)]);
        }
    }

    #[test]
    fn a_busy_furnace_gives_back_all_that_it_held() {
        let mut g = wrecker(MachineKind::Furnace);
        let furnace = &mut g.factory.machines[0];
        furnace.stock.add(Item::BronzeOre, 2);
        furnace.ready.add(Item::BronzeBar, 3);
        furnace.start();
        knock(&mut g, MACHINE_HITS);
        // One ore was in the fire.
        let held = [
            (Item::Furnace, 1),
            (Item::BronzeOre, 2),
            (Item::BronzeBar, 3),
        ];
        assert_eq!(lying(&g), held);
        for (i, loot) in g.drops.iter().enumerate() {
            assert_eq!(loot.at.tile(), Point::default());
            assert!(g.drops[..i].iter().all(|o| o.at.distance(loot.at) > 0.3));
        }
        // All of it comes without a step.
        rest(&mut g, 2.);
        for (item, count) in held {
            assert_eq!(g.hotbar.count(item), count, "{item:?}");
        }
        assert!(g.drops.is_empty() && g.is_sound());
    }

    #[test]
    fn loot_of_a_machine_stays_in_its_tile_whatever_it_held_and_wherever_the_player_is() {
        for player in [(1.4, 0.), (-1., -1.), (0., 1.5), (-1.6, 0.3)] {
            let mut g = wrecker(MachineKind::Feeder);
            g.player = Point(player.0, player.1);
            for item in Item::ALL.into_iter().filter(|i| i.is_resource()) {
                g.factory.machines[0].stock.add(item, 2);
            }
            knock(&mut g, MACHINE_HITS);
            let resources = Item::ALL.into_iter().filter(|i| i.is_resource());
            assert_eq!(g.drops.len(), 1 + resources.count(), "{player:?}");
            let tile = |l: &Loot| l.at.tile() == Point::default();
            assert!(g.drops.iter().all(tile), "{player:?}");
        }
    }

    #[test]
    fn only_the_pickaxe_in_reach_of_what_is_in_front_hits_a_machine() {
        let mut g = wrecker(MachineKind::Mill);
        let aim = Point::default();
        assert_eq!(g.target_at(aim), Some(Target::Machine(0)));
        g.hotbar.add(Item::Axe, 1);
        g.equip(1);
        assert_eq!(g.target_at(aim), None);
        knock(&mut g, MACHINE_HITS);
        assert_eq!(g.factory.machines[0].hits, 0);
        g.equip(0);
        g.player = Point(0., -2.);
        assert_eq!(g.target_at(aim), None);
        // A tree in front takes the aim, and the pickaxe does not fit it.
        g.player = Point(1., -1.);
        g.put(SourceKind::Tree, 0, -1);
        assert_eq!(g.target_at(aim), None);
        g.sources[0].cooldown = 1.;
        assert_eq!(g.target_at(aim), Some(Target::Machine(0)));
    }

    #[test]
    fn a_full_bar_leaves_a_machine_on_the_ground() {
        let mut g = wrecker(MachineKind::Mill);
        let axe = Stack {
            item: Item::Axe,
            count: 1,
        };
        g.hotbar.slots[1..].fill(Some(axe));
        knock(&mut g, MACHINE_HITS);
        rest(&mut g, 2.);
        assert_eq!(lying(&g), [(Item::Mill, 1)]);
        g.hotbar.slots[1] = None;
        rest(&mut g, 2.);
        assert_eq!(g.hotbar.count(Item::Mill), 1);
    }

    #[test]
    fn a_feeder_goes_with_its_belt_and_the_other_line_stays() {
        let mut g = two_belts();
        g.player = Point(-1., 0.);
        // The mill is busy, so no log goes in while the feeder is being hit.
        g.factory.machines[1].working = Some(Item::Planks);
        g.factory.machines[0].stock.add(Item::Wood, 5);
        g.factory.feed();
        g.update(0.1, Point::default());
        assert!(!g.factory.belts[0].cargo.is_empty());
        g.hotbar.add(Item::Pickaxe, 1);
        g.equip(0);
        knock(&mut g, MACHINE_HITS);
        assert_eq!((g.factory.machines.len(), g.factory.belts.len()), (3, 1));
        assert_eq!(g.belt().from, 2);
        assert_eq!(lying(&g), [(Item::Feeder, 1), (Item::Wood, 5)]);
        assert!(g.is_sound());
    }

    #[test]
    fn a_feeder_and_a_machine_have_one_belt_each() {
        let mut g = two_belts();
        g.player = Point(-5., 0.);
        // From the lower feeder to the furnace, which both had another belt.
        let route = [(0, 0), (0, 1), (1, 1), (2, 1), (3, 1), (3, 2), (3, 3)];
        // The mill's own column is free above it.
        let route = Route(route.map(|(x, y)| Point(x as f32, y as f32)).to_vec());
        assert!(g.connect(route.clone()));
        assert_eq!(g.factory.belts.len(), 1);
        assert_eq!(g.belt().route, route);
        assert!(g.is_sound());
        // The upper feeder and the mill can each get one again, but not across this belt.
        let crossing = [(0, 3), (1, 3), (1, 2), (1, 1), (1, 0), (2, 0), (3, 0)];
        let crossing = Route(crossing.map(|(x, y)| Point(x as f32, y as f32)).to_vec());
        assert!(!g.connect(crossing));
        assert!(g.connect(straight(0.)));
        assert_eq!(g.belt().route, straight(0.));
        assert_eq!(g.factory.belts.len(), 1);
    }

    #[test]
    fn taking_a_machine_returns_its_cargo_and_leaves_the_other_line_alone() {
        let mut g = two_belts();
        g.player = Point(-1., 3.);
        g.hotbar.add(Item::BronzeOre, 2);
        g.interact();
        g.update(0.1, Point::default());
        assert!(!g.factory.belts[1].cargo.is_empty());
        g.player = Point(3., 2.);
        g.hotbar.add(Item::Pickaxe, 1);
        g.hold(Item::Pickaxe);
        for _ in 0..MACHINE_HITS {
            g.swing_at(Point(3., 3.));
            g.update(SWING, Point::default());
        }
        assert_eq!(g.factory.belts.len(), 1);
        assert_eq!(g.belt().route, straight(0.));
        assert_eq!(g.factory.machines[2].stock.count(Item::BronzeOre), 2);
        // Belts start at the feeder and end at something that takes them.
        let backward = Route(straight(0.).0.into_iter().rev().collect());
        assert!(!g.connect(backward));
    }

    #[test]
    fn a_full_bar_leaves_everything_where_it_is() {
        let mut g = two_belts();
        g.hotbar.slots.fill(Some(Stack {
            item: Item::Axe,
            count: 1,
        }));
        let at = Point(-1., -0.5);
        g.drop(Item::Stone, at);
        g.factory.machines[1].ready.add(Item::Planks, 4);
        rest(&mut g, 1.);
        g.player = Point(3., -1.);
        g.interact();
        assert_eq!(g.drops[0].at, at);
        assert_eq!((g.mill().ready.count(Item::Planks), g.events.len()), (4, 0));
        g.hotbar.slots[17] = None;
        g.interact();
        assert_eq!(
            (
                g.mill().ready.count(Item::Planks),
                g.hotbar.count(Item::Planks)
            ),
            (0, 4)
        );
    }

    #[test]
    fn collecting_takes_each_kind_that_fits_and_leaves_the_rest() {
        let mut g = test_game();
        g.hotbar.slots.fill(Some(Stack {
            item: Item::Axe,
            count: 1,
        }));
        g.hotbar.slots[0] = Some(Stack {
            item: Item::Planks,
            count: 1,
        });
        // No machine makes two kinds yet.
        g.factory.machines[1].ready.add(Item::BronzeBar, 2);
        g.factory.machines[1].ready.add(Item::Planks, 3);
        g.player = Point(MACHINE.0, MACHINE.1 - 1.);
        g.interact();
        let ready = &g.mill().ready;
        let left = [Item::BronzeBar, Item::Planks].map(|item| ready.count(item));
        assert_eq!(left, [2, 0]);
        assert_eq!(g.hotbar.count(Item::Planks), 4);
        assert_eq!(g.events, [Event::Collected(MACHINE)]);
    }

    fn with(items: &[(Item, u32)]) -> Game {
        let mut g = Game {
            player: Point(0., 0.),
            ..Game::default()
        };
        for &(item, count) in items {
            g.hotbar.add(item, count);
        }
        g
    }

    #[test]
    fn crafting_spends_the_exact_cost_and_the_product_is_picked_up() {
        let mut g = with(&[(Item::Wood, 3), (Item::Stone, 2)]);
        assert!(g.can_craft(Workplace::Hands, Item::Axe));
        assert!(g.craft(Workplace::Hands, Item::Axe));
        assert_eq!(g.hotbar.count(Item::Wood), 1);
        assert_eq!(g.hotbar.count(Item::Stone), 0);
        assert_eq!(g.events, [Event::Crafted(g.player)]);
        // It pops out first, and is not in the bar before it lands.
        assert_eq!((g.drops.len(), g.hotbar.count(Item::Axe)), (1, 0));
        g.update(TOSS, Point::default());
        g.update(0.1, Point::default());
        assert_eq!((g.drops.len(), g.hotbar.count(Item::Axe)), (0, 1));
    }

    #[test]
    fn a_product_follows_a_player_who_walks_on() {
        let mut g = with(&[(Item::Wood, 8)]);
        assert!(g.craft(Workplace::Hands, Item::Bench));
        for _ in 0..90 {
            g.update(1. / 30., Point(1., 0.));
        }
        assert_eq!(g.hotbar.count(Item::Bench), 1);
    }

    #[test]
    fn a_missing_ingredient_or_an_unknown_product_changes_nothing() {
        let mut g = with(&[(Item::Wood, 2), (Item::Stone, 1)]);
        for output in [Item::Axe, Item::Furnace, Item::Wood] {
            assert!(!g.can_craft(Workplace::Hands, output));
            assert!(!g.craft(Workplace::Hands, output));
        }
        assert_eq!(g.hotbar.count(Item::Wood), 2);
        assert_eq!(g.hotbar.count(Item::Stone), 1);
        assert!(g.drops.is_empty() && g.events.is_empty());
    }

    #[test]
    fn a_station_works_only_in_reach_and_only_from_its_own_list() {
        let mut g = with(&[(Item::Wood, 20), (Item::Stone, 20), (Item::BronzeBar, 5)]);
        assert!(g.set_up(MachineKind::Bench, Point(2., 0.)));
        assert!(g.set_up(MachineKind::Furnace, Point(0., 1.)));
        let (bench, furnace) = (g.factory.machines[0].id, g.factory.machines[1].id);
        let at_bench = Workplace::Machine(bench);
        g.events.clear();
        // A furnace has recipes, but nobody crafts them.
        assert!(g.recipes_at(Workplace::Machine(furnace)).is_empty());
        assert!(!g.craft(Workplace::Machine(furnace), Item::BronzeBar));
        assert!(!g.craft(at_bench, Item::Axe));
        assert!(!g.craft(Workplace::Hands, Item::Furnace));
        g.player = Point(2. - REACH - 0.01, 0.);
        assert!(!g.in_reach(at_bench) && !g.craft(at_bench, Item::Furnace));
        assert!(g.events.is_empty() && g.hotbar.count(Item::Wood) == 20);
        g.player = Point(2. - REACH, 0.);
        assert!(g.craft(at_bench, Item::Furnace));
        // It comes out of the station and lands where the player stands.
        let loot = g.drops[0];
        assert_eq!((loot.from, loot.at), (Point(2., 0.), g.player));
        assert_eq!(g.events, [Event::Crafted(Point(2., 0.))]);
        g.factory.remove(bench);
        assert!(g.recipes_at(at_bench).is_empty() && !g.in_reach(at_bench));
    }

    #[test]
    fn a_product_without_room_in_the_bar_waits_on_the_ground() {
        let mut g = with(&[(Item::Wood, 9), (Item::Stone, 9)]);
        let tool = Stack {
            item: Item::Pickaxe,
            count: 1,
        };
        for slot in g.hotbar.slots.iter_mut().filter(|s| s.is_none()) {
            *slot = Some(tool);
        }
        assert!(g.craft(Workplace::Hands, Item::Axe));
        for _ in 0..60 {
            g.update(1. / 30., Point::default());
        }
        assert_eq!(g.drops.len(), 1);
        g.hotbar.slots[17] = None;
        g.update(1. / 30., Point::default());
        assert_eq!((g.drops.len(), g.hotbar.count(Item::Axe)), (0, 1));
    }

    #[test]
    fn a_new_game_has_both_kinds_of_rock_in_sight_of_the_clearing() {
        let g = Game::new();
        for kind in [SourceKind::Rock, SourceKind::BronzeRock] {
            let near = |s: &&Source| s.kind == kind && s.at.0.abs() <= 12. && s.at.1.abs() <= 8.;
            assert!(g.sources.iter().filter(near).count() >= 3, "{kind:?}");
        }
        for (i, source) in g.sources.iter().enumerate() {
            assert!(g.sources[..i].iter().all(|o| o.at != source.at));
            assert!(g.drops.iter().all(|loot| loot.at != source.at));
        }
    }
}
