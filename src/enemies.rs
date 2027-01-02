// The enemies and what goes on in their heads. They appear out of the player's sight and wander
// around the place where they did. Like the factory they advance in fixed steps, and all chance
// comes from `noise` over a counter that is saved, so the same game always goes the same way.
use crate::catalog::{EnemyKind, Item};
use crate::simulation::{EDGE, Point, REACH, START, noise};
use bevy::reflect::{Reflect, std_traits::ReflectDefault};

pub const STEP: f32 = 1. / 64.;
// A kind appears within this many tiles outward from its ring, so each has its own surroundings.
const BAND: f32 = 12.;
// At the start of a world all of them are there, at least this far from the player.
const AWAY: f32 = 14.;
// Later an enemy appears only outside what this much to each side of the middle of the view would
// show: a window of 1920 by 1080 at the usual zoom, and a tile more for its picture. The rules do
// not know the camera. Further out the whole map fits in a window, and no distance is enough.
pub const VIEW: Point = Point(21., 12.25);
// It stays this close to where it appeared while it wanders,
pub const LEASH: f32 = 5.;
// though one that hunts goes this far,
const CHASE: f32 = 9.;
// and picks the next spot to wander to within this many tiles of it, along each axis.
const ROAM: u32 = 3;
// A wandering enemy takes its time: this part of its speed.
const STROLL: f32 = 0.5;
// Seconds between two walks: at least this, and up to so much more.
const IDLE: (f32, f32) = (1., 3.);
// Seconds until the next one appears: this in an empty world, and this much more in a full one.
const REFILL: (f32, f32) = (1., 9.);
// A swing hits what is within this angle of its aim, on both sides. This is the cosine of 60
// degrees.
const ARC: f32 = 0.5;
// An enemy this close is hit wherever the swing goes.
const TOUCHING: f32 = 0.35;
// A hit staggers an enemy when it takes at least this part of its full health. A lighter one hurts
// and no more, or quick clicks with bare hands would hold off anything.
const STAGGER: f32 = 0.3;
// Seconds that a staggered enemy does nothing, and how far it is pushed in that time.
pub const STUN: f32 = 0.35;
const PUSH: f32 = 0.8;
// Two that are after the player keep this far apart, and make way for each other at this speed.
const APART: f32 = 0.7;
const MAKE_WAY: f32 = 1.5;
// It starts an attack within this part of its reach, so that one step back is not enough.
const CLOSE: f32 = 0.75;
// Seconds that an attack takes once it has landed or missed.
pub const STRIKE: f32 = 0.2;
// Seconds that it tries to get past what is in the way.
const PATIENCE: f32 = 1.5;
// It loses a player who is this many times as far away as it can see.
const LOST: f32 = 1.5;
// Tiles looked at for one that appears. Without luck the next turn tries again.
const TRIES: usize = 24;
// These set the uses of `noise` here apart from the others, and from each other.
const SALT: i32 = 7919;
const LOOT_SALT: i32 = 6101;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum Facing {
    // As the art is drawn.
    #[default]
    Right,
    Left,
}

// What an enemy is doing, and the seconds left for it.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Default)]
pub enum Mind {
    Idle { time: f32 },
    // It gives up when the time is over, so nothing in the way holds it forever.
    Roam { to: Point, time: f32 },
    // After the player, for this long if it gets no closer.
    Hunt { time: f32 },
    // About to attack, and shows it.
    WindUp { time: f32 },
    // The attack, at where the player was when it landed or missed.
    Strike { to: Point, time: f32 },
    Rest { time: f32 },
    // It was hit, and slides in this direction, which has a length of one.
    Stunned { away: Point, time: f32 },
}

impl Default for Mind {
    fn default() -> Self {
        Mind::Idle { time: 0. }
    }
}

impl Mind {
    fn is_sound(self) -> bool {
        let fine = |t: f32| t >= 0. && t.is_finite();
        match self {
            Mind::Idle { time }
            | Mind::Hunt { time }
            | Mind::WindUp { time }
            | Mind::Rest { time } => fine(time),
            Mind::Roam { to, time } | Mind::Strike { to, time } => to.on_map() && fine(time),
            Mind::Stunned { away, time } => {
                away.distance(Point(0., 0.)) < 1.1 && time <= STUN && fine(time)
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Enemy {
    // Given out once, so the drawing can follow one enemy.
    pub id: u32,
    pub kind: EnemyKind,
    pub at: Point,
    // Where it appeared.
    pub home: Point,
    // Damage taken, up to the health of its kind.
    pub hurt: f32,
    // It was hit, and has not given up on the player since.
    pub provoked: bool,
    pub facing: Facing,
    pub mind: Mind,
}

// An attack that reached the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub damage: f32,
    pub from: Point,
}

// What the enemies can see of the rest of the game.
pub struct Around<'a> {
    pub player: Point,
    // Whether somebody can stand here, by the same test as for the player.
    pub clear: &'a dyn Fn(Point) -> bool,
    // Whether nothing at all is on this tile.
    pub vacant: &'a dyn Fn(Point) -> bool,
}

// A zero default is a peaceful world.
#[derive(Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Default)]
pub struct Enemies {
    // In the order they appeared.
    pub list: Vec<Enemy>,
    // The id of the next enemy.
    next_id: u32,
    // How often chance decided something.
    rolled: u32,
    // The same for loot, by itself so that the order of the kills alone decides what they give.
    loot_rolled: u32,
    remainder: f32,
    // Seconds until the next one may appear.
    wait: f32,
    // Whether enemies appear by themselves.
    pub wild: bool,
}

fn roll(rolled: &mut u32) -> u32 {
    salted_roll(rolled, SALT)
}

fn salted_roll(rolled: &mut u32, salt: i32) -> u32 {
    *rolled = rolled.wrapping_add(1);
    noise(*rolled as i32, salt)
}

// From 0 up to 1.
fn part(n: u32) -> f32 {
    (n % 1024) as f32 / 1024.
}

fn chance(rolled: &mut u32) -> f32 {
    part(roll(rolled))
}

// A whole number from `-most` to `most`.
fn around(rolled: &mut u32, most: u32) -> f32 {
    (roll(rolled) % (2 * most + 1)) as f32 - most as f32
}

// Whether a swing from here in this direction reaches an enemy there.
fn in_arc(from: Point, toward: Point, at: Point) -> bool {
    let distance = from.distance(at);
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    let along = dx * toward.0 + dy * toward.1;
    let length = toward.0.hypot(toward.1);
    distance <= TOUCHING || distance <= REACH && length > 0. && along >= ARC * distance * length
}

// Whether the player could see this spot from here. The view stops at the edge of the map, so it
// shows more of the other side there.
pub fn in_view(player: Point, at: Point) -> bool {
    let sees = |player: f32, at: f32, half: f32| {
        let most = (EDGE as f32 + 1.5 - half).max(0.);
        (at - player.clamp(-most, most)).abs() < half
    };
    sees(player.0, at.0, VIEW.0) && sees(player.1, at.1, VIEW.1)
}

impl Enemy {
    pub fn is_slain(&self) -> bool {
        self.hurt >= self.kind.spec().health
    }

    // It comes no closer to the start than this. One that a scenario put inside the ring of its
    // kind stays where it is from there.
    fn ring(&self) -> f32 {
        self.kind.spec().ring.min(self.home.distance(START))
    }

    fn is_after_player(&self) -> bool {
        match self.mind {
            Mind::Idle { .. } | Mind::Roam { .. } => false,
            Mind::Hunt { .. }
            | Mind::WindUp { .. }
            | Mind::Strike { .. }
            | Mind::Rest { .. }
            | Mind::Stunned { .. } => true,
        }
    }

    // How far it may be from home now. One that is on its way back gets no farther.
    fn leash(&self) -> f32 {
        let leash = if self.is_after_player() { CHASE } else { LEASH };
        leash.max(self.at.distance(self.home))
    }

    // Whether it may go here, apart from what stands in the way.
    fn allows(&self, p: Point, leash: f32) -> bool {
        p.on_map() && p.distance(START) >= self.ring() && p.distance(self.home) <= leash
    }

    // Whether the player is somewhere it can follow, and this close to it. From the edge of its
    // ring it still reaches a little inside, so that nobody hits it from there for free.
    fn can_hunt(&self, player: Point, sight: f32) -> bool {
        let edge = self.ring() - self.kind.spec().reach;
        player.on_map()
            && player.distance(START) >= edge
            && player.distance(self.home) <= CHASE
            && self.at.distance(player) <= sight
    }

    // Whether the player is close enough to attack. It comes closer than its full reach when it can.
    fn can_strike(&self, player: Point) -> bool {
        let reach = self.kind.spec().reach;
        let part = if self.allows(player, CHASE) {
            CLOSE
        } else {
            1.
        };
        self.at.distance(player) <= reach * part
    }

    fn notices(&self, around_it: &Around) -> bool {
        let spec = self.kind.spec();
        (self.provoked || !spec.neutral)
            && self.can_hunt(around_it.player, spec.sight)
            && self.sees_way(around_it.player, CHASE, around_it.clear)
    }

    // Almost straight up or down keeps the facing.
    fn face(&mut self, to: Point) {
        let dx = to.0 - self.at.0;
        if dx.abs() > self.at.distance(to) / 4. {
            self.facing = if dx < 0. { Facing::Left } else { Facing::Right };
        }
    }

    // One step toward a spot, along whatever is in the way. Returns whether it got somewhere.
    fn walk(&mut self, to: Point, speed: f32, clear: &dyn Fn(Point) -> bool) -> bool {
        let from = self.at;
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let distance = dx.hypot(dy);
        if distance == 0. {
            return false;
        }
        self.face(to);
        let length = (speed * STEP).min(distance);
        let part = length / distance;
        self.shift(Point(dx * part, dy * part), clear);
        self.at.distance(from) > length / 2.
    }

    // Goes this far, along each axis by itself so that it slides along what is in the way.
    fn shift(&mut self, by: Point, clear: &dyn Fn(Point) -> bool) {
        let leash = self.leash();
        for next in [(by.0, 0.), (0., by.1)] {
            let next = Point(self.at.0 + next.0, self.at.1 + next.1);
            if self.allows(next, leash) && clear(next) {
                self.at = next;
            }
        }
    }

    // Returns an attack that lands.
    fn step(&mut self, around_it: &Around, rolled: &mut u32) -> Option<Blow> {
        let spec = self.kind.spec();
        let player = around_it.player;
        let mut blow = None;
        self.mind = match self.mind {
            Mind::Idle { .. } | Mind::Roam { .. } if self.notices(around_it) => {
                Mind::Hunt { time: PATIENCE }
            }
            Mind::Idle { time } if time > STEP => Mind::Idle { time: time - STEP },
            Mind::Idle { .. } => self.wander(around_it, rolled),
            Mind::Roam { to, time } => {
                let going = self.walk(to, spec.speed * STROLL, around_it.clear);
                if going && time > STEP && self.at.distance(to) > 0.01 {
                    Mind::Roam {
                        to,
                        time: time - STEP,
                    }
                } else {
                    Mind::Idle {
                        time: IDLE.0 + IDLE.1 * chance(rolled),
                    }
                }
            }
            Mind::Stunned { away, time } => {
                // Fast at first and slower to the end, over `PUSH` in all.
                let length = 2. * PUSH * time / (STUN * STUN) * STEP;
                self.shift(Point(away.0 * length, away.1 * length), around_it.clear);
                if time > STEP {
                    Mind::Stunned {
                        away,
                        time: time - STEP,
                    }
                } else {
                    Mind::Hunt { time: PATIENCE }
                }
            }
            Mind::Hunt { time } => {
                if self.can_strike(player) {
                    self.face(player);
                    Mind::WindUp { time: spec.wind_up }
                } else if !self.can_hunt(player, spec.sight * LOST) || time <= 0. {
                    self.provoked = false;
                    self.go(self.home)
                } else if self.walk(player, spec.speed, around_it.clear) {
                    Mind::Hunt { time: PATIENCE }
                } else {
                    Mind::Hunt {
                        time: (time - STEP).max(0.),
                    }
                }
            }
            Mind::WindUp { time } => {
                self.face(player);
                if time > STEP {
                    Mind::WindUp { time: time - STEP }
                } else {
                    // Stepping out of reach until now avoids it.
                    if self.at.distance(player) <= spec.reach {
                        blow = Some(Blow {
                            damage: spec.damage,
                            from: self.at,
                        });
                    }
                    Mind::Strike {
                        to: player,
                        time: STRIKE,
                    }
                }
            }
            Mind::Strike { to, time } if time > STEP => Mind::Strike {
                to,
                time: time - STEP,
            },
            Mind::Strike { .. } => Mind::Rest { time: spec.rest },
            Mind::Rest { time } if time > STEP => Mind::Rest { time: time - STEP },
            Mind::Rest { .. } => Mind::Hunt { time: PATIENCE },
        };
        blow
    }

    // Walks there at its ease, with time to spare in case something is put in the way.
    fn go(&self, to: Point) -> Mind {
        let speed = self.kind.spec().speed * STROLL;
        Mind::Roam {
            to,
            time: 1. + 1.5 * self.at.distance(to) / speed,
        }
    }

    // Picks somewhere to go that it can walk to in a straight line, or waits a little longer.
    fn wander(&self, around_it: &Around, rolled: &mut u32) -> Mind {
        let here = Point(self.at.0.round(), self.at.1.round());
        // Between close trees only the next tile may be open.
        let centers = [(self.home, ROAM); 6].into_iter().chain([(here, 1); 6]);
        for (center, most) in centers {
            let [x, y] = [center.0, center.1].map(|c| c + around(rolled, most));
            let to = Point(x, y);
            let distance = self.at.distance(to);
            if distance > 0.5 && self.sees_way(to, self.leash(), around_it.clear) {
                return self.go(to);
            }
        }
        Mind::Idle { time: 0.5 }
    }

    // Whether it could walk there in a straight line.
    fn sees_way(&self, to: Point, leash: f32, clear: &dyn Fn(Point) -> bool) -> bool {
        let Point(x, y) = self.at;
        let parts = (self.at.distance(to) / 0.2).ceil();
        (1..=parts as usize).all(|i| {
            let part = i as f32 / parts;
            let p = Point(x + (to.0 - x) * part, y + (to.1 - y) * part);
            self.allows(p, leash) && clear(p)
        })
    }
}

impl Enemies {
    // Puts one here, in any world.
    pub fn add(&mut self, kind: EnemyKind, at: Point) {
        self.list.push(Enemy {
            id: self.next_id,
            kind,
            at,
            home: at,
            ..Enemy::default()
        });
        self.next_id = self.next_id.wrapping_add(1);
    }

    pub fn count(&self, kind: EnemyKind) -> usize {
        self.list.iter().filter(|e| e.kind == kind).count()
    }

    // Whether a swing from here in this direction would hit any.
    pub fn in_arc(&self, from: Point, toward: Point) -> bool {
        self.list.iter().any(|e| in_arc(from, toward, e.at))
    }

    // Whether something solid on this tile would hold one of them.
    pub fn touch(&self, tile: Point) -> bool {
        self.list.iter().any(|e| e.at.overlaps(tile))
    }

    // Hurts all that a swing reaches, and pushes back those that it staggers. Returns them as they
    // are now. Those that are slain are gone from the list.
    pub fn hit(&mut self, from: Point, toward: Point, damage: f32) -> Vec<Enemy> {
        let mut hit = Vec::new();
        self.list.retain_mut(|e| {
            if !in_arc(from, toward, e.at) {
                return true;
            }
            e.hurt += damage;
            e.provoked = true;
            let mut away = Point(e.at.0 - from.0, e.at.1 - from.1);
            let mut length = away.0.hypot(away.1);
            if length == 0. {
                (away, length) = (toward, toward.0.hypot(toward.1).max(1e-3));
            }
            if damage >= STAGGER * e.kind.spec().health {
                e.mind = Mind::Stunned {
                    away: Point(away.0 / length, away.1 / length),
                    time: STUN,
                };
            } else if !e.is_after_player() {
                e.mind = Mind::Hunt { time: PATIENCE };
            }
            hit.push(e.clone());
            !e.is_slain()
        });
        hit
    }

    // What a slain one of this kind leaves behind, piece by piece.
    pub fn loot(&mut self, kind: EnemyKind) -> Vec<Item> {
        let mut roll = || salted_roll(&mut self.loot_rolled, LOOT_SALT);
        let mut pieces = Vec::new();
        for drop in kind.spec().drops {
            if part(roll()) < drop.chance {
                let count = drop.min + roll() % (drop.max - drop.min + 1);
                pieces.extend((0..count).map(|_| drop.item));
            }
        }
        pieces
    }

    // Whether the next step is due, after the time that has been added with `pass`.
    pub fn is_due(&mut self) -> bool {
        let due = self.remainder >= STEP;
        if due {
            self.remainder -= STEP;
        }
        due
    }

    pub fn pass(&mut self, dt: f32) {
        self.remainder += dt;
    }

    // One step of `STEP` seconds. Returns the attacks that land in it.
    pub fn advance(&mut self, around_them: &Around) -> Vec<Blow> {
        if self.wild {
            if self.next_id == 0 {
                self.settle(around_them);
            }
            self.refill(around_them);
        }
        let rolled = &mut self.rolled;
        let all = self.list.iter_mut();
        let blows = all.filter_map(|e| e.step(around_them, rolled)).collect();
        self.make_way(around_them.clear);
        blows
    }

    // Moves those that are after the player out of each other.
    fn make_way(&mut self, clear: &dyn Fn(Point) -> bool) {
        for i in 1..self.list.len() {
            let (before, after) = self.list.split_at_mut(i);
            let a = &mut after[0];
            for b in before.iter_mut().filter(|b| b.is_after_player()) {
                let (dx, dy) = (a.at.0 - b.at.0, a.at.1 - b.at.1);
                let distance = dx.hypot(dy);
                if distance >= APART || !a.is_after_player() {
                    continue;
                }
                // Each pair on the same spot parts in a direction of its own.
                let (dx, dy) = if distance > 0.01 {
                    (dx / distance, dy / distance)
                } else {
                    let turn = part(noise(a.id as i32, b.id as i32)) * std::f32::consts::TAU;
                    (turn.cos(), turn.sin())
                };
                let length = (MAKE_WAY * STEP).min((APART - distance) / 2.);
                a.shift(Point(dx * length, dy * length), clear);
                b.shift(Point(-dx * length, -dy * length), clear);
            }
        }
    }

    // The world is full from its first step.
    fn settle(&mut self, around_them: &Around) {
        let far = |p: Point| p.distance(around_them.player) >= AWAY;
        for kind in EnemyKind::ALL {
            for _ in 0..kind.spec().cap {
                if let Some(at) = self.find_spot(kind, around_them.vacant, &far) {
                    self.add(kind, at);
                }
            }
        }
    }

    // Lets one appear now and then while some kind has fewer than it may have.
    fn refill(&mut self, around_them: &Around) {
        self.wait = (self.wait - STEP).max(0.);
        if self.wait > 0. {
            return;
        }
        let lacking = |k: &EnemyKind| self.count(*k) < k.spec().cap;
        let lacking: Vec<EnemyKind> = EnemyKind::ALL.into_iter().filter(lacking).collect();
        if !lacking.is_empty() {
            let kind = lacking[roll(&mut self.rolled) as usize % lacking.len()];
            let unseen = |p: Point| !in_view(around_them.player, p);
            if let Some(at) = self.find_spot(kind, around_them.vacant, &unseen) {
                self.add(kind, at);
            }
        }
        let most: usize = EnemyKind::ALL.iter().map(|k| k.spec().cap).sum();
        let full = (self.list.len() as f32 / most as f32).min(1.);
        self.wait = REFILL.0 + REFILL.1 * full;
    }

    // A free tile in the ring of this kind that also passes this test.
    fn find_spot(
        &mut self,
        kind: EnemyKind,
        vacant: &dyn Fn(Point) -> bool,
        fits: &dyn Fn(Point) -> bool,
    ) -> Option<Point> {
        let ring = kind.spec().ring;
        let mut tiles = std::iter::repeat_with(|| {
            let [x, y] = [0; 2].map(|_| around(&mut self.rolled, EDGE as u32));
            Point(x, y)
        });
        tiles
            .by_ref()
            .take(TRIES)
            .find(|&p| (ring..ring + BAND).contains(&p.distance(START)) && fits(p) && vacant(p))
    }

    // See `Game::is_sound`.
    pub fn is_sound(&self) -> bool {
        // `advance` would take very long to work off a large remainder.
        (0. ..1.).contains(&self.remainder)
            && (0. ..=REFILL.0 + REFILL.1).contains(&self.wait)
            && self.list.iter().enumerate().all(|(i, e)| {
                e.id < self.next_id
                    && self.list[..i].iter().all(|o| o.id != e.id)
                    && e.at.on_map()
                    && e.home.on_map()
                    && (0. ..e.kind.spec().health).contains(&e.hurt)
                    && e.mind.is_sound()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::MachineKind;
    use crate::simulation::{Game, kitted_game};

    const STILL: Point = Point(0., 0.);

    // One of each kind in a wild game, on free tiles in its ring.
    fn populated() -> Game {
        let mut g = Game::new();
        for kind in EnemyKind::ALL {
            let tiles = (0..=EDGE).map(|x| Point(x as f32, 0.));
            let fits = |p: &Point| p.distance(START) >= kind.spec().ring && g.is_vacant(*p);
            let at = tiles.into_iter().find(fits).unwrap();
            g.enemies.add(kind, at);
        }
        g
    }

    #[test]
    fn one_long_frame_and_many_short_ones_give_the_same_world() {
        // Half a step more, so that rounding of the short frames cannot cost a step.
        let more = STEP / 2.;
        for start in [Game::new, populated] {
            let (mut long, mut short, mut uneven) = (start(), start(), start());
            long.update(10., STILL);
            for _ in 0..600 {
                short.update(1. / 60., STILL);
            }
            for frame in 0..100 {
                uneven.update([0.15, 0.05][frame % 2], STILL);
            }
            for g in [&mut long, &mut short, &mut uneven] {
                g.update(more, STILL);
                g.enemies.remainder = 0.;
            }
            assert!(long.enemies.list.len() > 2);
            assert_eq!(long.enemies, short.enemies);
            assert_eq!(long.enemies, uneven.enemies);
        }
    }

    #[test]
    fn nothing_appears_in_a_peaceful_game() {
        for mut g in [Game::default(), kitted_game()] {
            g.update(120., STILL);
            assert!(g.enemies.list.is_empty());
        }
    }

    #[test]
    fn a_wild_world_starts_full_and_slowly_fills_up_again_out_of_sight() {
        let mut g = Game::new();
        g.update(STEP, STILL);
        let all: usize = EnemyKind::ALL.iter().map(|k| k.spec().cap).sum();
        assert!(g.enemies.list.len() * 10 >= all * 8);
        for e in &g.enemies.list {
            assert!(e.home.distance(START) >= e.kind.spec().ring, "{e:?}");
            assert!(e.home.distance(g.player) >= AWAY, "{e:?}");
        }
        // As after a great slaughter.
        g.enemies.list.clear();
        let player = Point(6., 4.);
        g.player = player;
        let mut known = 0;
        for second in 0..400 {
            g.update(1., STILL);
            // Spread over time.
            assert!(g.enemies.list.len() <= known + 1, "{second}");
            for e in &g.enemies.list[known..] {
                let from_start = e.home.distance(START);
                assert!(from_start >= e.kind.spec().ring, "{e:?}");
                assert!(from_start < e.kind.spec().ring + BAND, "{e:?}");
                assert!(!in_view(player, e.home), "{e:?}");
                assert!(g.is_vacant(e.home), "{e:?}");
            }
            known = g.enemies.list.len();
            for kind in EnemyKind::ALL {
                assert!(g.enemies.count(kind) <= kind.spec().cap, "{kind:?}");
            }
        }
        for kind in EnemyKind::ALL {
            assert_eq!(g.enemies.count(kind), kind.spec().cap, "{kind:?}");
        }
        assert!(g.events.is_empty());
        // One that is gone is replaced, under an id of its own.
        let gone = g.enemies.list.remove(0);
        g.update(60., STILL);
        assert_eq!(g.enemies.count(gone.kind), gone.kind.spec().cap);
        assert!(g.enemies.list.iter().all(|e| e.id != gone.id));
    }

    #[test]
    fn enemies_wander_near_home_around_what_is_solid() {
        let mut g = populated();
        // One in the corner of the map and one between a machine and the trees.
        g.sources.retain(|s| s.at.distance(Point(20., 20.)) > 2.);
        g.factory.place(MachineKind::Mill, Point(20., 20.));
        g.enemies.add(EnemyKind::Wolf, Point(21., 20.));
        g.sources.retain(|s| s.at != Point(26., -26.));
        g.enemies.add(EnemyKind::Slime, Point(26., -26.));
        let placed = g.enemies.list.len();
        let mut travelled = vec![0_f32; placed];
        for _ in 0..180 * 64 {
            let before: Vec<Point> = g.enemies.list.iter().map(|e| e.at).collect();
            g.update(STEP, STILL);
            for (i, e) in g.enemies.list.iter().enumerate() {
                assert!(e.at.on_map() && g.clear(e.at), "{e:?}");
                assert!(e.at.distance(e.home) <= LEASH, "{e:?}");
                assert!(e.at.distance(START) >= e.kind.spec().ring, "{e:?}");
                if let Some(&from) = before.get(i)
                    && i < placed
                {
                    travelled[i] += e.at.distance(from);
                }
            }
        }
        assert!(travelled.iter().all(|&d| d > 3.), "{travelled:?}");
        assert!(g.is_sound());
    }

    #[test]
    fn close_trees_do_not_hold_an_enemy() {
        let mut g = Game::new();
        g.update(60., STILL);
        g.enemies.wild = false;
        let all = g.enemies.list.clone();
        let mut farthest = vec![0_f32; all.len()];
        for _ in 0..60 {
            g.update(1., STILL);
            for ((far, old), e) in farthest.iter_mut().zip(&all).zip(&g.enemies.list) {
                *far = far.max(e.at.distance(old.at));
            }
        }
        for (far, e) in farthest.iter().zip(&all) {
            // Unless trees or its ring close in the tile on all sides.
            let sides = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)];
            let Point(x, y) = e.home;
            let open = sides.map(|(dx, dy)| Point(x + dx, y + dy));
            let open = open.iter().any(|&p| e.allows(p, LEASH) && g.clear(p));
            assert!(!open || *far > 0.9, "{far} {e:?}");
        }
    }

    #[test]
    fn over_many_kills_each_drop_comes_close_to_its_chance() {
        const KILLS: usize = 4000;
        // One kind after the other, and all in turn.
        for in_turn in [false, true] {
            let mut enemies = Enemies::default();
            let mut found = [const { Vec::new() }; EnemyKind::ALL.len()];
            for i in 0..KILLS * EnemyKind::ALL.len() {
                let kind = if in_turn {
                    i % EnemyKind::ALL.len()
                } else {
                    i / KILLS
                };
                found[kind].push(enemies.loot(EnemyKind::ALL[kind]));
            }
            for (kind, found) in EnemyKind::ALL.into_iter().zip(&found) {
                for drop in kind.spec().drops {
                    let count = |loot: &Vec<Item>| loot.iter().filter(|i| **i == drop.item).count();
                    let counts: Vec<usize> = found.iter().map(count).collect();
                    let share =
                        |n: usize| counts.iter().filter(|c| **c == n).count() as f32 / KILLS as f32;
                    let of = format!("{kind:?} {:?} {in_turn}", drop.item);
                    assert!(
                        (1. - share(0) - drop.chance).abs() < 0.03,
                        "{of} {}",
                        share(0)
                    );
                    let each = drop.chance / (drop.max - drop.min + 1) as f32;
                    for n in drop.min..=drop.max {
                        assert!((share(n as usize) - each).abs() < 0.03, "{of} {n}");
                    }
                    assert!(counts.iter().all(|c| *c <= drop.max as usize), "{of}");
                }
            }
        }
    }

    #[test]
    fn an_enemy_faces_the_way_it_walks() {
        let clear = |_: Point| true;
        let mut e = Enemy {
            at: Point(20., 0.),
            home: Point(20., 0.),
            ..Enemy::default()
        };
        for (to, facing) in [
            (Point(18., 0.), Facing::Left),
            (Point(20., 3.), Facing::Left),
            (Point(23., 0.), Facing::Right),
        ] {
            e.at = e.home;
            assert!(e.walk(to, 1., &clear));
            assert_eq!(e.facing, facing);
        }
    }

    #[test]
    fn no_step_is_long_enough_to_skip_a_collision() {
        for kind in EnemyKind::ALL {
            assert!(kind.spec().speed * STEP <= 0.15, "{kind:?}");
        }
    }

    #[test]
    fn enemies_that_cannot_be_are_noticed() {
        assert!(populated().is_sound());
        let broken: [fn(&mut Enemies); 12] = [
            |e| e.list[0].at = Point(f32::NAN, 0.),
            |e| e.list[0].home = Point(0., 99.),
            |e| e.list[0].hurt = e.list[0].kind.spec().health,
            |e| e.list[0].hurt = -1.,
            |e| e.list[1].id = e.list[0].id,
            |e| e.list[0].id = e.next_id,
            |e| e.list[0].mind = Mind::Idle { time: f32::NAN },
            |e| {
                e.list[0].mind = Mind::Stunned {
                    away: Point(1e9, 0.),
                    time: 0.1,
                }
            },
            |e| e.list[0].mind = Mind::WindUp { time: -1. },
            |e| {
                e.list[0].mind = Mind::Strike {
                    to: Point(0., f32::NAN),
                    time: 0.1,
                }
            },
            |e| e.remainder = 1e9,
            |e| e.wait = f32::INFINITY,
        ];
        for (i, spoil) in broken.iter().enumerate() {
            let mut g = populated();
            spoil(&mut g.enemies);
            assert!(!g.is_sound(), "case {i}");
        }
    }
}
