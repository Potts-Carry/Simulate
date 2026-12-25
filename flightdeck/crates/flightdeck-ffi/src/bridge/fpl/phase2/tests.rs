use super::super::test_records::{filed, json_arg, take_json};
use super::flightdeck_fpl_build_briefing_payload_json;
use serde_json::{Value, json};

fn briefing_for(route: &str) -> Value {
    let mut plan = filed().plan;
    plan.route_raw = route.to_owned();
    let request = json_arg(&json!({
        "kind": "route",
        "plan": plan,
        "corridor_width_nm": 25,
        "not_a_briefing": false,
        "web_user_name": "",
        "include_ngb_type": true,
        "now_unix": 1_798_034_400,
    }));
    // SAFETY: The request is a C string.
    take_json(unsafe { flightdeck_fpl_build_briefing_payload_json(request.as_ptr()) })
}

#[test]
fn a_briefing_is_for_the_written_route_or_refused() {
    assert_eq!(briefing_for("ENO V29 DQO")["route"], "ENO V29 DQO");
    assert_eq!(briefing_for("")["route"], "DCT");
    let refused = briefing_for("ENO V29 SOMEWHERE!");
    assert_eq!(refused["error"]["code"], "InvalidRoute");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("SOMEWHERE!")
    );
}
