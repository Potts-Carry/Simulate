//! Swivel, mounting cheeks and the shoe running along the black tube.

use super::{Lamp, PIVOT, Vec3};

pub(super) fn build(l: &mut Lamp) {
    mount(l);
    swivel(l);
    slide(l);
    friction(l);
}

fn mount(l: &mut Lamp) {
    let base = PIVOT + Vec3::new(-0.036, 0.005, -0.001);
    let vertical = Vec3::new(0.325, 0., 0.946).normalize();
    let across = Vec3::Y;
    let inward = across.cross(vertical);
    l.seat.casting(
        base,
        across * 0.014,
        vertical * 0.030,
        inward * 0.003,
        0.005,
    );
    for sign in [-1., 1.] {
        let screw = base + vertical * sign * 0.021;
        l.seat
            .tube(screw, screw + inward * 0.0035, 0.0053, 0.0053, 24);
        l.seat
            .screw(screw + inward * 0.0035, inward, 0.0039, sign * 1.88);
    }
    let axis = (PIVOT - base).normalize();
    l.seat.revolve(
        PIVOT,
        axis,
        &[
            [-0.037, 0.],
            [-0.037, 0.011],
            [-0.032, 0.012],
            [-0.029, 0.010],
            [-0.026, 0.008],
            [-0.014, 0.007],
            [-0.012, 0.0092],
            [-0.0079, 0.009],
            [-0.0068, 0.007],
            [-0.0058, 0.006],
            [-0.0061, 0.0048],
            [-0.008, 0.0035],
            [-0.0088, 0.],
        ],
        36,
    );
    l.rim.ellipsoid(PIVOT, Vec3::splat(0.0083), 32, 18);
}

fn swivel(l: &mut Lamp) {
    let toward = (l.at(58., 6., -27.) - PIVOT).normalize();
    let cross = toward.cross(l.axis).normalize();
    let height = cross.cross(toward);
    l.rim.casting(
        PIVOT + toward * 0.011,
        toward * 0.006,
        height * 0.005,
        cross * 0.0036,
        0.0031,
    );
    let joint = l.at(58., 6., -27.);
    for side in [-1., 1.] {
        let cheek = joint + cross * side * 0.0048;
        l.joint.casting(
            cheek + toward * 0.004,
            toward * 0.011,
            height * 0.007,
            cross * 0.00125,
            0.006,
        );
        l.rim.screw(
            cheek + cross * side * 0.00125,
            cross * side,
            0.0043,
            0.17 * side,
        );
    }
    l.joint.tube(
        joint - cross * 0.006,
        joint + cross * 0.006,
        0.0026,
        0.0026,
        20,
    );
    let out = (l.face * 0.47 - l.right).normalize();
    let contact = l.at(42., 0., 0.) + out * 0.020;
    let web = l.axis.cross(out);
    l.joint
        .casting(contact, l.axis * 0.022, web * 0.007, out * 0.003, 0.0067);
    let root = joint.midpoint(contact);
    l.joint.casting(
        root,
        (joint - contact) * 0.5,
        web * 0.004,
        out * 0.0025,
        0.0036,
    );
    l.rim
        .screw(contact + l.axis * 0.003 + out * 0.0029, out, 0.0048, 1.31);
}

fn slide(l: &mut Lamp) {
    let f = l.face;
    let p = l.at(41., 19.05, 0.);
    l.joint
        .casting(p, l.axis * 0.020, l.right * 0.0045, f * 0.0011, 0.0044);
    let centre = p + f * 0.0013;
    l.tube.casting(
        centre,
        l.axis * 0.0185,
        l.right * 0.0034,
        f * 0.00057,
        0.0030,
    );
    for side in [-1., 1.] {
        let a = centre + l.right * side * 0.0037;
        l.rim
            .tube(a - l.axis * 0.015, a + l.axis * 0.015, 0.00043, 0.00043, 6);
    }
    let pin = l.at(55., 20.65, 0.);
    l.rim.tube(pin, pin + f * 0.0013, 0.0052, 0.0052, 26);
    l.joint.fluted(pin + f * 0.0011, f, 0.0046, 0.0036, 24);
    l.rim.screw(pin + f * 0.0046, f, 0.0038, 1.35);
}

fn friction(l: &mut Lamp) {
    let outward = (l.face * 0.59 - l.right).normalize();
    let contact = l.at(26., 0., 0.) + outward * 0.021;
    l.joint.tube(
        contact - outward * 0.002,
        contact + outward * 0.004,
        0.0077,
        0.0077,
        26,
    );
    l.rim
        .fluted(contact + outward * 0.003, outward, 0.0107, 0.0047, 40);
    l.rim.revolve(
        contact,
        outward,
        &[
            [0.0075, 0.],
            [0.0075, 0.0086],
            [0.0083, 0.0081],
            [0.0083, 0.0073],
            [0.0092, 0.0066],
            [0.0094, 0.],
        ],
        34,
    );
    l.joint
        .screw(contact + outward * 0.0094, outward, 0.0036, 0.86);
    let hub = l.at(39., 0., 18.);
    l.joint
        .tube(hub, hub + l.right * 0.0035, 0.0048, 0.0056, 24);
    l.tube
        .fluted(hub + l.right * 0.0032, l.right, 0.008, 0.0036, 34);
    l.joint.screw(hub + l.right * 0.0068, l.right, 0.0026, 0.32);
}
