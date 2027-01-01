//! Count full sentences after assembly and validation at the original arrival time.
use super::super::reception::Report;
use super::{ConnextEvent, DAY, Epoch, Receiver, WAIT, nmea, utc_ms, verified};

impl Receiver {
    pub(super) fn sentence(&mut self, src: u8, buf: &[u8], now: u64, out: &mut Vec<ConnextEvent>) {
        let report = self.read_sentence(src, buf, now, out);
        if self.observed.is_none() {
            self.reports.push((src, now, report));
        }
    }

    fn read_sentence(
        &mut self,
        src: u8,
        buf: &[u8],
        now: u64,
        out: &mut Vec<ConnextEvent>,
    ) -> Report {
        let body = self.checked_text(buf)?;
        if let Some(vel) = nmea::decode_nmea_velocity3d(buf) {
            out.push(ConnextEvent::Velocity3d(vel));
            return Err("Velocity only");
        }
        let fast = src % 2 == 1;
        let mut fields = body.split(',');
        let tag = fields.next();
        let mut valid = true;
        if matches!(tag, Some("$GPGSA" | "$GNGSA")) {
            if !matches!(fields.next(), Some("A" | "M"))
                || !matches!(fields.next(), Some("2" | "3"))
                || fields.count() < 15
            {
                return Err("Invalid satellite data");
            }
            let lane = if fast { &mut self.fast } else { &mut self.slow };
            if let Some(ep) = lane.latest.and_then(|t| lane.pending.get_mut(&t)) {
                ep.gsa = true;
            } else {
                lane.preceding_gsa = Some(now);
            }
        } else {
            let Some(pos) = nmea::decode_nmea_position(buf) else {
                return Err("Invalid GPS data");
            };
            valid = pos.fix_valid;
            let Some(raw) = fields.next().and_then(utc_ms) else {
                return Err("Invalid GPS time");
            };
            let anchor = self.reference.map_or(raw, |stamp| stamp.utc);
            let time = anchor + (raw - anchor + DAY / 2).rem_euclid(DAY) - DAY / 2;
            let accepted = !pos.fix_valid || self.accept_time(time, now);
            if !accepted
                && let Some(c) = &mut self.candidate
                && c.stamp.utc == time
            {
                c.fix.record(pos, buf, now);
            }
            let lane = if fast { &mut self.fast } else { &mut self.slow };
            if !accepted || lane.finished.is_some_and(|last| time <= last) {
                lane.latest = None;
                return Err("Old GPS time");
            }
            if lane.pending.len() >= 32 && !lane.pending.contains_key(&time) {
                return Err("GPS queue full");
            }
            lane.latest = Some(time);
            let ep = lane.pending.entry(time).or_insert_with(|| Epoch {
                first: now,
                ..Default::default()
            });
            ep.gsa |= lane
                .preceding_gsa
                .take()
                .is_some_and(|t| now.saturating_sub(t) < WAIT);
            ep.record(pos, buf, now);
        }
        self.emit_ready(now, out);
        if !valid {
            return Err("No GPS fix");
        }
        match (src, tag) {
            (0 | 1, Some("$GPGGA" | "$GNGGA"))
            | (2 | 3, Some("$GPRMC" | "$GNRMC"))
            | (4 | 5, Some("$GPGSA" | "$GNGSA")) => Ok(()),
            _ => Err("GPS report on another channel"),
        }
    }

    fn checked_text<'a>(&mut self, buf: &'a [u8]) -> Result<&'a str, &'static str> {
        let text = std::str::from_utf8(buf).map_err(|_| "Invalid GPS text")?;
        let Some(body) = verified(text) else {
            self.bad = self.bad.wrapping_add(1);
            return Err("Bad GPS checksum");
        };
        if text == body {
            self.missing = self.missing.wrapping_add(1);
        }
        Ok(body)
    }
}
