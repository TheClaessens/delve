// The complete game without a window. Time moves only when a frame is requested, so a run
// gives the same result every time and can go faster than real time.
use super::input::{Input, Pending, apply};
use super::*;
use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::asset::RenderAssetUsages;
use bevy::audio::{AudioLoader, AudioPlugin, AudioSource};
use bevy::camera::{RenderTarget, visibility::VisibilitySystems};
use bevy::gilrs::GilrsPlugin;
use bevy::input::InputSystems;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::log::{Level, LogPlugin};
use bevy::picking::PickingSystems;
use bevy::render::{
    RenderPlugin,
    pipelined_rendering::PipelinedRenderingPlugin,
    render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    settings::WgpuSettings,
    view::screenshot::{Screenshot, ScreenshotCaptured},
};
use bevy::shader::Shader;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{IsDefaultUiCamera, UiSystems};
use bevy::window::{CursorIcon, SystemCursorIcon};
use bevy::winit::WinitPlugin;
use pause::{Control, THUMB_WIDTH};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub const FRAME: Duration = Duration::from_nanos(16_666_667);

pub struct Stage {
    app: App,
    // The picture that replaces the window. Nothing is drawn without it.
    picture: Option<Handle<Image>>,
    requested: u64,
    sender: Sender<(u64, Image)>,
    captured: Receiver<(u64, Image)>,
    pictures: HashMap<u64, Image>,
}

const CURSOR: f32 = 14.;

#[derive(Component)]
struct Cursor;

fn draw_cursor(
    windows: Query<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursors: Query<(&mut UiTransform, &mut Visibility), With<Cursor>>,
) {
    let at = windows.single().ok().and_then(Window::cursor_position);
    let pressed = mouse.get_pressed().next().is_some();
    for (mut t, mut visible) in &mut cursors {
        *visible = Visibility::Hidden;
        if let Some(at) = at {
            let corner = at - CURSOR / 2.;
            t.translation = Val2::px(corner.x, corner.y);
            t.scale = Vec2::splat(if pressed { 1.5 } else { 1. });
            *visible = Visibility::Visible;
        }
    }
}

fn extent(size: Vec2) -> Extent3d {
    Extent3d {
        width: size.x.round() as u32,
        height: size.y.round() as u32,
        depth_or_array_layers: 1,
    }
}

impl Stage {
    pub fn new(game: Game, draws: bool) -> Result<Self, String> {
        Self::with(game, draws, "assets", |_| {})
    }

    // Reads the sprite sheets from `assets` and lets `more` add plugins.
    pub fn with(
        game: Game,
        draws: bool,
        assets: &str,
        more: impl FnOnce(&mut App),
    ) -> Result<Self, String> {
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
        let plugins = default_plugins()
            .set(WindowPlugin {
                primary_window: Some(window()),
                ..default()
            })
            .set(render)
            .set(AssetPlugin {
                file_path: assets.into(),
                ..default()
            })
            // Silent, without an audio device. Many runs share the computer.
            .disable::<AudioPlugin>()
            .disable::<WinitPlugin>()
            // A pad on this computer must not play along.
            .disable::<GilrsPlugin>()
            // Draws each frame before `update` returns.
            .disable::<PipelinedRenderingPlugin>()
            // It would wait for a run loop that does not exist here.
            .disable::<TerminalCtrlCHandlerPlugin>()
            // As in the windowed game.
            .disable::<PointerFocusPlugin>();
        // Only pictures can hit asset and shader problems worth reading about.
        app.add_plugins(if draws {
            plugins.set(LogPlugin {
                level: Level::WARN,
                ..default()
            })
        } else {
            plugins.disable::<LogPlugin>()
        });
        // The game still asks for its sounds, so that tests can see which.
        app.init_asset::<AudioSource>()
            .init_asset_loader::<AudioLoader>()
            .init_resource::<GlobalVolume>();
        install(&mut app, game);
        more(&mut app);
        // Recorded frames may be longer than the limit that protects a live game.
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_max_delta(Duration::from_secs(3600));
        app.init_resource::<Pending>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .add_systems(
                PreUpdate,
                apply
                    .after(InputSystems)
                    .before(gamepad::translate)
                    .before(PickingSystems::ProcessInput),
            )
            .add_systems(
                PostUpdate,
                draw_cursor
                    .before(UiSystems::Prepare)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
        while app.plugins_state() == PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
        }
        app.finish();
        app.cleanup();
        let (sender, captured) = channel();
        let mut stage = Self {
            app,
            picture: None,
            requested: 0,
            sender,
            captured,
            pictures: default(),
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
        let mut cameras = world.query_filtered::<Entity, With<RenderTarget>>();
        let camera = cameras.single(world).map_err(|e| e.to_string())?;
        // By default the hotbar would only go to a camera that draws to a window.
        world.entity_mut(camera).insert((
            RenderTarget::Image(picture.clone().into()),
            IsDefaultUiCamera,
        ));
        self.picture = Some(picture);
        // The system cursor is not part of a picture, so draw one.
        world.spawn((
            Cursor,
            Node {
                position_type: PositionType::Absolute,
                width: px(CURSOR),
                height: px(CURSOR),
                border: px(3.).all(),
                ..default()
            },
            BorderColor::all(rgb(0x302432)),
            BackgroundColor(Color::WHITE),
            GlobalZIndex(2),
            // Or it would take every click for itself.
            Pickable::IGNORE,
            Visibility::Hidden,
        ));
        let sheets = ["town.png", "factory.png"]
            .map(|name| world.resource::<AssetServer>().load::<Image>(name));
        let shader = world.resource::<AssetServer>().load::<Shader>(wind::SHADER);
        let start = Instant::now();
        while !sheets
            .iter()
            .all(|s| self.app.world().resource::<AssetServer>().is_loaded(s))
            || !self
                .app
                .world()
                .resource::<AssetServer>()
                .is_loaded(&shader)
        {
            if start.elapsed() > Duration::from_secs(20) {
                return Err("The sprite sheets or the shader did not load.".into());
            }
            self.still();
        }
        // A loaded image reaches the renderer a frame later.
        for _ in 0..3 {
            self.still();
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn app(&mut self) -> &mut App {
        &mut self.app
    }

    #[cfg(test)]
    pub fn app_ref(&self) -> &App {
        &self.app
    }

    pub fn game(&self) -> &Game {
        &self.app.world().resource::<Session>().0
    }

    pub fn world(&self) -> &World {
        self.app.world()
    }

    // The cursor position that points at a control of the pause panel. `along` is a value on
    // the slider, from 0 to 1.
    pub fn control(&mut self, control: Control, along: f32) -> Result<Vec2, String> {
        let world = self.app.world_mut();
        let mut controls = world.query::<(&Control, &ComputedNode, &UiGlobalTransform)>();
        let (_, node, at) = controls
            .iter(world)
            .find(|c| *c.0 == control)
            .ok_or("the game is not paused")?;
        let scale = node.inverse_scale_factor();
        let mut point = at.translation * scale;
        if control == Control::Volume {
            let travel = node.size().x * scale - THUMB_WIDTH;
            point.x += (along - 0.5) * travel;
        }
        Ok(point)
    }

    pub fn zoom(&self) -> f32 {
        self.app.world().resource::<zoom::Zoom>().size()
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

    // The shape of the system cursor. The window has no icon until it first changes.
    pub fn cursor_icon(&mut self) -> SystemCursorIcon {
        let world = self.app.world_mut();
        let mut icons = world.query::<&CursorIcon>();
        match icons.single(world) {
            Ok(CursorIcon::System(shape)) => *shape,
            _ => SystemCursorIcon::Default,
        }
    }

    // The cursor position that points at a hotbar slot.
    pub fn slot(&mut self, index: usize) -> Vec2 {
        let world = self.app.world_mut();
        let mut slots = world.query::<(&hud::Slot, hud::Area)>();
        let slot = slots.iter(world).find(|s| s.0.0 == index);
        hud::rect(slot.expect("the bar has every slot").1).center()
    }

    // The cursor position that points at the slot for what is worn here.
    pub fn worn_slot(&mut self, place: catalog::Place) -> Vec2 {
        let world = self.app.world_mut();
        let mut slots = world.query::<(&hud::WornSlot, hud::Area)>();
        let slot = slots.iter(world).find(|s| s.0.0 == place);
        hud::rect(slot.expect("every place has a slot").1).center()
    }

    // The cursor position that points at a recipe in the crafting panel.
    pub fn recipe(&mut self, output: Item) -> Result<Vec2, String> {
        let world = self.app.world_mut();
        let mut choices = world.query::<(&crafting::Choice, hud::Area)>();
        let choice = choices.iter(world).find(|c| c.0.0 == output);
        let choice = choice.ok_or("the panel does not list this")?;
        Ok(hud::rect(choice.1).center())
    }

    // The cursor position that points at the button beside the bar.
    pub fn craft_button(&mut self) -> Vec2 {
        let world = self.app.world_mut();
        let mut buttons = world.query_filtered::<hud::Area, With<crafting::Toggle>>();
        hud::rect(buttons.single(world).expect("the bar has its button")).center()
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
                if let Some(mut image) = images.get_mut(picture) {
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
    pub fn still(&mut self) {
        self.frame(Duration::ZERO, vec![]);
    }

    // Asks for a picture of the next frame.
    pub fn request(&mut self) -> u64 {
        let picture = self.picture.clone().expect("this run draws pictures");
        self.requested += 1;
        let (id, sender) = (self.requested, self.sender.clone());
        self.app
            .world_mut()
            .spawn(Screenshot::image(picture))
            .observe(move |captured: On<ScreenshotCaptured>| {
                // The stage may already be gone.
                let _ = sender.send((id, captured.image.clone()));
            });
        id
    }

    // Pictures arrive a few frames after their request.
    pub fn arrived(&mut self, id: u64) -> Option<Image> {
        self.pictures.extend(self.captured.try_iter());
        self.pictures.remove(&id)
    }

    pub fn snapshot(&mut self) -> Result<Image, String> {
        let id = self.request();
        let start = Instant::now();
        loop {
            self.still();
            if let Some(image) = self.arrived(id) {
                return Ok(image);
            }
            if start.elapsed() > Duration::from_secs(20) {
                return Err("The renderer returned no picture.".into());
            }
        }
    }
}

#[cfg(all(test, feature = "dev"))]
mod tests {
    use super::*;
    use std::fs;

    fn wait_for(stage: &mut Stage, wanted: impl Fn(&Image) -> bool) {
        let start = Instant::now();
        while !wanted(&stage.snapshot().unwrap()) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "the picture did not change"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    // Everything, so that a new kind of asset does not break the test.
    fn copy_all(from: &std::path::Path, to: &std::path::Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_all(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    #[test]
    fn a_saved_sprite_sheet_shows_at_once() {
        let folder = std::env::temp_dir().join(format!("delve-assets-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        // The watcher reports real paths, and the temporary folder sits behind a link.
        let folder = folder.canonicalize().unwrap();
        let original = scenario::root().join("assets");
        copy_all(&original, &folder);
        let path = folder.to_str().unwrap();
        let mut stage = Stage::with(Game::new(), true, path, |_| {}).unwrap();
        let before = stage.snapshot().unwrap();

        // Written in place: the factory art takes the place of the town art.
        fs::copy(original.join("factory.png"), folder.join("town.png")).unwrap();
        wait_for(&mut stage, |now| now.data != before.data);

        // Saved the way many editors do it, by moving a new file over the old one.
        let new = folder.join("new.png");
        fs::copy(original.join("town.png"), &new).unwrap();
        fs::rename(new, folder.join("town.png")).unwrap();
        wait_for(&mut stage, |now| now.data == before.data);
        fs::remove_dir_all(folder).unwrap();
    }
}
