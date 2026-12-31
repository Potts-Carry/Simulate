//! Source-specific interpretation of device service records.
use super::{
    ConnextBatch, ConnextEvent, ConnextIngestor, encode_control_record, parse_device_fields,
    reception::Report,
};

/// One connected box reported in a 24-byte 0x1006 entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedBox {
    /// Uninterpreted little-endian device type.
    pub device_type: u16,
    /// Uninterpreted little-endian flags.
    pub flags: u16,
    /// Printable model name.
    pub model: String,
    /// Printable software version.
    pub software: String,
}

fn field(bytes: &[u8]) -> Option<String> {
    let text = core::str::from_utf8(bytes)
        .ok()?
        .trim_end_matches([' ', '\0']);
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_graphic() || b == b' '))
        .then(|| text.to_owned())
}

fn parse(body: &[u8]) -> Option<Vec<ConnectedBox>> {
    if body.is_empty() || !body.len().is_multiple_of(24) {
        return None;
    }
    body.as_chunks::<24>()
        .0
        .iter()
        .map(|entry| {
            let ([a, b, c, d], rest) = entry.split_first_chunk()?;
            Some(ConnectedBox {
                device_type: u16::from_le_bytes([*a, *b]),
                flags: u16::from_le_bytes([*c, *d]),
                model: field(rest.get(..12)?)?,
                software: field(rest.get(12..)?)?,
            })
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub(super) struct Inventory {
    boxes: Vec<ConnectedBox>,
    mirror: Option<Vec<u8>>,
    revision: u64,
    status: Option<u8>,
    polls: u8,
    updating_ms: Option<u64>,
}

impl Inventory {
    pub(super) const fn new() -> Self {
        Self {
            boxes: Vec::new(),
            mirror: None,
            revision: 0,
            status: None,
            polls: 0,
            updating_ms: None,
        }
    }
}

impl ConnextIngestor {
    /// Latest validated list of connected avionics.
    pub fn inventory(&self) -> &[ConnectedBox] {
        &self.inventory.boxes
    }

    /// Number of distinct successive compact inventory messages since connection.
    pub fn inventory_revision(&self) -> u64 {
        self.inventory.revision
    }

    /// Last single-byte panel status without interpretation.
    pub fn device_status(&self) -> Option<u8> {
        self.inventory.status
    }

    pub(super) fn poll_inventory(&mut self, retry: bool, writes: &mut Vec<Vec<u8>>) {
        if self.authenticated()
            && self.caps.offers(0x1006, 0)
            && (self.inventory.polls == 0 || (retry && self.inventory.polls == 1))
        {
            writes.push(encode_control_record(&[0, 0, 0, 0, 1, 6, 16, 0, 0]));
            self.inventory.polls = self.inventory.polls.wrapping_add(1);
        }
    }

    pub(super) fn equipment_status(&self, now: u64) -> Option<&'static str> {
        let since = self.inventory.updating_ms?;
        if self.inventory.boxes.is_empty() {
            return None;
        }
        Some(if now.saturating_sub(since) < 10_000 {
            "Updating"
        } else {
            "Last reported"
        })
    }

    pub(super) fn equipment(&self) -> Option<String> {
        let panel = self
            .device_fields
            .get(2)
            .zip(self.device_fields.first())
            .map(|(model, version)| format!("{model} {version}"));
        let boxes = self
            .inventory
            .boxes
            .iter()
            .map(|b| format!("{} {}", b.model, b.software))
            .collect::<Vec<_>>()
            .join(" · ");
        match (panel, boxes.is_empty()) {
            (Some(unit), false) => Some(format!("{unit} → {boxes}")),
            (None, false) => Some(boxes),
            (unit, true) => unit,
        }
    }

    pub(super) fn device_record(
        &mut self,
        source: u8,
        body: &[u8],
        now: u64,
        batch: &mut ConnextBatch,
    ) -> Report {
        match source {
            0 => {
                let fields = parse_device_fields(body);
                if fields.len() < 3
                    || ![fields.first(), fields.get(2)].into_iter().all(|v| {
                        v.is_some_and(|s| {
                            !s.trim().is_empty()
                                && s.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
                        })
                    })
                {
                    return Err("Invalid panel information");
                }
                self.device_fields.clone_from(&fields);
                batch.events.push(ConnextEvent::DeviceInfo(fields));
            }
            3 => {
                self.inventory.status = match body {
                    [b] => Some(*b),
                    _ => None,
                };
                if self.inventory.status.is_none() {
                    return Err("Invalid panel status");
                }
            }
            6 => {
                let Some(boxes) = parse(body) else {
                    self.inventory.updating_ms.get_or_insert(now);
                    self.poll_inventory(true, &mut batch.writes);
                    return Err("Invalid equipment list");
                };
                self.inventory.boxes = boxes;
                self.inventory.updating_ms = None;
            }
            9 => {
                if !(1..=1024).contains(&body.len()) {
                    return Err("Invalid equipment update");
                }
                if self.inventory.mirror.as_deref() != Some(body) {
                    let changed = self.inventory.mirror.is_some();
                    self.inventory.mirror = Some(body.to_vec());
                    self.inventory.revision = self.inventory.revision.wrapping_add(1);
                    if changed {
                        self.inventory.updating_ms = Some(now);
                        self.inventory.polls = 0;
                        self.poll_inventory(false, &mut batch.writes);
                    }
                }
            }
            _ => return Err("Unknown device report"),
        }
        Ok(())
    }
}
