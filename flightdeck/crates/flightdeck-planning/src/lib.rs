//! Preflight planning without I/O: the caller fetches bytes, this crate turns them into answers.
//!
//! - [`grib2`] decodes the model grids NOAA publishes.
//! - [`aloft`] answers wind, temperature and freezing level at a point, altitude and time.
//! - [`navlog`] flies the route through that air: headings, groundspeed, time, fuel and reserves.
//! - [`terminal`] reads METARs and evaluates TAFs at the time of arrival.
//! - [`advisories`] places SIGMETs, G-AIRMETs and pilot reports along the path.
//! - [`barbs`] draws the wind forecast as map geometry.
//! - [`daylight`] gives sunset and civil twilight, which decide the VFR fuel reserve.
//! - [`outlook`] joins a field to the reports and forecasts that speak for it.
//! - [`corridor`] lays lines beside the path, so that everything is looked up over a width.
//! - [`airspace`] and [`silhouette`] turn what was found there into shapes seen from the side.
//! - [`profile`] samples the air along the flown path for the vertical profile.
//! - [`assessment`] lists what the pilot has to look at before going.
//! - [`desk`] holds the received data and evaluates a whole plan at once.
//! - [`sources`] names every weather request, from the relay or straight from the government host.
//!
//! Missing data is always reported as missing. No wind forecast is never calm air, and an
//! unavailable report is never good weather.

pub mod advisories;
pub mod airspace;
pub mod aloft;
pub mod assessment;
mod awc;
pub mod barbs;
mod civil_time;
pub mod corridor;
pub mod cruising;
pub mod daylight;
pub mod desk;
pub mod error;
pub mod grib2;
pub mod navlog;
pub mod outlook;
mod plain_words;
pub mod profile;
pub mod silhouette;
pub mod sources;
pub mod terminal;
