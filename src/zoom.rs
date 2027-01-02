// How close the camera is to the map. It is view state, so it is not part of the game.
use super::*;
use bevy::input::gestures::PinchGesture;
use bevy::input::keyboard::Key;
use bevy::input::mouse::AccumulatedMouseScroll;

// World units in one pixel of the art.
const SOURCE: f32 = TILE / 16.;
// Logical screen pixels for one pixel of the art, from far to near.
const LEVELS: [f32; 5] = [1.5, 2., 3., 4., 5.];
const START: usize = 2;
// How fast the camera closes in on a level.
const EASE: f32 = 20.;
// A pinch that is quiet this long has ended.
const SETTLE: f32 = 0.15;

#[derive(Resource)]
pub struct Zoom {
    level: usize,
    // Logical screen pixels for one pixel of the art, right now.
    size: f32,
    // Physical pixels in a logical one.
    density: f32,
    // Wheel movement short of a level.
    scroll: f32,
    // Time left before a pinch settles.
    pinch: Option<f32>,
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            level: START,
            size: LEVELS[START],
            density: 1.,
            scroll: 0.,
            pinch: None,
        }
    }
}

impl Zoom {
    #[cfg(debug_assertions)]
    pub fn size(&self) -> f32 {
        self.size
    }

    // World units in one logical pixel, the scale of the camera's projection.
    pub fn scale(&self) -> f32 {
        SOURCE / self.size
    }

    // Moves a position onto the screen's pixel grid, so that what is on it does not shimmer.
    pub fn snap(&self, at: Vec2) -> Vec2 {
        let pixel = self.scale() / self.density;
        (at / pixel).round() * pixel
    }
}

// Each level gives a pixel of the art a whole number of physical pixels, which keeps it crisp.
fn level_size(level: usize, density: f32) -> f32 {
    (LEVELS[level] * density + 0.001).floor() / density
}

fn nearest(size: f32, density: f32) -> usize {
    let away = |level: &usize| (level_size(*level, density) / size).ln().abs();
    (0..LEVELS.len())
        .min_by(|a, b| away(a).total_cmp(&away(b)))
        .unwrap()
}

// The characters that zoom, and which way. They are read as typed, so they follow the layout.
pub const CHARACTERS: [(char, isize); 3] = [('-', -1), ('=', 1), ('+', 1)];

pub fn character(c: char) -> Key {
    Key::Character(c.encode_utf8(&mut [0; 4]).into())
}

// On some layouts `-` shares its key with a number, which then must not also reach the hotbar.
pub fn typed(keys: &ButtonInput<Key>) -> bool {
    CHARACTERS
        .iter()
        .any(|&(c, _)| keys.just_pressed(character(c)))
}

// With one of these held, the wheel zooms.
pub fn modifier(keys: &ButtonInput<KeyCode>) -> bool {
    use KeyCode::*;
    keys.any_pressed([ControlLeft, ControlRight, SuperLeft, SuperRight])
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Zoom>()
        .add_systems(Update, zoom.after(play).before(follow));
}

fn zoom(
    mut zoom: ResMut<Zoom>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut characters: ResMut<ButtonInput<Key>>,
    wheel: Res<AccumulatedMouseScroll>,
    mut pinches: MessageReader<PinchGesture>,
    windows: Query<&Window>,
    mut cameras: Query<&mut Projection, With<Camera2d>>,
) {
    let Ok(window) = windows.single() else { return };
    zoom.density = window.scale_factor();
    let mut steps = 0;
    let mut pinched = 1.;
    for &PinchGesture(amount) in pinches.read() {
        pinched *= 1. + amount;
    }
    if window.focused {
        for (c, step) in CHARACTERS {
            if characters.just_pressed(character(c)) {
                steps += step;
            }
        }
        let y = if modifier(&keys) { wheel.delta.y } else { 0. };
        if y != 0. {
            let y = hud::slots_scrolled(wheel.unit, y, cfg!(target_os = "macos"));
            if y * zoom.scroll < 0. {
                zoom.scroll = 0.;
            }
            zoom.scroll += y;
            if zoom.scroll.abs() >= 1. {
                steps += zoom.scroll.signum() as isize;
                zoom.scroll %= 1.;
            }
        } else if !modifier(&keys) {
            zoom.scroll = 0.;
        }
    } else {
        pinched = 1.;
    }
    // Shift changes what a held key types, so its release would miss the character pressed.
    let shift = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
    if keys.any_just_released(shift) {
        for (c, _) in CHARACTERS {
            characters.release(character(c));
        }
    }

    let density = zoom.density;
    if steps != 0 {
        let from = match zoom.pinch.take() {
            Some(_) => nearest(zoom.size, density),
            None => zoom.level,
        };
        zoom.level = from.saturating_add_signed(steps).min(LEVELS.len() - 1);
    }
    let dt = time.delta_secs();
    if pinched != 1. {
        // A pinch follows the fingers.
        let far = level_size(0, density);
        let near = level_size(LEVELS.len() - 1, density);
        zoom.size = (zoom.size * pinched).clamp(far, near);
        zoom.pinch = Some(SETTLE);
    } else if let Some(left) = zoom.pinch {
        zoom.pinch = Some(left - dt).filter(|&left| left > 0.);
        if zoom.pinch.is_none() {
            zoom.level = nearest(zoom.size, density);
        }
    }
    if zoom.pinch.is_none() {
        let goal = level_size(zoom.level, density);
        let left = (zoom.size / goal).powf((-EASE * dt).exp());
        // A paused game has no time to ease in.
        let jump = steps != 0 && dt == 0.;
        zoom.size = if jump || (left - 1.).abs() < 0.005 {
            goal
        } else {
            goal * left
        };
    }
    for mut projection in &mut cameras {
        if let Projection::Orthographic(view) = &mut *projection
            && view.scale != zoom.scale()
        {
            view.scale = zoom.scale();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::EDGE;

    // `enemies::in_view` cannot ask the camera, so this compares the two.
    #[test]
    fn no_enemy_appears_in_a_large_window_at_the_usual_zoom() {
        let mut app = App::new();
        app.insert_resource(Session(Game::default(), None))
            .init_resource::<Zoom>()
            .add_systems(Update, follow);
        let size = Vec2::new(1920., 1080.);
        let mut window = Window::default();
        window.resolution.set(size.x, size.y);
        app.world_mut().spawn(window);
        let camera = app.world_mut().spawn((Camera2d, Transform::default())).id();
        let tiles = || (-EDGE..=EDGE).step_by(2).map(|n| n as f32);
        let mut hidden = 0;
        for player in tiles().flat_map(|x| tiles().map(move |y| Point(x, y))) {
            app.world_mut().resource_mut::<Session>().0.player = player;
            app.update();
            let scale = app.world().resource::<Zoom>().scale();
            let at = app.world().get::<Transform>(camera).unwrap().translation;
            for enemy in tiles().flat_map(|x| tiles().map(move |y| Point(x, y))) {
                let away = (pos(enemy) - at.truncate()).abs() - size / 2. * scale;
                if !enemies::in_view(player, enemy) {
                    hidden += 1;
                    assert!(away.max_element() > TILE / 2., "{player:?} {enemy:?}");
                }
            }
        }
        assert!(hidden > 1000);
    }

    #[test]
    fn every_level_has_whole_screen_pixels_and_the_widest_shows_more() {
        for density in [1., 1.25, 1.5, 2., 3.] {
            let sizes: Vec<f32> = (0..LEVELS.len()).map(|l| level_size(l, density)).collect();
            for &size in &sizes {
                let pixels = size * density;
                assert!((pixels - pixels.round()).abs() < 0.001, "{density}: {size}");
            }
            assert!(sizes.windows(2).all(|s| s[0] < s[1]), "{sizes:?}");
            assert!(sizes[0] <= LEVELS[0]);
        }
    }

    #[test]
    fn the_camera_stops_at_the_map_and_never_hides_the_player_behind_the_bar() {
        let edge = (EDGE as f32 + 0.5) * TILE;
        let mut app = App::new();
        app.insert_resource(Session(simulation::kitted_game(), None))
            .init_resource::<Zoom>()
            .add_systems(Update, follow);
        let window = app.world_mut().spawn(Window::default()).id();
        let camera = app.world_mut().spawn((Camera2d, Transform::default())).id();
        let sizes = [
            (1152., 720.),
            (801., 501.),
            (1920., 1200.),
            (4096., hud::MIN_WINDOW.y),
        ];
        for (density, level) in [1., 2.]
            .into_iter()
            .flat_map(|d| (0..LEVELS.len()).map(move |l| (d, l)))
        {
            for (width, height) in sizes {
                let world = app.world_mut();
                let mut w = world.get_mut::<Window>(window).unwrap();
                w.resolution.set_scale_factor_override(Some(density));
                w.resolution.set(width, height);
                let mut zoom = world.resource_mut::<Zoom>();
                (zoom.density, zoom.size) = (density, level_size(level, density));
                let scale = zoom.scale();
                let half = Vec2::new(width, height) * scale / 2.;
                for x in [-26., 0., 26.] {
                    for y in [-26., 0., 26.] {
                        app.world_mut().resource_mut::<Session>().0.player = Point(x, y);
                        app.update();
                        let at = app.world().get::<Transform>(camera).unwrap().translation;
                        let context = format!("{density} {level} {width}x{height} {x},{y}: {at}");
                        // The view stays on the map, or centers a map that is smaller.
                        let slack = 1. / density * scale;
                        let side = (edge - half.x).max(0.);
                        assert!(at.x.abs() <= side + slack, "{context}");
                        assert!(at.y <= (edge - half.y).max(0.) + slack, "{context}");
                        let bar = hud::HEIGHT * scale;
                        assert!(at.y >= -(edge + bar - half.y).max(0.) - slack, "{context}");
                        // The tile under the player is on screen and above the bar.
                        let from_bottom = y * TILE - (at.y - half.y);
                        assert!(from_bottom >= bar, "{context}");
                        assert!((x * TILE - at.x).abs() < half.x, "{context}");
                    }
                }
            }
        }
    }
}
