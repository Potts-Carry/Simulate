use super::super::fisb::{circle, notice};
use super::{Flight, Path, Recorder, Test, encode_data_record, encode_traffic_record, fs, json};
use flightdeck_link::fisb::dlac::encode_dlac_text;

pub(crate) fn packet(id: u16, segment: u8, bytes: &[u8], future: bool) -> Vec<u8> {
    let mut apdu = vec![
        (id >> 6) as u8,
        ((id & 63) << 2) as u8,
        if future { 52 } else { 48 },
        0,
    ];
    if segment > 0 {
        if let Some(b) = apdu.get_mut(1) {
            *b |= 2;
        }
        // Four pad bits, file 1, two pieces, one-based index.
        apdu.extend([4, 4, segment]);
    }
    apdu.extend(bytes);
    let mut frame = vec![
        0,
        0,
        0,
        0,
        0,
        1,
        32,
        0,
        (apdu.len() / 2) as u8,
        (apdu.len() % 2 * 128) as u8,
    ];
    frame.extend(apdu);
    frame.resize(432, 0);
    frame
}
pub(crate) fn twgo(text: &str) -> Vec<u8> {
    let mut file = notice(1, "   ", text);
    if !text.starts_with("NOTAM-")
        && let Some(year) = file.get_mut(10)
    {
        *year = 26 << 3 | 4;
    }
    file
}
fn station(frame: &mut [u8], bad: bool) {
    let lat = if bad {
        0
    } else {
        ((40. + 350. / 600.) * 16777216. / 360.) as u64
    };
    let lon = if bad {
        0
    } else {
        ((360. - 74. - 442. / 600.) * 16777216. / 360.) as u64
    };
    let packed = (lat << 25) | (lon << 1) | 1;
    for (a, b) in frame
        .iter_mut()
        .zip(packed.to_be_bytes().into_iter().skip(2))
    {
        *a = b;
    }
}
fn notices(bad: bool) -> [Vec<u8>; 3] {
    [
        packet(
            8,
            0,
            &twgo(if bad {
                "NOTAM-TFR AMENDMENT"
            } else {
                "NOTAM-TFR ACTIVE"
            }),
            bad,
        ),
        packet(8, 0, &notice(1, "ABC", "NOTAM-D LOCAL"), bad),
        packet(8, 0, &notice(1, "   ", ""), bad),
    ]
}

pub(super) fn weather(r: &mut Recorder<'_>, bad: bool) {
    let text = encode_dlac_text(if bad {
        "METAR KJFK 011200Z BKN010\x1e"
    } else {
        "METAR KJFK 011200Z CLR\x1e"
    });
    let (a, b) = text.split_at(text.len() / 2);
    let mut frames = vec![packet(413, 2, b, bad)];
    if bad {
        frames.push(packet(413, 2, b"conflict", bad));
    }
    frames.extend([
        packet(413, 1, a, bad),
        packet(413, 0, &text, bad),
        packet(
            11,
            0,
            &twgo(if bad { "AIRMET ICE" } else { "AIRMET TURB" }),
            bad,
        ),
        packet(12, 0, &twgo("SIGMET CNL"), bad),
        packet(
            63,
            0,
            if bad {
                &[128, 0, 5, 249, 249]
            } else {
                &[128, 0, 5, 249, 249, 249, 249]
            },
            bad,
        ),
    ]);
    frames.extend(notices(bad));
    if r.case == Flight::Unidentified {
        frames = (2000..2004)
            .map(|id| packet(id, 0, b"unknown", false))
            .collect();
    }
    if r.real || r.case == Flight::Old || bad {
        // Date/time format 2, December 30 at noon, or January 1 at 13 UTC.
        let mut dated = packet(11, 0, &twgo("AIRMET TURB"), false);
        let header = if bad {
            [0, 45, 8, 90, 0]
        } else {
            [0, 45, 103, 152, 0]
        };
        dated.splice(10..14, header);
        dated.truncate(432);
        if let Some([a, b]) = dated.get_mut(8..10) {
            let n = usize::from(*a) * 2 + usize::from(*b >> 7) + 1;
            *a = (n / 2) as u8;
            *b = ((n % 2) * 128) as u8;
        }
        frames.push(dated);
        frames.push(packet(8, 0, &twgo("NOTAM-TFR ACTIVE"), true)); // 13 UTC, no date
    }
    let mut empty = vec![0; 432];
    if let Some(header) = empty.get_mut(6..10) {
        header.copy_from_slice(&[32, 0, if bad { 255 } else { 0 }, 0]);
    }
    frames.push(empty);
    for mut frame in frames {
        station(&mut frame, bad);
        let mut data = vec![1];
        data.extend(frame);
        let (first, second) = data.split_at(220);
        r.wire(&encode_data_record(4, 16, 48, 0, first));
        r.wire(&encode_data_record(8, 16, 48, 0, second));
    }
}
pub(super) fn traffic(r: &mut Recorder<'_>, bad: bool) {
    let raw = encode_traffic_record(
        0xabcdef,
        Some("N000XX"),
        40. + 350. / 600.,
        -74. - 442. / 600.,
        2000,
        &[],
    );
    let mut body = raw.get(8..).unwrap_or_default().to_vec();
    let mut target = vec![0];
    let slot = (r.ms / 1000) % 3;
    target.extend(synthetic(slot).to_le_bytes().into_iter().take(3));
    target.extend(body.get(5..11).unwrap_or_default());
    target.extend([140, 128, 0, 0, 0, 0, 0, 0]);
    target.extend(b"N000XX");
    target.resize(31, 0);
    if bad && let Some(byte) = target.first_mut() {
        *byte = 16;
    }
    body.extend(target);
    r.data(0x3002, &body);
}
pub(super) fn references(dir: &Path, case: Flight) -> Test {
    for (file, mut row) in [
        ("variation", json!({"station":"N51","east":-10.1})),
        (
            "aircraft",
            json!({"pressurized":matches!(case,Flight::Outside|Flight::Pressurized)}),
        ),
        (
            "metar",
            json!({"station":"KJFK","issue":"011200Z","text":"CLR","lat":40.+350./600.+0.117,"lon":-74.-442./600.+0.123,"qnh_hpa":1013.25,"elevation_ft":0}),
        ),
        ("tfr", json!({"id":"fisb-8-06-1","text":"NOTAM-TFR ACTIVE"})),
        (
            "advisories",
            json!({"id":"fisb-11-26-1","text":"AIRMET TURB"}),
        ),
        ("radar", json!({"product":63,"block":5,"bins":vec![1;128]})),
        (
            "adsb",
            json!({"address":"ABCDEF","own":"ABCDEF","relative_ft":500,"own_ft":2000,"alert":false,"lat":40.+350./600.,"lon":-74.-442./600.}),
        ),
    ] {
        row.as_object_mut()
            .ok_or("object")?
            .insert("from".into(), json!("2026-01-01T11:59:00Z"));
        row.as_object_mut()
            .ok_or("object")?
            .insert("until".into(), json!("2026-01-01T13:00:00Z"));
        let rows = archive(file, row);
        fs::write(dir.join(format!("{file}.json")), json!(rows).to_string())?;
    }
    Ok(())
}

pub(super) fn incomplete(r: &mut Recorder<'_>) {
    let mut frame = packet(413, 1, b"partial", false);
    station(&mut frame, false);
    let mut data = vec![1];
    data.extend(frame);
    r.data(0x3010, &data);
}

fn synthetic(slot: u64) -> u32 {
    0xabcdef ^ (1 << slot)
}

fn archive(file: &str, row: serde_json::Value) -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    let extra = |fields: serde_json::Value| {
        let mut v = row.clone();
        if let (Some(map), Some(fields)) = (v.as_object_mut(), fields.as_object()) {
            map.extend(fields.clone());
        }
        v
    };
    match file {
        "adsb" => {
            return (0..3)
                .map(|i| extra(json!({"address":format!("{:06X}",synthetic(i))})))
                .collect();
        }
        "radar" => {
            for block in 6..=11 {
                rows.push(extra(json!({"block":block})));
            }
        }
        "metar" => {
            for issue in ["011150Z", "011155Z", "011158Z"] {
                rows.push(
                    json!({"station":"KJFK","issue":issue,"text":" CLR  A2992 =",
                "from":"2026-01-01T11:00:00Z","until":"2026-01-01T13:00:00Z"}),
                );
            }
        }
        "tfr" => {
            rows.push(extra(
                json!({"id":"fisb-8-06-2","cancelled":false,"base_ft":1000,"top_ft":4000,
            "radius_nm":30.0,"start_utc_s":1767225600_i64,"end_utc_s":1803902400_i64}),
            ));
            rows.push(extra(json!({"id":"fisb-8-06-3","cancelled":true})));
        }
        "advisories" => {
            for n in [2, 3] {
                rows.push(extra(json!({"id":format!("fisb-11-26-{n}"),"cancelled":n==3,"base_ft":1000,"top_ft":4000,
                "points":[[0.022,0.001],[0,0],[0,0.022],[0.022,0.001]]})));
            }
        }
        _ => {}
    }
    rows.insert(0, row);
    rows
}
pub(super) fn more(r: &mut Recorder<'_>, t: u64, bad: bool) {
    if r.case == Flight::Unidentified {
        return;
    }
    let mut send = |mut f: Vec<u8>| {
        station(&mut f, bad);
        let mut bytes = vec![1];
        bytes.extend(f);
        r.data(0x3010, &bytes);
    };
    if (411..=416).contains(&t) {
        let mut bins = vec![128, 0, (t - 405) as u8, 249, 249, 249, 249];
        if bad {
            bins.pop();
        }
        send(packet(63, 0, &bins, false));
    }
    if t == 417 {
        let data = encode_dlac_text(
            "METAR KJFK 011150Z CLR A2992METAR KJFK 011155Z CLR A2992METAR KJFK 011158Z CLR A2992",
        );
        send(packet(413, 0, &data, false));
    }
    if t == 418 || t == 419 {
        let number = (t - 416) as u8;
        let cancel = |year: u8| {
            vec![
                0x81,
                16,
                0,
                0,
                0,
                0,
                2,
                64,
                number,
                year << 1,
                0,
                0,
                0,
                0,
                13,
            ]
        };
        let (a, b) = if (t == 419) ^ bad {
            (cancel(6), cancel(26))
        } else {
            (
                circle(number, if bad { 75 } else { 150 }, 1),
                advisory(number),
            )
        };
        send(packet(8, 0, &a, false));
        send(packet(11, 0, &b, false));
    }
}

pub(crate) fn graphic() -> Vec<u8> {
    polygon(1, 6, false)
}
pub(crate) fn advisory(number: u8) -> Vec<u8> {
    polygon(number, 26, false)
}
pub(crate) fn polygon(number: u8, year: u8, small: bool) -> Vec<u8> {
    let mut points = vec![(0_u64, 0_u64), (32, 0), (0, 32)];
    if small {
        points.push((0, 1));
    }
    points.push((0, 0));
    let mut data = vec![];
    let heights: &[u64] = if year == 6 { &[40, 10] } else { &[40] };
    for &z in heights {
        for &(x, y) in &points {
            let h = if year == 26 && x == 0 && y == 0 {
                10
            } else {
                z
            };
            let bits = (x << 29) | (y << 10) | h;
            data.extend(bits.to_be_bytes().into_iter().skip(2));
        }
    }
    let size = 19 + data.len();
    let mut file = vec![
        0x81,
        16,
        0,
        0,
        0,
        0,
        (size >> 2) as u8,
        (size << 6) as u8,
        number,
        year << 1,
        0,
        0,
        0,
        0,
        15,
        0xd3,
        (data.len() / 6 - 1) as u8,
        1,
        1,
        0,
        0,
        1,
        1,
        5,
        0,
    ];
    file.extend(data);
    file
}
