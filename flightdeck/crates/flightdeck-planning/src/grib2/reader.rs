//! Bounds-checked big-endian reads and bit unpacking.

use crate::error::Grib2Error;

/// Big-endian view over one section.
pub(super) struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(super) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    fn array<const N: usize>(&self, offset: usize) -> Result<[u8; N], Grib2Error> {
        let end = offset.saturating_add(N);
        self.bytes
            .get(offset..end)
            .and_then(|slice| <[u8; N]>::try_from(slice).ok())
            .ok_or(Grib2Error::Truncated {
                needed: end,
                available: self.bytes.len(),
            })
    }

    pub(super) fn u8(&self, offset: usize) -> Result<u8, Grib2Error> {
        self.array::<1>(offset).map(|[byte]| byte)
    }

    pub(super) fn u16(&self, offset: usize) -> Result<u16, Grib2Error> {
        self.array(offset).map(u16::from_be_bytes)
    }

    pub(super) fn u32(&self, offset: usize) -> Result<u32, Grib2Error> {
        self.array(offset).map(u32::from_be_bytes)
    }

    pub(super) fn u64(&self, offset: usize) -> Result<u64, Grib2Error> {
        self.array(offset).map(u64::from_be_bytes)
    }

    // GRIB stores negative numbers as sign and magnitude, not two's complement.

    pub(super) fn i8(&self, offset: usize) -> Result<i8, Grib2Error> {
        let raw = self.u8(offset)?;
        let magnitude = i8::try_from(raw & 0x7F).unwrap_or(i8::MAX);
        Ok(if raw & 0x80 == 0 {
            magnitude
        } else {
            -magnitude
        })
    }

    pub(super) fn i16(&self, offset: usize) -> Result<i16, Grib2Error> {
        let raw = self.u16(offset)?;
        let magnitude = i16::try_from(raw & 0x7FFF).unwrap_or(i16::MAX);
        Ok(if raw & 0x8000 == 0 {
            magnitude
        } else {
            -magnitude
        })
    }

    pub(super) fn i32(&self, offset: usize) -> Result<i32, Grib2Error> {
        let raw = self.u32(offset)?;
        let magnitude = i32::try_from(raw & 0x7FFF_FFFF).unwrap_or(i32::MAX);
        Ok(if raw & 0x8000_0000 == 0 {
            magnitude
        } else {
            -magnitude
        })
    }
}

/// Unpacks `count` unsigned `bits`-wide integers and maps each through `scale`.
pub(super) fn unpack_bits(
    data: &[u8],
    bits: u8,
    count: usize,
    scale: impl Fn(f64) -> f32,
) -> Result<Vec<f32>, Grib2Error> {
    if bits == 0 {
        return Ok(vec![scale(0.0); count]);
    }
    let needed = count.saturating_mul(usize::from(bits)).div_ceil(8);
    if data.len() < needed {
        return Err(Grib2Error::Truncated {
            needed,
            available: data.len(),
        });
    }
    let mask = (1_u64 << bits) - 1;
    let mut values = Vec::with_capacity(count);
    let mut buffer = 0_u64;
    let mut held = 0_u8;
    for &byte in data {
        buffer = (buffer << 8) | u64::from(byte);
        held = held.saturating_add(8);
        while held >= bits && values.len() < count {
            held = held.saturating_sub(bits);
            values.push(scale(((buffer >> held) & mask) as f64));
        }
        if values.len() == count {
            break;
        }
    }
    Ok(values)
}
