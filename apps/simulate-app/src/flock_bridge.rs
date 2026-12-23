//! Local two-way C2 control bridge (`--flock-bridge [host:port]` HTTP/JSON and
//! `--flock-bridge-stdio` NDJSON) connecting `Sokoly-App` to `sim-flock` 60 Hz physics and
//! on-demand 3D key-clip rendering.

mod http;
#[cfg(test)]
mod tests;

use std::io::{BufRead, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sim_flock::{
    C2Event, DEFAULT_AGENT_COUNT, DrillKind, FactionObservationSnapshot, FlockWorld, Perspective,
    SwarmControlCommand,
};
use tracing::{info, warn};

use crate::error::AppSimError;
use crate::flock_mission_clips::render_on_demand_clip;
use http::{Reply, Request, check_caller, read_request, write_reply};

const DEFAULT_BRIDGE_ADDR: &str = "127.0.0.1:17420";
const BRIDGE_DT_S: f32 = 1.0 / 60.0;
const BRIDGE_SEED: u64 = 2026_0521;
/// Most physics steps one request may ask for, ten seconds of flight.
const MAX_STEPS: u32 = 600;
/// Environment variable naming the folder key clips are written to.
const CLIP_DIR_VAR: &str = "SIMULATE_FLOCK_CLIP_DIR";

#[derive(Debug, Serialize)]
struct HealthResponse {
    ok: bool,
    engine: &'static str,
    agents: usize,
    step_index: u64,
    time_s: f32,
}

#[derive(Debug, Deserialize)]
struct CommandEnvelope {
    command: SwarmControlCommand,
    #[serde(default)]
    steps: u32,
    #[serde(default = "default_perspective")]
    perspective: Perspective,
}

#[derive(Debug, Serialize)]
struct CommandResponse {
    events: Vec<C2Event>,
    snapshot: FactionObservationSnapshot,
    #[serde(skip_serializing_if = "Option::is_none")]
    clip: Option<KeyClipResponse>,
}

#[derive(Debug, Deserialize)]
struct StepRequest {
    #[serde(default = "default_steps")]
    steps: u32,
    #[serde(default = "default_perspective")]
    perspective: Perspective,
}

/// A clip request. It cannot name a folder: clips go where the operator chose at startup.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyClipRequest {
    #[serde(default = "default_drill_id")]
    drill: String,
    #[serde(default = "default_clip_id")]
    clip_id: String,
    #[serde(default = "default_clip_duration")]
    duration_s: u32,
}

#[derive(Debug, Serialize)]
struct KeyClipResponse {
    path: String,
    bytes: u64,
    duration_s: u32,
}

const fn default_perspective() -> Perspective {
    Perspective::Blue
}

const fn default_steps() -> u32 {
    10
}

fn default_drill_id() -> String {
    DrillKind::CounterSwarmDrill.id().to_owned()
}

fn default_clip_id() -> String {
    "on_demand_key_clip".to_owned()
}

const fn default_clip_duration() -> u32 {
    8
}

/// The bridged world, the drill it is running, and where its clips go.
struct Bridge {
    world: FlockWorld,
    drill: DrillKind,
    clip_dir: PathBuf,
}

impl Bridge {
    fn new(agents: usize) -> Result<Self, AppSimError> {
        let drill = DrillKind::CounterSwarmDrill;
        let world = FlockWorld::from_drill(drill, agents, BRIDGE_SEED)
            .map_err(|err| bridge_error("building the flock world", &err))?;
        let clip_dir = std::env::var_os(CLIP_DIR_VAR).map_or_else(
            || std::env::temp_dir().join("simulate_flock_clips"),
            PathBuf::from,
        );
        Ok(Self {
            world,
            drill,
            clip_dir,
        })
    }

    fn advance(&mut self, steps: u32) {
        for _ in 0..steps.min(MAX_STEPS) {
            self.world.step(BRIDGE_DT_S);
        }
    }

    /// Runs a JSON command, either a bare [`SwarmControlCommand`] or a [`CommandEnvelope`].
    fn command(&mut self, body: &str) -> Reply {
        let envelope = match serde_json::from_str::<CommandEnvelope>(body) {
            Ok(envelope) => envelope,
            Err(envelope_err) => match serde_json::from_str::<SwarmControlCommand>(body) {
                Ok(command) => CommandEnvelope {
                    command,
                    steps: 0,
                    perspective: Perspective::Blue,
                },
                Err(err) => {
                    let wrapped = body.contains("\"command\"");
                    let err = if wrapped { envelope_err } else { err };
                    return Reply::error("400 Bad Request", &format!("invalid command: {err}"));
                }
            },
        };
        let mut clip = None;
        let mut events = Vec::new();
        if let SwarmControlCommand::RequestKeyClip {
            clip_id,
            duration_s,
        } = &envelope.command
        {
            match self.render_clip(self.drill, clip_id, *duration_s) {
                Ok(done) => clip = Some(done),
                Err(err) => return Reply::error("500 Internal Server Error", &err.to_string()),
            }
        } else {
            match self.world.apply_command(&envelope.command) {
                Ok(applied) => events = applied,
                Err(err) => return Reply::error("422 Unprocessable Content", &err.to_string()),
            }
        }
        if let SwarmControlCommand::LoadDrill { drill, .. } = &envelope.command {
            self.drill = DrillKind::from_id(drill).unwrap_or(self.drill);
        }
        self.advance(envelope.steps);
        Reply::json(&CommandResponse {
            events,
            snapshot: self.world.observe(envelope.perspective),
            clip,
        })
    }

    fn step(&mut self, body: &str) -> Reply {
        let text = if body.trim().is_empty() { "{}" } else { body };
        match serde_json::from_str::<StepRequest>(text) {
            Ok(request) => {
                self.advance(request.steps.max(1));
                Reply::json(&self.world.observe(request.perspective))
            }
            Err(err) => Reply::error("400 Bad Request", &format!("invalid step: {err}")),
        }
    }

    fn key_clip(&self, body: &str) -> Reply {
        let request: KeyClipRequest = match serde_json::from_str(body) {
            Ok(request) => request,
            Err(err) => return Reply::error("400 Bad Request", &format!("invalid clip: {err}")),
        };
        let Some(drill) = DrillKind::from_id(&request.drill) else {
            return Reply::error("400 Bad Request", "unknown drill");
        };
        match self.render_clip(drill, &request.clip_id, request.duration_s) {
            Ok(clip) => Reply::json(&clip),
            Err(err) => Reply::error("500 Internal Server Error", &err.to_string()),
        }
    }

    fn render_clip(
        &self,
        drill: DrillKind,
        clip_id: &str,
        duration_s: u32,
    ) -> Result<KeyClipResponse, AppSimError> {
        let (path, bytes) = render_on_demand_clip(&self.clip_dir, drill, clip_id, duration_s)?;
        Ok(KeyClipResponse {
            path: path.display().to_string(),
            bytes,
            duration_s: duration_s.clamp(4, 15),
        })
    }

    fn route(&mut self, request: &Request) -> Reply {
        match (request.method.as_str(), request.path.as_str()) {
            ("OPTIONS", _) => Reply {
                status: "204 No Content",
                body: String::new(),
            },
            ("GET", "/health") => Reply::json(&HealthResponse {
                ok: true,
                engine: "sim-flock",
                agents: self.world.len(),
                step_index: self.world.step_index(),
                time_s: self.world.time_s(),
            }),
            ("GET", "/snapshot") => match perspective_in(&request.query) {
                Some(perspective) => Reply::json(&self.world.observe(perspective)),
                None => Reply::error("400 Bad Request", "unknown perspective"),
            },
            ("POST", "/command") => self.command(&request.body),
            ("POST", "/step") => self.step(&request.body),
            ("POST", "/key-clip") => self.key_clip(&request.body),
            (_, "/health" | "/snapshot" | "/command" | "/step" | "/key-clip") => {
                Reply::error("405 Method Not Allowed", "wrong method for this path")
            }
            _ => Reply::error("404 Not Found", "not found"),
        }
    }

    fn serve(&mut self, stream: &mut TcpStream) -> std::io::Result<()> {
        let request = match read_request(stream) {
            Ok(request) => request,
            Err(refusal) => return write_reply(stream, &refusal, None),
        };
        if let Err(refusal) = check_caller(&request) {
            return write_reply(stream, &refusal, None);
        }
        let reply = self.route(&request);
        write_reply(stream, &reply, request.origin.as_deref())
    }
}

fn bridge_error(doing: &str, err: &dyn std::error::Error) -> AppSimError {
    AppSimError::FlockBridge {
        detail: format!("{doing}: {err}"),
    }
}

/// Runs the local HTTP/JSON two-way bridge on `bind_addr` (default `127.0.0.1:17420`).
pub fn run_http_bridge(bind_addr: Option<&str>) -> Result<(), AppSimError> {
    let addr = bind_addr.unwrap_or(DEFAULT_BRIDGE_ADDR);
    let listener = TcpListener::bind(addr)
        .map_err(|err| bridge_error(&format!("binding the flock bridge on {addr}"), &err))?;
    let mut bridge = Bridge::new(DEFAULT_AGENT_COUNT)?;
    info!(
        addr,
        agents = bridge.world.len(),
        clip_dir = %bridge.clip_dir.display(),
        "flock C2 HTTP/JSON bridge listening"
    );
    if listener.local_addr().is_ok_and(|at| !at.ip().is_loopback()) {
        warn!(
            addr,
            "the flock bridge has no login and is reachable from the network"
        );
    }
    for incoming in listener.incoming() {
        match incoming {
            Ok(mut stream) => {
                if let Err(err) = bridge.serve(&mut stream) {
                    warn!(error = %err, "flock bridge request failed");
                }
            }
            Err(err) => warn!(error = %err, "flock bridge accept error"),
        }
    }
    Ok(())
}

/// Runs a line-delimited JSON (NDJSON) two-way IPC bridge over stdin/stdout.
pub fn run_stdio_bridge() -> Result<(), AppSimError> {
    let mut bridge = Bridge::new(2_000)?;
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|err| bridge_error("reading a command line", &err))?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = bridge.command(line.trim());
        out.write_all(format!("{}\n", reply.body).as_bytes())
            .and_then(|()| out.flush())
            .map_err(|err| bridge_error("writing a reply line", &err))?;
    }
    Ok(())
}

/// The perspective a query asks for: Blue when it names none, nothing when it is unknown.
fn perspective_in(query: &str) -> Option<Perspective> {
    let named = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "perspective");
    match named.map(|(_, value)| value.to_ascii_lowercase()) {
        None => Some(Perspective::Blue),
        Some(value) => match value.as_str() {
            "blue" => Some(Perspective::Blue),
            "red" => Some(Perspective::Red),
            "ground_truth" | "truth" => Some(Perspective::GroundTruth),
            _ => None,
        },
    }
}
