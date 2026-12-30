//! Status for independent panel guidance and connected boxes.
use flightdeck_link::connext::inventory::ConnectedBox;
use flightdeck_ownship::telemetry::{OwnshipState, PanelGuidance, RouteWaypoint};
use serde_json::{Value, json};

pub(super) fn inventory(boxes: &[ConnectedBox]) -> Value {
    Value::Array(boxes.iter().map(|b| json!({
        "device_type": b.device_type, "flags": b.flags, "model": b.model, "software": b.software
    })).collect())
}

fn point(wp: &RouteWaypoint) -> Value {
    json!({"ident":wp.ident,"lat":wp.latitude_deg,"lon":wp.longitude_deg,"has_coords":wp.has_coords})
}

fn distance(nm: f64) -> String {
    if nm < 10. {
        format!("{nm:.1} NM")
    } else {
        format!("{nm:.0} NM")
    }
}

pub(super) fn guidance(own: &OwnshipState) -> Value {
    match &own.route.panel_guidance {
        PanelGuidance::None => json!({"kind":"none"}),
        PanelGuidance::Leg { from, to } => json!({"kind":"leg","from":point(from),"to":point(to)}),
        PanelGuidance::DirectTo { origin, to } => {
            let mut text = format!("Direct-To {}", to.ident);
            if own.gnss_valid
                && let (Some(lat), Some(lon)) = (own.latitude_deg, own.longitude_deg)
                && let Some(nm) = to.distance_nm(lat, lon)
            {
                text.push_str(" · ");
                text.push_str(&distance(nm));
            }
            json!({"kind":"direct_to","origin":origin.as_ref().map(point),"to":point(to),"text":text})
        }
        PanelGuidance::Obs {
            fix,
            course_true_deg,
            course_mag_deg,
        } => {
            let label = if course_mag_deg.is_some() { "" } else { "T" };
            let rounded = course_mag_deg.unwrap_or(*course_true_deg).round() as u16;
            let course = if rounded == 0 { 360 } else { rounded };
            let mut text = format!("OBS {course:03}°{label} → {}", fix.ident);
            let deviation = own.obs_deviation();
            if let Some(dev) = &deviation {
                text.push_str(" · ");
                text.push_str(&distance(libm::hypot(dev.along_nm, dev.cross_nm)));
                text.push_str(if dev.from { " FROM" } else { " TO" });
            }
            json!({"kind":"obs","fix":point(fix),"course_true_deg":course_true_deg,
                "course_mag_deg":course_mag_deg,"is_from":deviation.map(|dev| dev.from),"text":text})
        }
    }
}
