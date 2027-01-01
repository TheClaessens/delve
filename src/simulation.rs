pub const EDGE: i32 = 26;
#[cfg(test)]
pub const FEEDER: Point = Point(-3., 0.);
#[cfg(test)]
pub const MACHINE: Point = Point(3., 2.);

// Both endpoints are machines. An empty route leaves the feeder disconnected.
#[derive(Clone, Debug, Default, PartialEq)]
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
const REACH: f32 = 1.65;
const REGROW: f32 = 40.;
const SPEED: f32 = 4.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point(pub f32, pub f32);

impl Point {
    // A tile-sized solid expanded by the player's foot collider.
    fn overlaps(self, tile: Self) -> bool {
        (self.0 - tile.0).abs() < 0.8 && (self.1 - tile.1).abs() < 0.8
    }

    fn distance(self, other: Self) -> f32 {
        (self.0 - other.0).hypot(self.1 - other.1)
    }
}

pub struct Tree {
    pub at: Point,
    pub cooldown: f32,
}

#[derive(Default)]
pub struct Line {
    pub route: Route,
    pub stored: u32,
    // Front log first. Distances are measured from the feeder exit in fixed ticks.
    logs: std::collections::VecDeque<usize>,
    pub ready: u32,
    pub elapsed: f32,
    running: bool,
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
    Tree(usize),
    Feeder,
    Mill,
}

#[derive(Default)]
pub struct Game {
    pub machines: [Option<Point>; 2],
    pub player: Point,
    pub trees: Vec<Tree>,
    pub wood: u32,
    pub planks: u32,
    pub line: Line,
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
        game
    }

    pub fn endpoints(&self) -> Option<[Point; 2]> {
        Some([self.machines[0]?, self.machines[1]?])
    }

    pub fn can_place(&self, slot: usize, p: Point) -> bool {
        self.allows_belt(p)
            && !self.line.route.0.contains(&p)
            && self.machines[1 - slot].is_none_or(|other| p.distance(other) >= 2.)
    }

    pub fn place(&mut self, slot: usize, p: Point) -> bool {
        if !self.can_place(slot, p) {
            return false;
        }
        self.machines[slot] = Some(p);
        self.replace_route(Route::default());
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
        p.0.fract() == 0.
            && p.1.fract() == 0.
            && !self.player.overlaps(p)
            && p.0.abs() <= EDGE as f32
            && p.1.abs() <= EDGE as f32
            && !self
                .trees
                .iter()
                .any(|tree| tree.cooldown == 0. && tree.at == p)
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
        self.replace_route(route);
        true
    }

    fn plant(&mut self, x: i32, y: i32) {
        self.trees.push(Tree {
            at: Point(x as f32, y as f32),
            cooldown: 0.,
        });
    }

    pub fn target(&self) -> Option<Target> {
        let mut best = REACH;
        let mut target = None;
        for (slot, kind) in [Target::Feeder, Target::Mill].into_iter().enumerate() {
            let Some(at) = self.machines[slot] else {
                continue;
            };
            let distance = self.player.distance(at);
            if distance <= best {
                best = distance;
                target = Some(kind);
            }
        }
        for (i, t) in self.trees.iter().enumerate() {
            if t.cooldown > 0. {
                continue;
            }
            let distance = self.player.distance(t.at);
            if distance <= best {
                best = distance;
                target = Some(Target::Tree(i));
            }
        }
        target
    }

    pub fn interact(&mut self) {
        match self.target() {
            Some(Target::Tree(i)) => {
                self.trees[i].cooldown = REGROW;
                self.wood += 1;
            }
            Some(Target::Feeder) => {
                self.line.stored += std::mem::take(&mut self.wood);
                self.line.feed();
            }
            Some(Target::Mill) => {
                self.planks += std::mem::take(&mut self.line.ready);
            }
            None => {}
        }
    }

    fn clear(&self, p: Point) -> bool {
        !self
            .machines
            .iter()
            .flatten()
            .chain(&self.line.route.0)
            .any(|&tile| p.overlaps(tile))
            && self
                .trees
                .iter()
                .all(|t| t.cooldown > 0. || p.distance(t.at) >= 0.59)
    }

    pub fn update(&mut self, dt: f32, input: Point) {
        self.line.advance(dt);
        for tree in &mut self.trees {
            if tree.cooldown > 0.
                && self.player.distance(tree.at) >= 0.59
                && !self.line.route.0.contains(&tree.at)
                && !self.machines.contains(&Some(tree.at))
            {
                tree.cooldown = (tree.cooldown - dt).max(0.);
            }
        }
        let length = input.0.hypot(input.1);
        if length == 0. {
            return;
        }
        // Substeps keep collisions solid on slow frames. Resolve axes separately to slide.
        let steps = (SPEED * dt / 0.15).ceil().max(1.);
        let scale = SPEED * dt / (steps * length);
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
    const END: usize = TICKS_PER_TILE * BELT_LEN;
    const LAST_CENTER: usize = END - TICKS_PER_TILE / 2;
    #[test]
    fn harvest_load_leave_return_collect() {
        let mut g = test_game();
        g.line = test_line();
        g.interact();
        assert_eq!(g.wood, 0);
        g.update(0.5, Point(-1., 0.));
        assert_eq!(g.target(), Some(Target::Tree(0)));
        g.interact();
        g.interact();
        assert_eq!(g.wood, 1);
        g.update(0.33, Point(-1., 0.));
        g.update(0.25, Point(0., 1.));
        assert_eq!(g.target(), Some(Target::Feeder));
        g.interact();
        assert_eq!((g.wood, g.line.logs.len()), (0, 1));
        g.update(1., Point(0., -1.));
        g.update(6., Point::default());
        g.interact();
        assert_eq!((g.line.ready, g.planks), (2, 0));
        g.player = Point(MACHINE.0, MACHINE.1 - 1.);
        g.wood = 1;
        g.interact();
        g.interact();
        assert_eq!((g.line.ready, g.planks, g.wood), (0, 2, 1));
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
            wood: 1,
            line: test_line(),
            ..test_game()
        };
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
            wood: 20,
            line: test_line(),
            ..test_game()
        };
        g.interact();
        for tick in 0..(47 * 64) {
            if tick == 640 {
                assert!(g.line.stored > 0);
                assert_eq!(g.line.logs.len(), BELT_LEN);
                for (i, &ticks) in g.line.logs.iter().enumerate() {
                    assert_eq!(ticks, LAST_CENTER - i * TICKS_PER_TILE);
                }
                g.wood = 1;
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
            wood: 12,
            ..test_game()
        };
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
    fn movement_and_limits() {
        let mut g = Game::default();
        g.update(0.1, Point(1., 1.));
        assert!((g.player.distance(Point::default()) - 0.45).abs() < 0.001);
        g.player = Point(0., 2.);
        g.update(10., Point(-1., 0.));
        assert_eq!(g.player.0, -(EDGE as f32));
    }

    #[test]
    fn tree_cannot_regrow_inside_player() {
        let mut g = test_game();
        g.update(1., Point(-1., 0.));
        assert!(g.player.0 > -1.5);
        g.interact();
        g.player = g.trees[0].at;
        g.update(REGROW, Point::default());
        assert!(g.trees[0].cooldown > 0.);
        g.player = Point::default();
        g.update(REGROW, Point::default());
        assert_eq!(g.trees[0].cooldown, 0.);
    }

    #[test]
    fn only_nearest_tree_is_harvested() {
        let mut game = Game::default();
        game.plant(-1, 1);
        game.plant(0, 1);
        game.interact();
        assert_eq!(game.wood, 1);
        assert_eq!(game.target(), Some(Target::Tree(0)));
        game.update(REGROW, Point::default());
        assert_eq!(game.target(), Some(Target::Tree(1)));
    }

    #[test]
    fn placed_machines_have_solid_footprints_and_reachable_interactions() {
        let mut game = Game::new();
        assert_eq!(game.machines, [None, None]);
        assert!(!game.place(0, game.player));
        assert!(!game.place(0, game.trees[0].at));
        assert!(!game.place(0, Point(27., 0.)));
        assert!(game.place(0, Point(0., 0.)));
        assert!(!game.place(1, Point(0., 0.)));
        assert!(game.place(1, Point(2., 0.)));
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
        assert!(!game.place(1, Point(1., 0.)));
    }

    #[test]
    fn relocation_preserves_stock_and_finishes_active_work() {
        let mut game = test_game();
        game.line.stored = 6;
        assert!(game.connect(test_line().route));
        game.update(7., Point::default());
        assert!(game.line.running);
        assert!(game.place(1, Point(4., 0.)));
        assert_eq!(game.line.route.len(), 0);
        assert_eq!(game.line.stored, 4);
        game.update(2., Point::default());
        assert_eq!(game.line.ready, 4);
        assert!(game.place(0, Point(2., 0.)));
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
