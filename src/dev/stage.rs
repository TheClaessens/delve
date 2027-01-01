// The complete game without a window. Time moves only when a frame is requested, so a run
// gives the same result every time and can go faster than real time.
use super::input::{Input, Pending, apply};
use super::*;
use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::input::InputSystem;
use bevy::render::{
    RenderPlugin,
    camera::RenderTarget,
    pipelined_rendering::PipelinedRenderingPlugin,
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    settings::WgpuSettings,
    view::screenshot::{Screenshot, ScreenshotCaptured},
};
use bevy::time::TimeUpdateStrategy;
use bevy::winit::WinitPlugin;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub const FRAME: Duration = Duration::from_nanos(16_666_667);

pub struct Stage {
    app: App,
    // The picture that replaces the window. Nothing is drawn without it.
    picture: Option<Handle<Image>>,
    sender: Sender<Image>,
    captured: Receiver<Image>,
}

#[derive(Component)]
struct Cursor;

fn extent(size: Vec2) -> Extent3d {
    Extent3d {
        width: size.x.round() as u32,
        height: size.y.round() as u32,
        depth_or_array_layers: 1,
    }
}

impl Stage {
    pub fn new(game: Game, draws: bool) -> Result<Self, String> {
        let mut app = App::new();
        let mut render = RenderPlugin {
            // Otherwise the first pictures miss everything that is still compiling.
            synchronous_pipeline_compilation: true,
            ..default()
        };
        if !draws {
            render.render_creation = WgpuSettings {
                backends: None,
                ..default()
            }
            .into();
        }
        app.add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(window()),
                    ..default()
                })
                .set(render)
                .disable::<WinitPlugin>()
                // Draws each frame before `update` returns.
                .disable::<PipelinedRenderingPlugin>()
                // It would wait for a run loop that does not exist here.
                .disable::<TerminalCtrlCHandlerPlugin>(),
        );
        install(&mut app, game);
        app.init_resource::<Pending>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .add_systems(PreUpdate, apply.after(InputSystem));
        while app.plugins_state() == PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
        }
        app.finish();
        app.cleanup();
        let (sender, captured) = channel();
        let mut stage = Self {
            app,
            picture: None,
            sender,
            captured,
        };
        stage.still();
        if draws {
            stage.open_picture()?;
        }
        Ok(stage)
    }

    fn open_picture(&mut self) -> Result<(), String> {
        let size = self.size();
        let world = self.app.world_mut();
        let mut image = Image::new_fill(
            extent(size),
            TextureDimension::D2,
            &[0, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT;
        let picture = world.resource_mut::<Assets<Image>>().add(image);
        let mut cameras = world.query::<&mut Camera>();
        cameras.single_mut(world).map_err(|e| e.to_string())?.target =
            RenderTarget::Image(picture.clone().into());
        self.picture = Some(picture);
        // The system cursor is not part of a picture, so draw one.
        world
            .spawn((
                Cursor,
                block(14., 14., 0x302432),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_child((block(8., 8., 0xffffff), Transform::from_xyz(0., 0., 1.)));
        let sheets = ["town.png", "factory.png"]
            .map(|name| world.resource::<AssetServer>().load::<Image>(name));
        let start = Instant::now();
        while !sheets
            .iter()
            .all(|s| self.app.world().resource::<AssetServer>().is_loaded(s))
        {
            if start.elapsed() > Duration::from_secs(20) {
                return Err("The sprite sheets did not load.".into());
            }
            self.still();
        }
        // A loaded image reaches the renderer a frame later.
        for _ in 0..3 {
            self.still();
        }
        Ok(())
    }

    pub fn game(&self) -> &Game {
        &self.app.world().resource::<Session>().0
    }

    fn window(&mut self) -> &Window {
        let world = self.app.world_mut();
        let mut windows = world.query::<&Window>();
        windows.single(world).expect("the stage has one window")
    }

    pub fn size(&mut self) -> Vec2 {
        self.window().size()
    }

    pub fn cursor(&mut self) -> Option<Vec2> {
        self.window().cursor_position()
    }

    // The cursor position that points at a tile.
    pub fn screen(&mut self, at: Point) -> Result<Vec2, String> {
        let world = self.app.world_mut();
        let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
        let (camera, t) = cameras.single(world).map_err(|e| e.to_string())?;
        camera
            .world_to_viewport(t, pos(at).extend(0.))
            .map_err(|e| e.to_string())
    }

    pub fn frame(&mut self, time: Duration, input: Vec<Input>) {
        for input in &input {
            if let (Input::Size(size), Some(picture)) = (input, &self.picture) {
                let mut images = self.app.world_mut().resource_mut::<Assets<Image>>();
                if let Some(image) = images.get_mut(picture) {
                    image.resize(extent(*size));
                }
            }
        }
        let world = self.app.world_mut();
        world.resource_mut::<Pending>().0 = input;
        world.insert_resource(TimeUpdateStrategy::ManualDuration(time));
        self.app.update();
    }

    // Draws again without letting time pass.
    fn still(&mut self) {
        self.frame(Duration::ZERO, vec![]);
    }

    fn move_cursor(&mut self) {
        let at = self.cursor();
        let world = self.app.world_mut();
        let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
        let at = cameras
            .single(world)
            .ok()
            .and_then(|(camera, t)| camera.viewport_to_world_2d(t, at?).ok());
        let pressed = world
            .resource::<ButtonInput<MouseButton>>()
            .get_pressed()
            .next()
            .is_some();
        let mut cursors = world.query_filtered::<(&mut Transform, &mut Visibility), With<Cursor>>();
        for (mut t, mut visible) in cursors.iter_mut(world) {
            *visible = match at {
                Some(at) => {
                    *t = Transform::from_translation(at.extend(900.))
                        .with_scale(Vec3::splat(if pressed { 1.5 } else { 1. }));
                    Visibility::Visible
                }
                None => Visibility::Hidden,
            };
        }
    }

    pub fn snapshot(&mut self) -> Result<Image, String> {
        let picture = self.picture.clone().ok_or("this run draws no pictures")?;
        self.move_cursor();
        let sender = self.sender.clone();
        self.app
            .world_mut()
            .spawn(Screenshot::image(picture))
            .observe(move |captured: Trigger<ScreenshotCaptured>| {
                // The stage may already be gone.
                let _ = sender.send(captured.event().0.clone());
            });
        let start = Instant::now();
        loop {
            self.still();
            if let Ok(image) = self.captured.try_recv() {
                return Ok(image);
            }
            if start.elapsed() > Duration::from_secs(20) {
                return Err("The renderer returned no picture.".into());
            }
        }
    }
}
