use super::{AIR, Test, Track, encode_data_record, json};
#[test]
fn guidance_never_identifies_a_fix_or_course() -> Test {
    let mut r = Track::depart();
    for _ in 0..2 {
        r.row("app_state",&json!({"flight_phase":AIR,"guidance":"OBS 051°M → N51","hold":"N51","course_true_deg":243.987}).to_string());
        r.wire(&encode_data_record(
            12,
            2,
            80,
            4096,
            b"FPN/RP:F:N51,N40350W074442:H:N51,000,AA0000,000,R,000,0244,10,0",
        ));
        r.wire(&encode_data_record(
            12,
            16,
            80,
            4096,
            b"FPN/RP:ON:N33549W081012..N51,N40350W074442",
        ));
        r.land();
    }
    r.run(&[0., 60.], None)
}
