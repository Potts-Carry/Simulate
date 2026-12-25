//! Where the time of the scene's frames goes, for finding what makes one slow.

use std::time::Duration;

use maplibre::render::frame_trace::Clock;

/// One measured part of a frame of the scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneSpan {
    /// The number of the frame, counted by the map.
    pub frame: u64,
    /// What ran: a stage of the map's schedule, or `map` for its main pass.
    pub name: String,
    /// Whether the graphics card did it. Encoding its commands is the processor's work.
    pub on_gpu: bool,
    /// How long it took.
    pub duration: Duration,
}

impl super::TruthSceneMap {
    /// Starts to record where the time of each frame goes, for the last `frames` of them.
    /// Recording waits for nothing. The main pass is timed on some frames only, and only by
    /// a device with timestamp queries.
    pub fn record_frame_spans(&mut self, frames: usize) {
        self.map.enable_frame_trace(frames);
    }

    /// Stops recording and returns what was recorded, oldest frame first. It is empty if
    /// nothing was being recorded.
    pub fn take_frame_spans(&mut self) -> Vec<SceneSpan> {
        let recorded = self
            .map
            .frame_trace_mut()
            .map(|trace| trace.export().frames)
            .unwrap_or_default();
        self.map.disable_frame_trace();
        recorded
            .into_iter()
            .flat_map(|record| {
                let frame = record.frame;
                record.spans.into_iter().map(move |span| SceneSpan {
                    frame,
                    name: span.name,
                    on_gpu: span.clock == Clock::Gpu,
                    duration: span.duration,
                })
            })
            .collect()
    }
}
