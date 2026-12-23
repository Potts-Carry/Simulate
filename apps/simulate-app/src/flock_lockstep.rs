//! Per-frame deterministic lockstep NDJSON writer paired 1:1 with rendered
//! 10,000-agent 4× MSAA mission clip frames.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use serde::Serialize;
use sim_flock::{FactionObservationSnapshot, FlockWorld, Perspective};

use crate::error::AppSimError;

/// One video frame's exact `FlockWorld` state observed across all three perspectives.
#[derive(Debug, Serialize)]
struct LockstepFrameRecord {
    frame_idx: u32,
    clip_time_s: f32,
    blue: FactionObservationSnapshot,
    red: FactionObservationSnapshot,
    ground_truth: FactionObservationSnapshot,
}

/// Streams per-frame lockstep telemetry records to an NDJSON file.
pub struct LockstepWriter {
    writer: BufWriter<File>,
}

impl LockstepWriter {
    /// Creates a new NDJSON lockstep telemetry file at `path`.
    pub fn create(path: &Path) -> Result<Self, AppSimError> {
        let file = File::create(path).map_err(|err| AppSimError::Screenshot {
            detail: format!("create lockstep ndjson {}: {err}", path.display()),
        })?;
        Ok(Self {
            writer: BufWriter::new(file),
        })
    }

    /// Writes the exact `Blue`, `Red`, and `GroundTruth` snapshots for `frame_idx`.
    pub fn record_frame(
        &mut self,
        frame_idx: u32,
        clip_time_s: f32,
        world: &FlockWorld,
    ) -> Result<(), AppSimError> {
        let record = LockstepFrameRecord {
            frame_idx,
            clip_time_s,
            blue: world.observe(Perspective::Blue),
            red: world.observe(Perspective::Red),
            ground_truth: world.observe(Perspective::GroundTruth),
        };
        serde_json::to_writer(&mut self.writer, &record).map_err(|err| {
            AppSimError::Screenshot {
                detail: format!("serialize lockstep frame {frame_idx}: {err}"),
            }
        })?;
        self.writer
            .write_all(b"\n")
            .map_err(|err| AppSimError::Screenshot {
                detail: format!("write lockstep newline {frame_idx}: {err}"),
            })
    }

    /// Flushes all buffered lockstep frames to disk.
    pub fn finish(mut self) -> Result<(), AppSimError> {
        self.writer.flush().map_err(|err| AppSimError::Screenshot {
            detail: format!("flush lockstep ndjson: {err}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::LockstepWriter;
    use sim_flock::{DrillKind, FlockWorld};

    #[test]
    fn every_frame_is_one_line_with_all_three_views() {
        let path = std::env::temp_dir().join(format!("lockstep-{}.ndjson", std::process::id()));
        let mut world = FlockWorld::from_drill(DrillKind::CounterSwarmDrill, 100, 3).unwrap();
        let mut writer = LockstepWriter::create(&path).unwrap();
        for frame in 0..3_u32 {
            writer.record_frame(frame, 0.1, &world).unwrap();
            world.step(1.0 / 60.0);
        }
        writer.finish().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let frames: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(frames.len(), 3);
        for (i, frame) in frames.iter().enumerate() {
            assert_eq!(frame["frame_idx"], i);
            assert_eq!(frame["ground_truth"]["step_index"], i);
            assert_eq!(frame["red"]["perspective"], "red");
        }
    }
}
