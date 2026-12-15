//! Record the first observed completion of each submitted display frame.

use std::fmt::Write as _;
use std::sync::mpsc::{Receiver, Sender, channel};

use super::{AppSimError, Duration, Instant, VerifyHarness, fail};
use sim_core::SimInstant;

pub(super) struct Sample {
    pub(super) applied_frame: u32,
    pub(super) due: Instant,
    pub(super) input: Instant,
    pub(super) physics: Instant,
    pub(super) submitted: Instant,
    pub(super) display: SimInstant,
    pub(super) otw: SimInstant,
    pub(super) exposure: Option<SimInstant>,
    pub(super) sensor: Option<SimInstant>,
    pub(super) fresh: bool,
    pub(super) heading: f32,
    pub(super) bug: f32,
}

pub(super) struct Completions {
    tx: Sender<Instant>,
    rx: Receiver<Instant>,
    completed: Vec<Instant>,
}

impl Completions {
    pub(super) fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx,
            completed: Vec::new(),
        }
    }

    pub(super) fn wait_until(
        &mut self,
        h: &VerifyHarness,
        due: Instant,
        frame: u32,
    ) -> Result<(), AppSimError> {
        loop {
            h.gpu.device.poll(wgpu::PollType::Poll).map_err(fail)?;
            self.completed.extend(self.rx.try_iter());
            let now = Instant::now();
            if now >= due && frame as usize <= self.completed.len() + 1 {
                return Ok(());
            }
            if now.saturating_duration_since(due) > Duration::from_secs(10) {
                return Err(fail("display queue stalled"));
            }
            std::thread::sleep(Duration::from_micros(200));
        }
    }

    pub(super) fn record(&self, queue: &wgpu::Queue) {
        let tx = self.tx.clone();
        queue.on_submitted_work_done(move || {
            if tx.send(Instant::now()).is_err() {
                tracing::debug!("display profile stopped before GPU completion");
            }
        });
    }

    pub(super) fn finish(mut self, samples: Vec<Sample>) -> Result<String, AppSimError> {
        self.completed.extend(self.rx.try_iter());
        assert_eq!(samples.len(), self.completed.len());
        let start = samples
            .first()
            .ok_or_else(|| fail("missing observations"))?
            .due;
        let mut last = None;
        let mut previous_bug: Option<f32> = None;
        let mut pending = None;
        let mut csv = String::from(
            "frame,display_ticks,world_ticks,fresh,heading_rad,bug_rad,due_us,control_us,physics_us,submit_us,ready_us,exposure_ticks,sensor_ticks,applied_frame\n",
        );
        for (n, (sample, ready)) in samples.into_iter().zip(self.completed).enumerate() {
            let Sample {
                applied_frame,
                due,
                input,
                physics,
                submitted,
                display,
                otw,
                exposure,
                sensor,
                fresh,
                heading,
                bug,
            } = sample;
            if pending.is_some() || sensor.is_some() {
                assert_eq!(
                    sensor,
                    pending.or(exposure),
                    "incorrect sensor frame at {n}"
                );
            }
            pending = exposure.filter(|t| Some(*t) != sensor);
            let [a, b, c, d, e] = [due, input, physics, submitted, ready]
                .map(|t| t.duration_since(start).as_micros());
            assert!(last.is_none_or(|t| display > t), "stale panel at {n}");
            last = Some(display);
            if n.is_multiple_of(15)
                && let Some(old) = previous_bug
            {
                let turn = (bug - old).rem_euclid(std::f32::consts::TAU).to_degrees();
                assert!(
                    (turn - 3.0).abs() < 0.1,
                    "stale heading bug at {n}, delta {turn}"
                );
            }
            previous_bug = Some(bug);
            writeln!(
                csv,
                "{n},{},{},{},{heading:.7},{bug:.7},{a},{b},{c},{d},{e},{},{},{applied_frame}",
                display.ticks(),
                otw.ticks(),
                u8::from(fresh),
                exposure.map_or(0, SimInstant::ticks),
                sensor.map_or(0, SimInstant::ticks)
            )
            .map_err(fail)?;
        }
        Ok(csv)
    }
}
