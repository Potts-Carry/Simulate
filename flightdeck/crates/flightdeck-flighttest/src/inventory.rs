//! Only incoming, reassembled reports contribute. Keep fingerprints, never whole bodies.
use crate::catalog::{Book, Stat};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

#[derive(Clone, Copy, Default)]
pub(crate) struct Place {
    pub flight: usize,
    pub part: usize,
    pub record: u64,
}
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "flight {} ", self.flight)?;
        if self.part == 0 {
            write!(f, "legacy TSV")?;
        } else {
            write!(f, "part-{:03}.tsv", self.part)?;
        }
        write!(f, " record {}", self.record)
    }
}
#[derive(Default, Clone)]
pub(crate) struct Channels(BTreeMap<(u16, u16), Channel>);
#[derive(Default, Clone)]
struct Channel {
    count: u64,
    lengths: BTreeSet<usize>,
    distinct: BTreeSet<[u8; 32]>,
    first: String,
    last: String,
    place: Place,
}

fn preview(id: u16, body: &[u8]) -> String {
    let hex = |data: &[u8]| {
        data.iter()
            .take(32)
            .map(|v| format!("{v:02x}"))
            .collect::<String>()
    };
    match id {
        0x1006 => {
            let flags = body
                .as_chunks::<24>()
                .0
                .iter()
                .flat_map(|[_, _, a, b, ..]| [*a, *b])
                .take(32)
                .collect::<Vec<_>>();
            format!("flags {}", hex(&flags))
        }
        0x1007 => format!(
            "last byte {}",
            body.last().map_or_else(String::new, |b| format!("{b:02x}"))
        ),
        _ if body.windows(4).any(|w| w.iter().all(u8::is_ascii_graphic)) => "withheld".into(),
        0x1009 | 0x100a => hex(body),
        // Do not render identity-bearing equipment or traffic records, even with an
        // unfamiliar subtype. Text can include device names or addresses.
        0x1000..=0x10ff | 0x3000..=0x30ff => "withheld".into(),
        _ => hex(body),
    }
}
impl Book {
    pub fn channel(&mut self, id: u16, sub: u16, body: &[u8]) {
        if matches!(id, 0x0001..=0x0004 | 0x1008)
            || matches!(
                (id, sub),
                (
                    0x0000 | 0x1000 | 0x1003 | 0x2000
                        ..=0x2005 | 0x2010 | 0x2100 | 0x2110 | 0x2200 | 0x3002 | 0x3010,
                    0
                ) | (0x5002 | 0x5010, 0x1000)
            )
        {
            return;
        }
        self.stat("unknown-data");
        let c = self.channels.0.entry((id, sub)).or_default();
        c.last = preview(id, body);
        if c.count == 0 {
            c.first.clone_from(&c.last);
            c.place = self.place;
        }
        c.count = c.count.wrapping_add(1);
        c.lengths.insert(body.len());
        c.distinct.insert(Sha256::digest(body).into());
    }
}
impl Channels {
    pub fn complete(&self, s: &mut Stat) {
        s.have = self.0.len() as u64;
        for (&(id, sub), c) in &self.0 {
            let [src, svc] = id.to_le_bytes();
            let lengths = c.lengths.iter().copied().collect::<Vec<_>>();
            s.values.push(format!("{id:04x} source {src:02x} service {svc:02x} subtype {sub:04x}, count {}, lengths {lengths:?}, distinct {}, first {}, last {}, {}",c.count,c.distinct.len(),c.first,c.last,c.place));
        }
    }
}
