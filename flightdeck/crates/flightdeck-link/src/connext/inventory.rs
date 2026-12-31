//! Source-specific interpretation of device service records.
use super::{ConnextEvent, ConnextIngestor, parse_device_fields};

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
    if body.len() < 48 || !body.len().is_multiple_of(24) {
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
}

impl Inventory {
    pub(super) const fn new() -> Self {
        Self {
            boxes: Vec::new(),
            mirror: None,
            revision: 0,
            status: None,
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

    pub(super) fn device_record(
        &mut self,
        source: u8,
        body: &[u8],
        events: &mut Vec<ConnextEvent>,
    ) {
        match source {
            0 => {
                let fields = parse_device_fields(body);
                if fields.len() >= 3 {
                    self.device_fields.clone_from(&fields);
                }
                events.push(ConnextEvent::DeviceInfo(fields));
            }
            3 => {
                self.inventory.status = match body {
                    [b] => Some(*b),
                    _ => None,
                }
            }
            6 => self.inventory.boxes = parse(body).unwrap_or_default(),
            9 if self.inventory.mirror.as_deref() != Some(body) => {
                self.inventory.mirror = Some(body.to_vec());
                self.inventory.revision = self.inventory.revision.wrapping_add(1);
            }
            _ => {}
        }
    }
}
