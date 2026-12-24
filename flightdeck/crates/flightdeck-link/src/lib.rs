//! The sky over a planetary body, Connext & GDL-90 codecs, panel bridges, and
//! `world-surveillance` multi-source traffic deduplication.

pub mod airmass;
pub mod cockpit_feed;
pub mod connext;
pub mod fisb;
pub mod gdl90;
pub mod internet_adsb;
pub mod panel_bridge;
pub mod panel_discovery;
pub mod sky;
pub mod traffic;
pub mod xplane_udp;

pub use airmass::{AirmassCoordinator, AirmassSummary};
pub use cockpit_feed::{
    COCKPIT_FEED_KEY_LEN, CockpitFeedError, CockpitFrameHeader, CockpitMsgType,
    CockpitStatePayload, DecodedCockpitFrame, MAX_TRAFFIC_BATCH_TARGETS, ReplayTracker,
    STATE_FRAME_LEN, TRAFFIC_BATCH_MAX_FRAME_LEN, TrafficBatchEntry, TrafficBatchPayload,
    decode_frame, derive_cockpit_feed_key, encode_state_frame, encode_traffic_batch_frame,
    uid_hash_hex,
};

pub use connext::{ConnextBatch, ConnextEvent, ConnextIngestor};
pub use fisb::{FisBDecodedEvent, FisBProductTime, FisBUplinkDecoder};
pub use gdl90::{Gdl90AhrsReport, Gdl90Decoder, Gdl90Message, Gdl90ParticipantReport};
pub use internet_adsb::{INTERNET_ADSB_SOURCE_ID, parse_internet_adsb_observations};
pub use sky::{STAR_PACKED_STRIDE_F32, SkyEvaluator, SkySnapshot};
pub use traffic::{
    OwnshipFlightPhase, RunwayEnvelope, SOURCE_MASK_GDL90, SOURCE_MASK_INTERNET, SOURCE_MASK_PANEL,
    SOURCE_MASK_REPLAY_SIM, SurveillanceSourceCounts, TrafficContext, TrafficCoordinator,
    TrafficDisplayTarget, TrafficDisplayTier, TrafficFilterMode, TrafficThreat,
};
pub use xplane_udp::XPLANE_FOREFLIGHT_UDP_PORT;
