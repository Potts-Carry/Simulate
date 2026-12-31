//! Bounded row reader. A broken row terminates continuity even in a legacy file.
use flightdeck_link::connext::{codec::capture_fields, decode_hex, framing};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
};
const MAX_LINE: u64 = 131072;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Part {
    pub name: String,
    pub rows: u64,
    pub sha256: String,
}
#[derive(Deserialize)]
struct Manifest {
    version: u32,
    parts: Vec<Part>,
    #[serde(default, rename = "openGap")]
    open_gap: Option<serde_json::Value>,
}

/// Lost interval in elapsed milliseconds.
#[derive(Debug, Serialize)]
pub struct Gap {
    /// First loss.
    pub from_ms: u64,
    /// Recovery time or none while open.
    pub to_ms: Option<u64>,
    /// Writer diagnosis.
    pub reason: String,
    /// Lost submissions.
    pub dropped: u64,
}
/// Integrity of one input, in argument order.
#[derive(Debug, Default, Serialize)]
pub struct Flight {
    /// Complete data rows.
    pub rows: u64,
    /// Elapsed time through the last row admitted as evidence.
    pub used_through_ms: Option<u64>,
    #[serde(skip)]
    pub(crate) verified: Vec<Part>,
    /// An incomplete or unverifiable recording.
    pub cut: bool,
    /// No part of this input contributed to the report due to a read or format error.
    pub excluded: bool,
    /// Integrity failures.
    pub issues: Vec<String>,
    /// Discontinuities, including an open pause.
    pub gaps: Vec<Gap>,
}
pub(crate) struct Row<'a> {
    pub part: usize,
    pub record: u64,
    pub ms: u64,
    pub stream: &'a str,
    pub payload: &'a str,
    pub bytes: Vec<u8>,
}

pub(crate) fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
pub(crate) fn limited(path: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)?.take(4_194_305).read_to_end(&mut data)?;
    if data.len() > 4_194_304 {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            "metadata too large",
        ));
    }
    Ok(data)
}
pub(crate) fn frames(mut bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        let [1, a, b, k, ..] = bytes else {
            return None;
        };
        let n = usize::from(u16::from_le_bytes([*a, *b]));
        if !framing::is_valid_record_len(n, framing::record_header_len(*k)?) {
            return None;
        }
        let (frame, tail) = bytes.split_at_checked(n)?;
        bytes = tail;
        Some(frame)
    })
}

fn parse(line: &[u8], legacy: bool) -> io::Result<Option<Row<'_>>> {
    let lf = line.last() == Some(&b'\n');
    if !lf && !legacy {
        return Err(invalid("torn line"));
    }
    let line = std::str::from_utf8(line).map_err(|_| invalid("bad UTF-8"))?;
    let Some((ms, stream, payload)) = capture_fields(line).map_err(|_| invalid("bad row"))? else {
        return Ok(None);
    };
    let bytes = if matches!(stream, "device_to_controller" | "controller_to_device") {
        let data = decode_hex(payload).map_err(|_| invalid("invalid hex"))?;
        if data.is_empty() || frames(&data).map(<[u8]>::len).sum::<usize>() != data.len() {
            return Err(invalid("incomplete wire row"));
        }
        data
    } else if !lf {
        return Err(invalid("torn line"));
    } else {
        Vec::new()
    };
    Ok(Some(Row {
        part: 0,
        record: 0,
        ms,
        stream,
        payload,
        bytes,
    }))
}

fn numbered(path: &Path) -> io::Result<Vec<(usize, PathBuf)>> {
    let mut files = Vec::new();
    for item in fs::read_dir(path)? {
        let item = item?;
        let name = item.file_name();
        let Some(i) = name.to_str().and_then(|s| {
            s.strip_prefix("part-")?
                .strip_suffix(".tsv")?
                .parse::<usize>()
                .ok()
        }) else {
            continue;
        };
        if files.len() >= 4096 {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "too many recording parts",
            ));
        }
        if !item.file_type()?.is_file() {
            return Err(invalid("invalid parts"));
        }
        files.push((i, item.path()));
    }
    files.sort_unstable();
    Ok(files)
}

#[derive(Default)]
struct State {
    flight: Flight,
    last: u64,
    recover: bool,
    extra: bool,
}
impl State {
    fn issue(&mut self, reason: String) {
        self.flight.cut = true;
        if self.flight.issues.len() < 64 {
            self.flight.issues.push(reason);
        }
    }
    fn gap(&mut self, v: &serde_json::Value, to: Option<u64>) -> io::Result<()> {
        if self.flight.gaps.len() >= 4096 {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "too many gaps"));
        }
        let from = v
            .get("from_ms")
            .and_then(|x| x.as_u64())
            .unwrap_or(self.last);
        let reason = v
            .get("reason")
            .and_then(|v| v.as_str())
            .filter(|s| matches!(*s, "low_disk" | "backlog" | "write_error"))
            .unwrap_or("unknown");
        self.flight.gaps.push(Gap {
            from_ms: from,
            to_ms: to,
            reason: reason.into(),
            dropped: v.get("dropped").and_then(|x| x.as_u64()).unwrap_or(0),
        });
        self.recover = true;
        Ok(())
    }

    fn part(
        &mut self,
        path: &Path,
        legacy: bool,
        limit: Option<u64>,
        visit: &mut impl FnMut(Row<'_>) -> io::Result<()>,
    ) -> io::Result<Part> {
        let mut reader = BufReader::new(File::open(path)?);
        let mut hash = Sha256::new();
        let mut line = Vec::new();
        let mut rows = 0u64;
        let mut record = 0u64;
        loop {
            if Some(rows) == limit {
                self.extra = !reader.fill_buf()?.is_empty();
                break;
            }
            line.clear();
            let n = reader
                .by_ref()
                .take(MAX_LINE + 1)
                .read_until(b'\n', &mut line)? as u64;
            if n == 0 {
                break;
            }
            if n > MAX_LINE {
                return Err(io::Error::new(io::ErrorKind::FileTooLarge, "oversized row"));
            }
            hash.update(&line);
            rows = rows.wrapping_add(u64::from(line.last() == Some(&b'\n')));
            record = record.wrapping_add(1);
            let mut row = match parse(&line, legacy) {
                Ok(Some(row)) => row,
                Ok(None) => continue,
                Err(e) => {
                    self.issue(e.to_string());
                    visit(Row {
                        part: 0,
                        record,
                        ms: self.last,
                        stream: "gap",
                        payload: "",
                        bytes: Vec::new(),
                    })?;
                    continue;
                }
            };
            row.part = if legacy {
                0
            } else {
                self.flight.verified.len() + 1
            };
            row.record = record;
            if row.ms < self.last {
                self.issue("elapsed clock reversed".into());
            }
            if self.recover {
                if row.stream == "app_state" && row.ms == self.last {
                    self.recover = false;
                } else {
                    self.issue("missing recovery state".into());
                }
            }
            self.last = row.ms;
            if row.stream == "gap" {
                if let Ok(gap) = serde_json::from_str(row.payload) {
                    self.gap(&gap, Some(row.ms))?;
                } else {
                    self.issue("invalid gap".into());
                }
            }
            self.flight.rows = self.flight.rows.wrapping_add(1);
            visit(row)?;
        }
        Ok(Part {
            name: String::new(),
            rows,
            sha256: hash.finalize().iter().map(|b| format!("{b:02x}")).collect(),
        })
    }
}

pub(crate) fn scan(
    path: &Path,
    visit: impl FnMut(Row<'_>) -> io::Result<()>,
) -> io::Result<Flight> {
    scan_prefix(path, None, false, visit)
}

// Replay is pinned to the hashes verified during the first pass. Never
// open a path from a manifest without first matching the numbered file.
pub(crate) fn scan_prefix(
    path: &Path,
    snapshot: Option<&[Part]>,
    live: bool,
    mut visit: impl FnMut(Row<'_>) -> io::Result<()>,
) -> io::Result<Flight> {
    let mut s = State::default();
    if path.is_file() {
        s.part(path, true, None, &mut visit)?;
        if !s.flight.cut && s.flight.rows > 0 {
            s.flight.used_through_ms = Some(s.last);
        }
    } else {
        let mut files = numbered(path)?;
        let manifest = if let Some(parts) = snapshot {
            Manifest {
                version: 2,
                parts: parts.to_vec(),
                open_gap: None,
            }
        } else {
            let doc = match limited(&path.join("manifest.json")) {
                Ok(bytes) => serde_json::from_slice::<Manifest>(&bytes).ok(),
                Err(e) if e.kind() == io::ErrorKind::FileTooLarge => return Err(e),
                Err(_) => None,
            };
            let Some(m) = doc else {
                s.issue("missing or unreadable manifest".into());
                return Ok(s.flight);
            };
            m
        };
        if manifest.version != 2 {
            return Err(invalid("unsupported recording version"));
        }
        if live {
            files.truncate(manifest.parts.len());
        }
        let expected = manifest.parts.len();
        let mismatch = files.len() != expected;
        for (i, ((n, file), part)) in files.into_iter().zip(manifest.parts).enumerate() {
            if n != i + 1
                || part.name != format!("part-{n:03}.tsv")
                || file.file_name() != Some(part.name.as_ref())
            {
                s.issue(format!("part {n} order mismatch"));
                break;
            }
            let rows = s.flight.rows;
            let gaps = s.flight.gaps.len();
            let check = s.part(&file, false, Some(part.rows), &mut visit)?;
            if check.rows != part.rows || check.sha256 != part.sha256 || s.flight.cut {
                s.flight.rows = rows;
                s.flight.gaps.truncate(gaps);
                s.issue(format!("part {n} row count, format or hash mismatch"));
                break;
            }
            s.flight.verified.push(part);
            if s.flight.rows > 0 {
                s.flight.used_through_ms = Some(s.last);
            }
            if s.extra && (!live || i + 1 < expected) {
                s.issue(format!("part {n} has bytes beyond verified row count"));
                break;
            }
        }
        if mismatch {
            s.issue("part count mismatch".into());
        }
        if let Some(gap) = manifest.open_gap {
            s.gap(&gap, None)?;
        }
    }
    // A verified replay may end at the gap itself. The integrity pass already reports this.
    if s.recover && snapshot.is_none() {
        s.issue("open gap".into());
    }
    Ok(s.flight)
}
