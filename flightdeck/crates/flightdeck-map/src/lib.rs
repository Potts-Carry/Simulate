//! Aeronautical navigation symbology, SDF sprites, runway GeoJSON/markings, 3D airspace
//! extrusion, terrain overlays, AIRAC cycle arithmetic, the choice between the packs of a
//! cycle and of what to keep offline, route text, and map-hold route editing.

pub mod airac;
pub mod airspace;
pub mod cifp;
pub mod coords;
pub mod cross_bearing;
pub mod flight_plan;
pub mod georef;
pub mod map_buttons;
pub mod map_framing;
pub mod map_ground;
pub mod navdata;
pub mod offline;
pub mod pack_edition;
pub mod published_navdata;
pub mod rfc3339;
pub mod route_editor;
pub mod route_reading;
pub mod style;
pub mod terrain;
mod tile_archive;
pub mod tot;

pub use airac::{Chart56DayCycle, airac_code_at_unix, chart_56day_cycle_at_unix};
pub use georef::{
    solve_apd_from_graticule, solve_apd_from_thresholds, solve_apd_from_vector_runways,
    solve_geopdf_viewport, wgs84_meters_per_degree,
};

pub use airspace::{
    AirspaceAlert, AirspaceAlertLevel, AirspaceClassStyle, AirspaceCoordinator,
    AirspaceRenderVolume,
};
pub use coords::{
    CoordinateFormat, CoordinateOption, format_coordinate, format_coordinate_options,
};
pub use cross_bearing::{
    BearingReference, CrossBearingError, CrossBearingLeg, CrossBearingRequest,
    LEG_LENGTH_PRESETS_NM, cross_bearing_leg,
};
pub use map_buttons::{
    LEAST_LEAN_DEG, LeanButton, MapAttitude, MapButtons, MapFollow, lean_after_tap_deg, map_buttons,
};
pub use map_framing::{LegFraming, MapPose, MapView, PlacesFraming, frame_leg, frame_places};
pub use map_ground::{ControlsTone, MapGround, controls_tone};
pub use navdata::{
    DisplayMetrics, MapSymbologyScale, NavdataCycleWindow, NavdataStore, RenderedAeroSprite,
    compute_map_symbology_scale, render_aero_sprite_rgba,
};
pub use pack_edition::{InstalledPack, ListedPack, PackChoice, choose_pack};
pub use route_editor::{
    OptimalInsertDisposition, RouteLegHit, format_coordinate_ident, nearest_route_leg_hit,
    optimal_insertion_index, sanitize_route_ident,
};
pub use style::{
    AirspaceLayersConfig, StyleSourceSpec, XrEarthStyleConfig, build_airspace_layers,
    build_airspace_layers_json, build_xr_earth_style_json,
};
pub use terrain::{RunwayOverlay3D, TerrainMesh};
pub use tot::{TotCrossing, TotGuidance, TotInput, TotPhase, TotSolution, solve_tot};
