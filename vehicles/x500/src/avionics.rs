//! Pixhawk 6X/6C autopilot on 4 elastomeric dampers, folding GPS mast with
//! Holybro M9N V2 puck, SiK telemetry radio + SMA dipole antenna, and RC receiver.

use glam::{Mat4, Vec3};

use crate::dimensions::{
    GPS_MAST_APEX_Z_M, GPS_MAST_Y_M, GPS_PUCK_HEIGHT_M, GPS_PUCK_RADIUS_M, TOP_PLATE_TOP_Z_M,
};
use crate::mesh::shapes::{chamfered_rect, rounded_rect};
use crate::mesh::{
    ANODIZED_BLACK, AVIONICS_LID, BRASS, CARBON, CARBON_TUBE, GUNMETAL, LED_STATUS, MeshBuilder,
    POLYMER, RUBBER, SAFETY_ORANGE, SILVER_AL, X500MeshPrim, X500PartRole, fixed,
};

/// Generates autopilot, GPS mast, telemetry radio, and receiver prims.
pub(crate) fn prims() -> Vec<X500MeshPrim> {
    let f = |p, m, mesh| fixed(p, X500PartRole::CabinExterior, m, mesh);
    vec![
        f("/X500/Avionics/Dampers", RUBBER, dampers()),
        f("/X500/Avionics/IsolatorPlate", CARBON, isolator_plate()),
        f("/X500/Avionics/PixhawkBody", GUNMETAL, pixhawk_body()),
        f("/X500/Avionics/PixhawkLid", AVIONICS_LID, pixhawk_lid()),
        f(
            "/X500/Avionics/PixhawkArrow",
            SAFETY_ORANGE,
            pixhawk_arrow(),
        ),
        f("/X500/Avionics/PixhawkStatusLed", LED_STATUS, pixhawk_led()),
        f("/X500/Avionics/GpsMount", ANODIZED_BLACK, gps_mount()),
        f("/X500/Avionics/GpsMast", CARBON_TUBE, gps_mast()),
        f("/X500/Avionics/GpsPuck", POLYMER, gps_puck()),
        f("/X500/Avionics/GpsRim", SILVER_AL, gps_rim()),
        f("/X500/Avionics/GpsNorthArrow", SAFETY_ORANGE, gps_arrow()),
        f("/X500/Avionics/TelemetryRadio", POLYMER, telemetry_radio()),
        f("/X500/Avionics/SmaConnector", BRASS, sma_connector()),
        f(
            "/X500/Avionics/TelemetryAntenna",
            RUBBER,
            telemetry_antenna(),
        ),
        f("/X500/Avionics/RcReceiver", ANODIZED_BLACK, rc_receiver()),
    ]
}

fn dampers() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let z = TOP_PLATE_TOP_Z_M + 0.004_5;
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            mesh.ellipsoid(
                Vec3::new(sx * 0.021, sy * 0.032 + 0.005, z),
                Vec3::new(0.005_2, 0.005_2, 0.004_8),
                14,
                8,
            );
        }
    }
    mesh
}

fn isolator_plate() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let profile = chamfered_rect(0.027, 0.044, 0.006);
    let mut p = MeshBuilder::new();
    p.beveled_plate(
        &profile,
        TOP_PLATE_TOP_Z_M + 0.008_5,
        TOP_PLATE_TOP_Z_M + 0.010_5,
        0.000_3,
    );
    mesh.append(p, Mat4::from_translation(Vec3::new(0.0, 0.005, 0.0)));
    mesh
}

fn pixhawk_body() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // 84 x 44 x 18 mm Pixhawk 6X/6C CNC enclosure resting on isolator plate.
    let z0 = TOP_PLATE_TOP_Z_M + 0.010_5;
    let z1 = z0 + 0.017_0;
    let profile = rounded_rect(0.022, 0.042, 0.004, 3);
    let mut body = MeshBuilder::new();
    body.beveled_plate(&profile, z0, z1, 0.001_5);
    mesh.append(body, Mat4::from_translation(Vec3::new(0.0, 0.005, 0.0)));
    // Side heat-sink chamfers / JST-GH connector bezel bumps.
    for sx in [-1.0_f32, 1.0] {
        for y in [-0.018_f32, 0.004, 0.024] {
            mesh.cuboid(
                Vec3::new(sx * 0.021_6 - 0.001_2, y - 0.006, z0 + 0.003_5),
                Vec3::new(sx * 0.021_6 + 0.001_2, y + 0.006, z0 + 0.009_5),
            );
        }
    }
    mesh
}

fn pixhawk_lid() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let z0 = TOP_PLATE_TOP_Z_M + 0.027_3;
    let profile = rounded_rect(0.017_5, 0.036_5, 0.003, 3);
    let mut lid = MeshBuilder::new();
    lid.beveled_plate(&profile, z0, z0 + 0.001_4, 0.000_4);
    mesh.append(lid, Mat4::from_translation(Vec3::new(0.0, 0.005, 0.0)));
    mesh
}

fn pixhawk_arrow() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let z = TOP_PLATE_TOP_Z_M + 0.029_1;
    // Crisp forward-orientation chevron on Pixhawk top lid.
    let head = [
        Vec3::new(-0.006_5, 0.018, z),
        Vec3::new(0.006_5, 0.018, z),
        Vec3::new(0.0, 0.031, z),
    ];
    mesh.polygon(&head, Vec3::Z);
    mesh.cuboid(
        Vec3::new(-0.002_2, 0.006, z - 0.000_5),
        Vec3::new(0.002_2, 0.018, z + 0.000_2),
    );
    mesh
}

fn pixhawk_led() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let z = TOP_PLATE_TOP_Z_M + 0.028_6;
    mesh.cuboid(
        Vec3::new(-0.005, -0.024, z - 0.000_5),
        Vec3::new(0.005, -0.018, z + 0.000_6),
    );
    mesh
}

fn gps_mount() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // Folding CNC hinge pedestal at rear center of top plate.
    mesh.tube(
        Vec3::new(0.0, GPS_MAST_Y_M, TOP_PLATE_TOP_Z_M),
        Vec3::new(0.0, GPS_MAST_Y_M, TOP_PLATE_TOP_Z_M + 0.015),
        0.009_5,
        0.007_0,
        16,
    );
    mesh.cuboid(
        Vec3::new(-0.008, GPS_MAST_Y_M - 0.008, TOP_PLATE_TOP_Z_M + 0.010),
        Vec3::new(0.008, GPS_MAST_Y_M + 0.008, TOP_PLATE_TOP_Z_M + 0.022),
    );
    mesh
}

fn gps_mast() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    mesh.tube(
        Vec3::new(0.0, GPS_MAST_Y_M, TOP_PLATE_TOP_Z_M + 0.018),
        Vec3::new(0.0, GPS_MAST_Y_M, GPS_MAST_APEX_Z_M + 0.002),
        0.002_4,
        0.002_4,
        14,
    );
    mesh
}

fn gps_puck() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let base = Vec3::new(0.0, GPS_MAST_Y_M, GPS_MAST_APEX_Z_M);
    // Sourced Holybro M9N V2 puck: 51 mm diameter x 18.5 mm height.
    mesh.tube(
        base,
        base + Vec3::Z * 0.005,
        GPS_PUCK_RADIUS_M * 0.88,
        GPS_PUCK_RADIUS_M,
        36,
    );
    mesh.tube(
        base + Vec3::Z * 0.005,
        base + Vec3::Z * (GPS_PUCK_HEIGHT_M - 0.002_5),
        GPS_PUCK_RADIUS_M,
        GPS_PUCK_RADIUS_M,
        36,
    );
    mesh.tube(
        base + Vec3::Z * (GPS_PUCK_HEIGHT_M - 0.002_5),
        base + Vec3::Z * GPS_PUCK_HEIGHT_M,
        GPS_PUCK_RADIUS_M,
        GPS_PUCK_RADIUS_M * 0.88,
        36,
    );
    mesh
}

fn gps_rim() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let z0 = GPS_MAST_APEX_Z_M + 0.006_0;
    mesh.collar(
        Vec3::new(0.0, GPS_MAST_Y_M, z0),
        Vec3::new(0.0, GPS_MAST_Y_M, z0 + 0.002_8),
        GPS_PUCK_RADIUS_M - 0.000_5,
        GPS_PUCK_RADIUS_M + 0.000_7,
        36,
    );
    mesh
}

fn gps_arrow() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let z = GPS_MAST_APEX_Z_M + GPS_PUCK_HEIGHT_M + 0.000_3;
    let pts = [
        Vec3::new(-0.007, GPS_MAST_Y_M + 0.004, z),
        Vec3::new(0.007, GPS_MAST_Y_M + 0.004, z),
        Vec3::new(0.0, GPS_MAST_Y_M + 0.017, z),
    ];
    mesh.polygon(&pts, Vec3::Z);
    mesh
}

fn telemetry_radio() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let z0 = TOP_PLATE_TOP_Z_M;
    mesh.cuboid(
        Vec3::new(-0.056, -0.032, z0),
        Vec3::new(-0.034, 0.008, z0 + 0.011),
    );
    mesh
}

fn sma_connector() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let base = Vec3::new(-0.045, -0.032, TOP_PLATE_TOP_Z_M + 0.005_5);
    mesh.tube(base, base - Vec3::Y * 0.009, 0.003_6, 0.003_6, 6);
    mesh
}

fn telemetry_antenna() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let p0 = Vec3::new(-0.045, -0.041, TOP_PLATE_TOP_Z_M + 0.005_5);
    let p1 = Vec3::new(-0.045, -0.068, TOP_PLATE_TOP_Z_M + 0.068);
    mesh.tube(p0, p0 + Vec3::new(0.0, -0.008, 0.008), 0.004_5, 0.004_2, 12);
    mesh.tube(p0 + Vec3::new(0.0, -0.008, 0.008), p1, 0.003_8, 0.002_6, 12);
    mesh
}

fn rc_receiver() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    mesh.cuboid(
        Vec3::new(0.032, -0.024, TOP_PLATE_TOP_Z_M),
        Vec3::new(0.052, 0.004, TOP_PLATE_TOP_Z_M + 0.008),
    );
    // Twin V-shaped 2.4 GHz whisker antennas clearing rear rotors.
    for sx in [-1.0_f32, 1.0] {
        let p0 = Vec3::new(0.042 + sx * 0.004, -0.024, TOP_PLATE_TOP_Z_M + 0.004);
        let p1 = p0 + Vec3::new(sx * 0.018, -0.036, 0.042);
        mesh.tube(p0, p1, 0.001_0, 0.000_7, 8);
    }
    mesh
}
