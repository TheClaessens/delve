// Frame rate, frame time graph and entity count, for development. The F key in the live
// controls shows them.
use super::*;
use bevy::dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin, FrameTimeGraphConfig};

#[derive(Component)]
struct EntityCount;

pub struct PerformancePlugin;

impl Plugin for PerformancePlugin {
    fn build(&self, app: &mut App) {
        let mut config = FpsOverlayConfig {
            text_config: TextFont::from_font_size(20.),
            ..default()
        };
        show(&mut config, false);
        app.add_plugins(FpsOverlayPlugin { config })
            .add_systems(Startup, spawn)
            .add_systems(Update, count.after(live::controls));
    }
}

fn show(config: &mut FpsOverlayConfig, shown: bool) {
    config.enabled = shown;
    config.frame_time_graph_config = FrameTimeGraphConfig {
        enabled: shown,
        ..FrameTimeGraphConfig::target_fps(60.)
    };
}

pub fn toggle(config: &mut FpsOverlayConfig) {
    let shown = !config.enabled;
    show(config, shown);
}

// Without a Transform, so a restart leaves it alone.
fn spawn(mut commands: Commands) {
    commands.spawn((
        EntityCount,
        Text::default(),
        TextFont::from_font_size(20.),
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            right: px(4),
            ..default()
        },
        Visibility::Hidden,
    ));
}

fn count(
    config: Res<FpsOverlayConfig>,
    entities: Query<()>,
    mut label: Query<(&mut Text, &mut Visibility), With<EntityCount>>,
) {
    for (mut text, mut visible) in &mut label {
        if config.enabled {
            *visible = Visibility::Inherited;
            let now = format!("Entities: {}", entities.iter().len());
            if text.0 != now {
                text.0 = now;
            }
        } else {
            *visible = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::input::Input;
    use super::super::stage::{FRAME, Stage};
    use super::*;

    fn tap(stage: &mut Stage, key: KeyCode) {
        stage.frame(FRAME, vec![Input::Key(key, true)]);
        stage.frame(FRAME, vec![Input::Key(key, false)]);
    }

    fn label(stage: &mut Stage) -> (bool, String) {
        let world = stage.app().world_mut();
        let mut labels = world.query_filtered::<(&Visibility, &Text), With<EntityCount>>();
        let (visible, text) = labels.single(world).unwrap();
        (*visible != Visibility::Hidden, text.0.clone())
    }

    // The top rows of the picture, where only the overlay changes anything.
    fn top(stage: &mut Stage) -> Vec<u8> {
        let mut picture = stage.snapshot().unwrap().data.unwrap();
        picture.truncate(picture.len() / 12);
        picture
    }

    #[test]
    fn f_shows_the_numbers_and_a_restart_keeps_them() {
        let captures = std::env::temp_dir().join(format!("delve-perf-{}", std::process::id()));
        // Trees sway, which would change the picture too.
        let mut game = Game::new();
        game.sources.clear();
        let mut stage = Stage::with(game, true, "assets", |app| {
            app.add_plugins(PerformancePlugin);
            live::install(app, None, &captures);
        })
        .unwrap();
        let hidden = top(&mut stage);
        assert!(!label(&mut stage).0);

        tap(&mut stage, KeyCode::KeyF);
        for _ in 0..30 {
            stage.frame(FRAME, vec![]);
        }
        assert!(label(&mut stage).0);
        assert!(label(&mut stage).1.starts_with("Entities: "));
        assert!(top(&mut stage) != hidden);

        tap(&mut stage, KeyCode::KeyF);
        stage.frame(FRAME, vec![]);
        assert!(top(&mut stage) == hidden);
        tap(&mut stage, KeyCode::KeyF);

        tap(&mut stage, KeyCode::Backspace);
        stage.frame(FRAME, vec![]);
        assert!(label(&mut stage).0);
        tap(&mut stage, KeyCode::KeyF);
        assert!(!label(&mut stage).0);
        std::fs::remove_dir_all(captures).unwrap();
    }
}
