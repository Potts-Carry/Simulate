//! Rebuilt FS 210 captures. Check the wire records before any navigation interpretation.

use super::{ConnextIngestor, DATA_KIND, MARKER, framing, parse_capture_tsv};

type TestResult = Result<(), Box<dyn std::error::Error>>;
const DIRECT_TO: &[u8] = b"FPN/RP:ON:N40347W074442..N51,N40350W074442";

fn check_records(tsv: &str, expected: &[(u8, u8, u16, &[u8])]) -> TestResult {
    let rows = parse_capture_tsv(tsv)?;
    assert_eq!(rows.len(), expected.len());
    let mut decoder = ConnextIngestor::new();
    for (mut row, &(service, source, subtype, body)) in rows.into_iter().zip(expected) {
        let _ = decoder.ingest(&row.bytes, row.time_ms);
        let len = row.bytes.len();
        let record = framing::pop_next_record(&mut row.bytes).ok_or("missing complete record")?;
        assert_eq!(record.len(), len, "expected one whole record per row");
        let ([marker, _, _, kind, src, svc, lo, hi], payload) =
            record.split_first_chunk().ok_or("short data header")?;
        assert_eq!((*marker, *kind), (MARKER, DATA_KIND));
        assert_eq!(
            (*svc, *src, u16::from_le_bytes([*lo, *hi])),
            (service, source, subtype)
        );
        assert_eq!(payload, body);
    }
    assert_eq!(decoder.decoded_records(), expected.len() as u64);
    Ok(())
}

#[test]
fn obs() -> TestResult {
    check_records(
        include_str!("../../fixtures/connext/obs.tsv"),
        &[
            (
                0x50,
                0x10,
                0x1000,
                b"FPN/RP:ON:N32187W073218..N51,N40350W074442",
            ),
            (
                0x50,
                0x10,
                0x1000,
                b"FPN/RP:ON:N33549W081012..N51,N40350W074442",
            ),
            (
                0x50,
                0x10,
                0x1000,
                b"FPN/RP:ON:N33067W079222..N51,N40350W074442",
            ),
            (
                0x50,
                0x10,
                0x1000,
                b"FPN/RP:ON:N39142W064028..SBJ,N40350W074445",
            ),
        ],
    )
}

#[test]
fn direct_to() -> TestResult {
    check_records(
        include_str!("../../fixtures/connext/direct-to.tsv"),
        &[(0x50, 0x10, 0x1000, DIRECT_TO)],
    )
}

#[test]
fn hold() -> TestResult {
    let route = b"FPN/RP:F:N51,N40350W074442:H:N51,000,AA0000,000,R,000,0244,10,0\
                  :F:SBJ,N40350W074445:F:JFK,N40380W073463";
    check_records(
        include_str!("../../fixtures/connext/hold.tsv"),
        &[
            (0x50, 0x02, 0x1000, route),
            (0x50, 0x10, 0x1000, b"FPN/RP"),
            (0x50, 0x10, 0x1000, DIRECT_TO),
        ],
    )
}

#[test]
fn route_offset() -> TestResult {
    let route = b"FPN/RP:F:N40,N40340W074588:F:SBJ,N40350W074445:F:KJFK,N40384W073467\
                  :F:KISP,N40478W073060:F:KHWV,N40489W072559:F:KHWV,N40493W072520";
    check_records(
        include_str!("../../fixtures/connext/route-offset.tsv"),
        &[(0x50, 0x02, 0x1000, route)],
    )
}

#[test]
fn inventory_1006() -> TestResult {
    let inventory = b"\0\0\0\0GTN 650\0\0\0\0\0\
                      6.73\0\0\0\0\
                      \0\0\0\0GTX 345\0\0\0\0\0\
                      3.41\0\0\0\0";
    check_records(
        include_str!("../../fixtures/connext/inventory-1006.tsv"),
        &[(0x10, 0x06, 0, inventory)],
    )
}

#[test]
fn caps() -> TestResult {
    // FS 210 baseline plus the probe list, grouped by subtype in fixture order.
    let groups: &[(u16, &[u16])] = &[
        (
            0,
            &[
                0x0000, 0x0002, 0x0004, 0x1000, 0x1003, 0x1006, 0x1007, 0x1008, 0x1009, 0x100a,
                0x1010, 0x1011, 0x1012, 0x1013, 0x1014, 0x1015, 0x1016, 0x1017, 0x1018, 0x1019,
                0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2010, 0x2100, 0x2101, 0x2110,
                0x2200, 0x2201, 0x2202, 0x2203, 0x3000, 0x3002, 0x3010,
            ],
        ),
        (0x1000, &[0x5000, 0x5002, 0x5004, 0x5010, 0x5020]),
        (
            0x2000,
            &[
                0x0000, 0x0010, 0x0011, 0x0020, 0x0030, 0x0040, 0x0050, 0x0060, 0x0070, 0x0080,
                0x0090, 0x00a0, 0x00b0, 0x00b1,
            ],
        ),
    ];
    let mut body = Vec::new();
    for &(subtype, ids) in groups {
        for id in ids {
            body.extend_from_slice(&id.to_le_bytes());
            body.extend_from_slice(&subtype.to_le_bytes());
        }
    }
    assert_eq!(body.len(), 56 * 4);
    check_records(
        include_str!("../../fixtures/connext/caps.tsv"),
        &[(0, 0, 0, &body)],
    )
}

#[test]
fn version_two_skips_extra_streams_and_torn_tail() -> TestResult {
    let tsv = "0\tclock\t2026-01-01T00:00:00.000Z\n1\tdevice_pressure\t1013.250\n2\tdevice_gps\t0,0,0,1,0,0,0\n3\tapp_state\t{}\n4\tgap\t{\"reason\":\"backlog\",\"from_ms\":3,\"dropped\":1}\n# MARKER\t4\tUTC\tnote\tx\n5\tdevice_to_controller\t01040002\n6\tdevice_to_controller\t01f";
    let rows = parse_capture_tsv(tsv)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows.first().map(|row| row.time_ms), Some(5));
    Ok(())
}
