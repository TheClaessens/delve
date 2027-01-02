// Plays what the game reports, and the hum of working machines.
use super::*;
use crate::catalog::{MachineKind, SourceKind};
use crate::simulation::noise;
use bevy::audio::{SpatialScale, Volume as Gain};
use bevy::input::keyboard::Key;
use bevy::settings::{ReflectSettingsGroup, SettingsGroup};
use std::collections::HashMap;

const FILES: [&str; 9] = [
    "chop", "miss", "pickup", "place", "connect", "load", "collect", "equip", "mill",
];
// A machine is at full volume within this many pixels of the worker, then falls off.
const HEARING: f32 = 3. * TILE;
const HUM: f32 = 0.35;
// Seconds to fade the hum, because cutting a loop off mid-wave clicks.
const FADE: f32 = 0.15;

// How loud the game is. Kept between runs.
#[derive(Resource, SettingsGroup, Reflect)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "sound")]
pub struct Volume {
    // From 0 to 1.
    pub level: f32,
    pub muted: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Self {
            level: 1.,
            muted: false,
        }
    }
}

impl Volume {
    fn gain(&self) -> Gain {
        Gain::Linear(if self.muted {
            0.
        } else {
            self.level.clamp(0., 1.)
        })
    }
}

// Keeps every sound loaded, so none is read from disk again for each play.
#[derive(Resource)]
struct Library(HashMap<&'static str, Handle<AudioSource>>);

#[derive(Component)]
struct Hum {
    // The id of the machine.
    machine: u32,
    // From 0 to 1 while it fades in or out.
    fade: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Volume>()
        .add_systems(Startup, load)
        .add_systems(
            Update,
            (
                mute,
                set_volume.run_if(resource_changed::<Volume>),
                play,
                hum,
            )
                .chain()
                .after(announce),
        )
        .add_observer(|add: On<Add<Worker>>, mut commands: Commands| {
            commands
                .entity(add.entity)
                .insert(SpatialListener::new(2. * TILE));
        });
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let sounds = FILES.map(|name| (name, assets.load(format!("sounds/{name}.ogg"))));
    commands.insert_resource(Library(sounds.into()));
}

// The letter and not the position, because M is elsewhere on AZERTY keyboards.
fn mute(keys: Res<ButtonInput<Key>>, mut volume: ResMut<Volume>) {
    if keys.any_just_pressed(["m", "M"].map(|m| Key::Character(m.into()))) {
        volume.muted = !volume.muted;
    }
}

// The engine applies the global volume only to sounds that have yet to start.
fn set_volume(
    volume: Res<Volume>,
    mut global: ResMut<GlobalVolume>,
    mut playing: Query<(&PlaybackSettings, &mut AudioSink)>,
) {
    global.volume = volume.gain();
    for (settings, mut sink) in &mut playing {
        sink.set_volume(settings.volume * volume.gain());
    }
}

fn play(
    mut commands: Commands,
    mut happened: MessageReader<Happened>,
    library: Res<Library>,
    time: Res<Time>,
) {
    for (i, &Happened(event)) in happened.read().enumerate() {
        let (name, loudness, pitch) = match event {
            // Stone has no sound of its own yet: a sharp click, then a knock.
            Event::Struck(SourceKind::Tree, _) => ("chop", 0.3, 1.),
            // A machine that is taken apart sounds like a rock.
            Event::Struck(SourceKind::Rock | SourceKind::BronzeRock, _) | Event::Knocked(_) => {
                ("connect", 0.3, 1.)
            }
            // A soft tug. Its loot makes the sound of a pickup when it arrives.
            Event::Struck(SourceKind::Mushroom | SourceKind::Branch | SourceKind::Pebble, _) => {
                ("load", 0.3, 1.)
            }
            Event::Broke(SourceKind::Mushroom | SourceKind::Branch | SourceKind::Pebble, _) => {
                continue;
            }
            Event::Broke(..) | Event::Dismantled(_) => ("place", 0.4, 1.),
            // A dull chop, and a low thump for the last one.
            Event::Hurt(..) => ("chop", 0.4, 0.7),
            Event::Slain(..) => ("place", 0.5, 0.75),
            // Low and loud, so that it stands out from what the player does.
            Event::Wounded(_) => ("collect", 0.7, 0.6),
            Event::Fell(_) => ("place", 0.7, 0.45),
            // The miss sound is a whoosh, so it fits every swing.
            Event::Swung(_) => ("miss", 0.4, 1.),
            Event::PickedUp(_) => ("pickup", 0.7, 1.),
            Event::Placed(_) => ("place", 0.35, 1.),
            Event::Connected(_) => ("connect", 0.2, 1.),
            // A knock of metal, which the pickup of the product follows.
            Event::Crafted(_) => ("connect", 0.35, 1.),
            Event::Spilled(_) => ("load", 0.15, 1.),
            Event::Loaded(_) => ("load", 0.3, 1.),
            Event::Collected(_) => ("collect", 0.3, 1.),
            Event::Ate => ("miss", 0.6, 1.),
            Event::Equipped => ("equip", 0.15, 1.),
            // Fuller than a change of hands, and lower again when it comes off.
            Event::Wore(_) => ("equip", 0.4, 0.8),
            Event::TookOff(_) => ("equip", 0.4, 0.6),
        };
        // A slightly different pitch each time, so chopping does not sound mechanical.
        let wobble = noise(time.elapsed().as_millis() as i32, i as i32) % 13;
        commands.spawn((
            AudioPlayer::new(library.0[name].clone()),
            PlaybackSettings::DESPAWN
                .with_volume(Gain::Linear(loudness))
                .with_speed(pitch * (0.94 + wobble as f32 * 0.01)),
        ));
    }
}

// The loop that a machine plays while it works.
fn voice(kind: MachineKind) -> Option<&'static str> {
    match kind {
        MachineKind::Mill => Some("mill"),
        MachineKind::Feeder
        | MachineKind::Stove
        | MachineKind::Furnace
        | MachineKind::Bench
        | MachineKind::Anvil => None,
    }
}

// Nearer to the worker is louder.
fn hum(
    mut commands: Commands,
    session: Res<Session>,
    library: Res<Library>,
    volume: Res<Volume>,
    time: Res<Time>,
    clock: Res<Time<Virtual>>,
    mut hums: Query<(
        Entity,
        &mut Hum,
        &mut Transform,
        Option<&mut SpatialAudioSink>,
    )>,
) {
    let factory = &session.0.factory;
    for m in factory.machines.iter().filter(|m| m.working.is_some()) {
        let machine = m.id;
        let Some(voice) = voice(m.kind) else { continue };
        if hums.iter().any(|(_, hum, ..)| hum.machine == machine) {
            continue;
        }
        let mut settings = PlaybackSettings::LOOP
            .with_volume(Gain::SILENT)
            .with_spatial(true)
            .with_spatial_scale(SpatialScale::new_2d(1. / HEARING));
        settings.paused = clock.is_paused();
        commands.spawn((
            Hum { machine, fade: 0. },
            AudioPlayer::new(library.0[voice].clone()),
            settings,
            Transform::from_translation(pos(m.at).extend(0.)),
        ));
    }
    let step = time.delta_secs() / FADE;
    for (entity, mut hum, mut t, sink) in &mut hums {
        let Some(m) = factory.get(hum.machine) else {
            commands.entity(entity).despawn();
            continue;
        };
        if m.working.is_some() {
            t.translation = pos(m.at).extend(0.);
            hum.fade = (hum.fade + step).min(1.);
        } else {
            hum.fade -= step;
            if hum.fade <= 0. {
                commands.entity(entity).despawn();
                continue;
            }
        }
        let Some(mut sink) = sink else { continue };
        sink.set_volume(Gain::Linear(HUM * hum.fade) * volume.gain());
        if clock.is_paused() {
            sink.pause();
        } else {
            sink.play();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::{AudioLoader, Decodable, Source};
    use bevy::time::TimeUpdateStrategy;
    use catalog::EnemyKind;
    use simulation::{MACHINE, test_line};
    use std::time::Duration;

    // The sound systems without an audio device, at ten frames a second.
    fn app(game: Game) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<AudioSource>()
            .init_asset_loader::<AudioLoader>()
            .init_resource::<GlobalVolume>()
            .init_resource::<ButtonInput<Key>>()
            .insert_resource(Session(game, None))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .add_message::<Happened>()
            .add_plugins(plugin)
            .add_systems(Update, announce);
        app.update();
        app
    }

    fn game(app: &mut App) -> Mut<'_, Game> {
        app.world_mut()
            .resource_mut::<Session>()
            .map_unchanged(|s| &mut s.0)
    }

    // The files of the sounds that exist, with their playback settings.
    fn sounds(app: &mut App) -> Vec<(String, PlaybackSettings)> {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &AudioPlayer, &PlaybackSettings)>();
        let mut found: Vec<_> = query.iter(world).collect();
        found.sort_by_key(|s| s.0);
        found
            .into_iter()
            .map(|(_, player, settings)| {
                let path = player.0.path().unwrap().path();
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                (name, *settings)
            })
            .collect()
    }

    #[test]
    fn every_event_makes_one_sound_of_its_own() {
        let mut app = app(simulation::kitted_game());
        let at = Point::default();
        for (event, name) in [
            (Event::Swung(at), "miss"),
            (Event::Struck(SourceKind::Tree, at), "chop"),
            (Event::Struck(SourceKind::Rock, at), "connect"),
            (Event::Broke(SourceKind::Rock, at), "place"),
            (Event::Struck(SourceKind::Mushroom, at), "load"),
            (Event::PickedUp(at), "pickup"),
            (Event::Placed(at), "place"),
            (Event::Connected(at), "connect"),
            (Event::Crafted(at), "connect"),
            (Event::Loaded(at), "load"),
            (Event::Spilled(at), "load"),
            (Event::Collected(at), "collect"),
            (Event::Equipped, "equip"),
            (Event::Wore(Item::HideCap), "equip"),
            (Event::TookOff(Item::HideCap), "equip"),
            (Event::Hurt(EnemyKind::Slime, at), "chop"),
            (Event::Slain(EnemyKind::Slime, at), "place"),
            (Event::Wounded(at), "collect"),
            (Event::Fell(at), "place"),
        ] {
            let before = sounds(&mut app).len();
            game(&mut app).events.push(event);
            app.update();
            app.update();
            let after = sounds(&mut app);
            assert_eq!(after.len(), before + 1, "{event:?}");
            assert!(after.iter().any(|s| s.0 == name), "{event:?}");
        }
        // No thump follows the tug of a harvest.
        let before = sounds(&mut app).len();
        let broke = Event::Broke(SourceKind::Mushroom, at);
        game(&mut app).events.push(broke);
        app.update();
        app.update();
        assert_eq!(sounds(&mut app).len(), before);
    }

    #[test]
    fn a_repeated_sound_varies_its_pitch_a_little() {
        let mut app = app(simulation::kitted_game());
        for _ in 0..20 {
            game(&mut app).events.push(Event::Equipped);
            app.update();
        }
        let speeds: Vec<f32> = sounds(&mut app).iter().map(|s| s.1.speed).collect();
        assert_eq!(speeds.len(), 20);
        assert!(speeds.iter().all(|s| (0.939..=1.061).contains(s)));
        assert!(speeds.iter().any(|&s| s != speeds[0]));
    }

    fn hums(app: &mut App) -> Vec<(f32, Vec3)> {
        let world = app.world_mut();
        let mut query = world.query::<(&Hum, &Transform)>();
        query
            .iter(world)
            .map(|(hum, t)| (hum.fade, t.translation))
            .collect()
    }

    #[test]
    fn the_mill_hums_only_while_it_works() {
        let mut g = test_line();
        g.hotbar.add(Item::Wood, 2);
        g.interact();
        let mut app = app(g);
        assert!(hums(&mut app).is_empty());
        let run = |app: &mut App, seconds: f32| {
            let mut most = 0;
            for _ in 0..(seconds * 10.) as u32 {
                game(app).update(0.1, Point::default());
                app.update();
                most = most.max(hums(app).len());
            }
            most
        };
        // The first log is still on the belt.
        assert_eq!(run(&mut app, 2.), 0);
        assert_eq!(run(&mut app, 3.), 1);
        assert_eq!(hums(&mut app), [(1., pos(MACHINE).extend(0.))]);
        // It stops with the log that it saws.
        run(&mut app, 10.);
        assert!(game(&mut app).mill().working.is_none());
        assert!(hums(&mut app).is_empty());
        // A mill that is taken away takes its sound with it.
        game(&mut app).factory.machines[1].stock.add(Item::Wood, 1);
        game(&mut app).factory.machines[1].start();
        assert_eq!(run(&mut app, 0.2), 1);
        assert!(game(&mut app).factory.remove(1).is_some());
        app.update();
        assert!(hums(&mut app).is_empty());
    }

    #[test]
    fn m_mutes_and_unmutes() {
        let mut app = app(simulation::kitted_game());
        app.world_mut().resource_mut::<Volume>().level = 0.5;
        let mut tap = |key: &str| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<Key>>();
            keys.reset_all();
            keys.press(Key::Character(key.into()));
            app.update();
            app.world().resource::<GlobalVolume>().volume
        };
        assert_eq!(tap("m"), Gain::Linear(0.));
        assert_eq!(tap("m"), Gain::Linear(0.5));
        // With caps lock.
        assert_eq!(tap("M"), Gain::Linear(0.));
        assert_eq!(tap("e"), Gain::Linear(0.));
    }

    // Decodes a file with the decoder that the game uses.
    fn samples(name: &str) -> (Vec<f32>, u32) {
        let path = format!("{}/assets/sounds/{name}.ogg", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(&path).unwrap().into();
        let decoder = AudioSource { bytes }.decoder();
        let rate = decoder.sample_rate().get() * u32::from(decoder.channels().get());
        (decoder.collect(), rate)
    }

    #[test]
    fn every_sound_is_short_and_the_mill_loops_without_a_click() {
        for name in FILES {
            let (samples, rate) = samples(name);
            let seconds = samples.len() as f32 / rate as f32;
            assert!(seconds > 0. && seconds <= 2.01, "{name}: {seconds} s");
        }
        let (mill, rate) = samples("mill");
        // No padding, which would leave a gap in every round.
        assert_eq!(mill.len(), 2 * rate as usize);
        let seam = (mill[0] - mill[mill.len() - 1]).abs();
        let mut steps: Vec<f32> = mill.windows(2).map(|w| (w[0] - w[1]).abs()).collect();
        steps.sort_by(f32::total_cmp);
        assert!(seam <= steps[steps.len() * 99 / 100], "{seam}");
    }
}
