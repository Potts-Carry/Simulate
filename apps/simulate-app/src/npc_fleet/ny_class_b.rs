//! Built-in converging Hudson River SFRA ADS-B traffic for
//! [`sim_scenario::ScenarioProfile::NyClassBExclusion`].

/// Deterministic 4-aircraft transponder-equipped Hudson River corridor traffic script.
///
/// Uses only built-in airframes (`c172s`, `c172p`, `p38g`):
/// - `N206NY`: oncoming southbound along the NJ shore (`335–365 m MSL`)
/// - `N884HV`: crossing eastbound over Midtown (`410 m MSL`)
/// - `N512LB`: orbiting the Statue of Liberty (`290 m MSL`)
/// - `N719TE`: descending overhead along the river (`470–540 m MSL`)
pub const NY_CLASS_B_EXCLUSION_TRAFFIC_JSON: &[u8] = br#"{
  "schema_version": 1,
  "spawns": [
    {
      "id": "hudson-oncoming",
      "aircraft_id": "c172s",
      "callsign": "N206NY",
      "transponder": true,
      "mode": {
        "kind": "waypoints",
        "loop_route": true,
        "speed_kt": 105.0,
        "points": [
          { "lat_deg": 40.755, "lon_deg": -74.009, "altitude_msl_m": 365.0 },
          { "lat_deg": 40.715, "lon_deg": -74.020, "altitude_msl_m": 345.0 },
          { "lat_deg": 40.680, "lon_deg": -74.036, "altitude_msl_m": 335.0 },
          { "lat_deg": 40.640, "lon_deg": -74.048, "altitude_msl_m": 335.0 }
        ]
      }
    },
    {
      "id": "hudson-crossing",
      "aircraft_id": "c172p",
      "callsign": "N884HV",
      "transponder": true,
      "mode": {
        "kind": "waypoints",
        "loop_route": true,
        "speed_kt": 110.0,
        "points": [
          { "lat_deg": 40.728, "lon_deg": -74.058, "altitude_msl_m": 410.0 },
          { "lat_deg": 40.722, "lon_deg": -73.982, "altitude_msl_m": 410.0 }
        ]
      }
    },
    {
      "id": "liberty-orbit",
      "aircraft_id": "c172s",
      "callsign": "N512LB",
      "transponder": true,
      "mode": {
        "kind": "orbit",
        "center_lat_deg": 40.6892,
        "center_lon_deg": -74.0445,
        "altitude_msl_m": 290.0,
        "radius_m": 1100.0,
        "speed_kt": 85.0,
        "clockwise": true,
        "phase_deg": 35.0
      }
    },
    {
      "id": "hudson-overhead",
      "aircraft_id": "p38g",
      "callsign": "N719TE",
      "transponder": true,
      "mode": {
        "kind": "waypoints",
        "loop_route": true,
        "speed_kt": 120.0,
        "points": [
          { "lat_deg": 40.745, "lon_deg": -74.052, "altitude_msl_m": 470.0 },
          { "lat_deg": 40.700, "lon_deg": -74.022, "altitude_msl_m": 540.0 }
        ]
      }
    }
  ]
}"#;
