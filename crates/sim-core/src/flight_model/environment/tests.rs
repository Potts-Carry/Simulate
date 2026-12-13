use super::*;
use crate::EllipsoidSurfaceProvider;
use sim_atmosphere::VacuumAtmosphere;
use std::cell::Cell;

#[test]
fn static_water_retains_body_fixed_state_at_any_time() -> Result<(), &'static str> {
    let body = BodyEllipsoid::WGS84;
    let ocean = EllipsoidSurfaceProvider::ocean(body);
    let position = DVec3::X * 6_378_137.0;
    let utc = UtcTime::from_unix_seconds(123_456.0);
    let original = ocean.sample_water(position).ok_or("no ocean")?;
    let timed = ocean
        .sample_water_at(position, utc)
        .ok_or("no timed ocean")?;
    assert_eq!(
        original.surface_origin_world_m,
        timed.surface_origin_world_m
    );
    assert_eq!(original.outward_up_world, timed.outward_up_world);
    assert_eq!(original.fluid_density_kg_m3, timed.fluid_density_kg_m3);
    assert_eq!(original.fluid_vel_world_m_s, timed.fluid_vel_world_m_s);
    assert!(
        EllipsoidSurfaceProvider::solid(body)
            .sample_water_at(position, utc)
            .is_none()
    );
    Ok(())
}

#[derive(Default)]
struct Tide {
    last: Cell<Option<(DVec3, UtcTime)>>,
}

impl SurfaceContactProvider for Tide {
    fn sample_surface(&self, _: DVec3) -> Option<SurfaceSample> {
        None
    }

    fn sample_water(&self, _: DVec3) -> Option<WaterState> {
        None
    }

    fn sample_water_at(&self, fixed: DVec3, utc: UtcTime) -> Option<WaterState> {
        self.last.set(Some((fixed, utc)));
        EllipsoidSurfaceProvider::ocean(BodyEllipsoid::WGS84).sample_water(fixed)
    }
}

#[test]
fn water_query_forwards_step_epoch_and_each_stage_in_fixed_axes() -> Result<(), &'static str> {
    let body = BodyEllipsoid::WGS84;
    let tide = Tide::default();
    let epoch = UtcTime::from_unix_seconds(1_700_000_000.0);
    let position = DVec3::X * 6_378_137.0;
    for step in [0.0, 14.25] {
        let start = epoch.advanced_by(step);
        let env = FlightEnvironment::new(body, &body, &VacuumAtmosphere, start, &[]).over(&tide);
        for dt in [0.0, 1.0 / 480.0, 1.0 / 240.0] {
            let state = env
                .water_at(position, dt)
                .map_err(|_| "query failed")?
                .ok_or("dry")?;
            let (fixed, utc) = tide.last.get().ok_or("missing sample")?;
            assert_eq!(utc, start.advanced_by(dt));
            assert_eq!(fixed, env.turn(dt) * position);
            assert_eq!(state.fluid_vel_world_m_s, env.carried(position));
        }
    }
    Ok(())
}
