// Lets an agent look into a running game over the Bevy Remote Protocol. `./dev play <name> remote`
// starts the server, on this computer only, and `./dev ask` reads from it.
use super::*;
use crate::factory::Stock;
use bevy::reflect::TypePath;
use bevy::remote::{
    RemotePlugin,
    http::{DEFAULT_ADDR, DEFAULT_PORT, RemoteHttpPlugin},
};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

// A read-only copy of `Game` in a form the protocol can send. Positions are tiles.
#[derive(Resource, Reflect, Default)]
#[reflect(Resource)]
struct Summary {
    player: Vec2,
    holding: Option<String>,
    // One entry for each slot, such as `4 wood`.
    hotbar: Vec<Option<String>>,
    // Worn there.
    head: Option<String>,
    body: Option<String>,
    // From 0 to 100.
    hunger: f32,
    // From 0 to 10.
    hurt: f32,
    machines: Vec<MachineSummary>,
    enemies: Vec<EnemySummary>,
    paused: bool,
}

#[derive(Reflect, Default)]
struct MachineSummary {
    name: String,
    at: Vec2,
    // What waits in it and what it has made, such as `4 wood`.
    stock: Vec<String>,
    working: bool,
    ready: Vec<String>,
    // The length in tiles of its belt, and the cargo on it.
    belt: usize,
    cargo: usize,
}

#[derive(Reflect, Default)]
struct EnemySummary {
    name: String,
    at: Vec2,
    // Damage taken.
    hurt: f32,
    // What it is doing and for how long.
    mind: String,
}

pub struct RemoteInspectionPlugin {
    pub port: u16,
}

impl Default for RemoteInspectionPlugin {
    fn default() -> Self {
        if TcpListener::bind((DEFAULT_ADDR, DEFAULT_PORT)).is_err() {
            eprintln!(
                "Port {DEFAULT_PORT} is taken, so ./dev ask will not reach this game. Is another one running?"
            );
        }
        Self { port: DEFAULT_PORT }
    }
}

impl Plugin for RemoteInspectionPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Summary>()
            .init_resource::<Summary>()
            .add_plugins((
                RemotePlugin::default(),
                RemoteHttpPlugin::default().with_port(self.port),
            ))
            .add_systems(PostUpdate, summarize);
    }
}

fn summarize(session: Res<Session>, clock: Res<Time<Virtual>>, mut summary: ResMut<Summary>) {
    let g = &session.0;
    let name = |item: Item| item.name().to_string();
    let tile = |p: Point| Vec2::new(p.0, p.1);
    let slots = g.hotbar.slots.iter();
    *summary = Summary {
        player: tile(g.player),
        holding: g.hotbar.held().map(name),
        hotbar: slots
            .map(|s| s.map(|s| format!("{} {}", s.count, name(s.item))))
            .collect(),
        head: g.worn.head.map(name),
        body: g.worn.body.map(name),
        hunger: g.hunger,
        hurt: g.hurt,
        machines: g
            .factory
            .machines
            .iter()
            .map(|m| {
                let belt = g.factory.belt_at(m.id);
                let stacks = |stock: &Stock| {
                    let stacks = stock.stacks().iter();
                    stacks
                        .map(|s| format!("{} {}", s.count, name(s.item)))
                        .collect()
                };
                MachineSummary {
                    name: name(m.kind.spec().item),
                    at: tile(m.at),
                    stock: stacks(&m.stock),
                    working: m.working.is_some(),
                    ready: stacks(&m.ready),
                    belt: belt.map_or(0, |b| b.route.len()),
                    cargo: belt.map_or(0, |b| b.cargo.len()),
                }
            })
            .collect(),
        enemies: g
            .enemies
            .list
            .iter()
            .map(|e| EnemySummary {
                name: e.kind.spec().name.into(),
                at: tile(e.at),
                hurt: e.hurt,
                mind: format!("{:?}", e.mind),
            })
            .collect(),
        paused: clock.is_paused(),
    };
}

// `./dev ask` for the state of the game, or `./dev ask <method> [params]` for any other request.
pub fn ask(port: u16, words: &[&str]) -> Result<String, String> {
    let (method, params) = match *words {
        [] => (
            "world.get_resources",
            format!(r#"{{"resource":"{}"}}"#, Summary::type_path()),
        ),
        [method] => (method, "null".into()),
        [method, params] => (method, params.into()),
        _ => return Err("ask takes a method and its parameters as one JSON argument".into()),
    };
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
    let silent = |e| format!("No game answers. Start one with ./dev play <name> remote. ({e})");
    let mut stream = TcpStream::connect((DEFAULT_ADDR, port)).map_err(silent)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(silent)?;
    write!(
        stream,
        "POST / HTTP/1.1\r\nHost: {DEFAULT_ADDR}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(silent)?;
    let mut response = String::new();
    stream.read_to_string(&mut response).map_err(silent)?;
    let (_, answer) = response
        .split_once("\r\n\r\n")
        .ok_or("The game sent no answer.")?;
    match answer.contains(r#""error":{"#) {
        true => Err(answer.into()),
        false => Ok(answer.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::stage::{FRAME, Stage};
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_running_game_tells_its_state() {
        // The server takes a number, not a socket, so find one that is free now.
        let port = TcpListener::bind((DEFAULT_ADDR, 0))
            .and_then(|l| l.local_addr())
            .unwrap()
            .port();
        let scenario = Scenario::parse(
            "test",
            "empty\nfeeder -3,0\nmill 3,2\ngive wood 4\nhold wood\nload wood 30\nboar 12,0\nwear hide-vest\n",
        );
        let game = scenario.build().unwrap();
        let mut stage = Stage::with(game, false, "assets", |app| {
            app.add_plugins(RemoteInspectionPlugin { port });
        })
        .unwrap();

        // The game has to keep running while the answer is on its way.
        let client = std::thread::spawn(move || {
            let start = Instant::now();
            loop {
                let answer = ask(port, &[]);
                if answer.is_ok() || start.elapsed() > Duration::from_secs(20) {
                    return (answer, ask(port, &["no.such_method"]));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        while !client.is_finished() {
            stage.frame(FRAME, vec![]);
            std::thread::sleep(Duration::from_millis(2));
        }
        let (state, unknown) = client.join().unwrap();
        let state = state.unwrap();
        for part in [
            r#""holding":"wood""#,
            r#""hotbar":["4 wood",null"#,
            r#""body":"hide-vest""#,
            r#""at":[-3.0,0.0]"#,
            r#""name":"feeder""#,
            r#""stock":["30 wood"]"#,
            r#""at":[3.0,2.0]"#,
            r#""name":"boar""#,
        ] {
            assert!(state.contains(part), "{part} is not in {state}");
        }
        assert!(unknown.is_err());
    }
}
