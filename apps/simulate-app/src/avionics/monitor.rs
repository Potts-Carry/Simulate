//! Resolve sensor observations and alerts even if no surface is presented.

use sim_geo::InertialTransform;
use sim_indicate::{FlightSample, MonitoredFrame, SourceMonitor, StateFeed};

use super::{AvionicsFrameInput, AvionicsRig, FeedDomain};
use crate::error::AppSimError;

impl AvionicsRig {
    /// Advances the receiver feed and its alerts, including while no display is drawn.
    pub(crate) fn observe(
        &mut self,
        input: &AvionicsFrameInput<'_>,
    ) -> Result<MonitoredFrame, AppSimError> {
        let next_domain = FeedDomain::for_profile(input.profile);
        if next_domain != self.domain {
            self.domain = next_domain;
            self.feed = StateFeed::new(next_domain.feed_config());
            self.monitor = SourceMonitor::new();
        }
        let epoch = input.guidance.source_epoch;
        if self.guidance_epoch.is_some_and(|seen| seen != epoch) {
            // The host's clock went back: the guidance lane and the source comparator both
            // refuse time that runs backwards, so they start over at the new epoch.
            self.feed.reset_guidance_clock();
            self.monitor = SourceMonitor::new();
        }
        self.guidance_epoch = Some(epoch);
        self.hud_shown = false;
        self.panels_offscreen_shown = false;
        self.direct.clear();

        let sample = build_flight_sample(self.domain, input);
        let monitored = self.monitor.step(&mut self.feed, &sample)?;
        #[cfg(test)]
        {
            self.last_heading_ref = Some(monitored.panel.heading.reference);
            let crs = monitored
                .panel
                .nav
                .course_rose_rad
                .status
                .shows_value()
                .then_some(monitored.panel.nav.course_rose_rad.value);
            self.last_heading_and_course_rad = Some((monitored.panel.heading.value_rad.value, crs));
        }
        Ok(monitored)
    }
}

fn build_flight_sample(domain: FeedDomain, input: &AvionicsFrameInput<'_>) -> FlightSample {
    let central_body = match domain {
        FeedDomain::EarthAircraft => None,
        FeedDomain::ApolloLunarModule => input.utc.map(InertialTransform::moon_at),
        FeedDomain::ApolloCommandModule => input.utc.map(InertialTransform::earth_at),
    };
    let air_data = match domain {
        FeedDomain::EarthAircraft => input.air_data,
        FeedDomain::ApolloLunarModule | FeedDomain::ApolloCommandModule => None,
    };
    let earth = domain == FeedDomain::EarthAircraft;
    FlightSample {
        timestamp: input.timestamp,
        vehicle: input.vehicle,
        cockpit: Some(input.cockpit),
        central_body,
        air_data,
        specific_force_body_m_s2: input.specific_force_frd_m_s2,
        guidance: earth.then_some(*input.guidance),
    }
}
