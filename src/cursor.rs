// The system cursor shows what a left click would do where it is. The pause menu has the arrow.
use super::*;
use bevy::window::{CursorIcon, SystemCursorIcon};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, update.after(placement::pointer));
}

// The same order as the click: the bar, a held machine, a belt, the axe.
fn shape(
    game: &Game,
    items: &hud::ItemDrag,
    drag: &placement::Drag,
    world: Vec2,
) -> SystemCursorIcon {
    if items.source().is_some() || drag.laying_belt() {
        return SystemCursorIcon::Grabbing;
    }
    if items.over_bar {
        return match items.hovered().and_then(|i| game.hotbar.slots[i]) {
            Some(_) => SystemCursorIcon::Grab,
            None => SystemCursorIcon::Default,
        };
    }
    if let Some(valid) = drag.ghost_valid() {
        return if valid {
            SystemCursorIcon::Default
        } else {
            SystemCursorIcon::NotAllowed
        };
    }
    match placement::swing_aim(game, world) {
        // Only a machine that can start a belt takes the click from the axe.
        None => SystemCursorIcon::Grab,
        Some(aim) if game.hotbar.held() == Some(Item::Axe) && game.tree_at(aim).is_some() => {
            SystemCursorIcon::Crosshair
        }
        Some(_) => SystemCursorIcon::Default,
    }
}

fn update(
    mut commands: Commands,
    session: Res<Session>,
    state: Res<State<pause::GameState>>,
    items: Res<hud::ItemDrag>,
    drag: Res<placement::Drag>,
    windows: Query<(Entity, &Window, Option<&CursorIcon>)>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
) {
    let Ok((id, window, shown)) = windows.single() else {
        return;
    };
    let Ok((camera, transform)) = cameras.single() else {
        return;
    };
    let acts = window.focused && pause::playing(state);
    let world = placement::cursor_world(window, camera, transform).filter(|_| acts);
    let icon = CursorIcon::from(world.map_or(SystemCursorIcon::Default, |world| {
        shape(&session.0, &items, &drag, world)
    }));
    if shown.cloned().unwrap_or_default() != icon {
        commands.entity(id).insert(icon);
    }
}
