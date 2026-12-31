//! Optional diagnostics from the actual ingress path. Never enabled for live reception.
use super::{FisBDecodedEvent, FisBProductTime, FisBUplinkDecoder};

/// One wire observation, including fields discarded during normalization.
#[derive(Clone, Debug)]
pub enum Observation {
    /// Current reports or service status.
    Information(u8),
    /// APDU clock format, including unsupported formats.
    TimeFormat(u8),
    /// Parsed product and clock, including individual segments.
    Header(u16, FisBProductTime),
    /// Payload rejected or clock withheld, with product when identifiable.
    Rejected(Option<u16>, &'static str),
    /// Completed segmented file and whether it produced an event.
    Assembled(u16, u16, bool),
    /// Duplicate file header removed from a continuation.
    RepeatedHeader,
    /// Whether the location was blank after removing padding.
    Location(bool),
    /// Nine-byte graphic label.
    Label,
    /// Product 14 qualifier bytes present.
    Qualifier,
    /// Ring completed across a record boundary.
    ContinuedRing,
    /// Two matched footprints at different heights.
    AltitudePair,
    /// Encoded start and end offsets.
    Years(u8, u8),
    /// Both raw radii and alpha before validation.
    Prism(u32, u32, u32),
    /// Complete radar block for offline bin comparison.
    Radar(u16, Vec<u8>),
}

#[derive(Clone, Debug, Default)]
pub(super) struct Trace(pub(super) Option<Vec<Observation>>);
impl Trace {
    pub(super) fn push(&mut self, event: Observation) {
        if let Some(trace) = &mut self.0 {
            trace.push(event);
        }
    }
    pub(super) fn radar(&mut self, id: u16, bytes: &[u8]) {
        if self.0.is_some() {
            self.push(Observation::Radar(id, bytes.to_vec()));
        }
    }
}
impl FisBUplinkDecoder {
    /// Decode once and also return the discarded wire details for this uplink.
    pub fn inspect_uplink_at(
        &mut self,
        frame: &[u8],
        utc: i64,
    ) -> (Vec<FisBDecodedEvent>, Vec<Observation>) {
        self.trace.0 = Some(Vec::new());
        let events = self.ingest_uplink_at(frame, utc);
        (events, self.trace.0.take().unwrap_or_default())
    }
}
