//! Session control and the provisional quiet interval for a restart.
use super::auth::{
    CONTROLLER_COUNTER_BODY, ConnextHandshakePhase, DEVICE_COUNTER_BODY, GREETING_BODY,
    encode_controller_open, encode_fpl_filetype_negotiation,
};
use super::{CONTROL_HEADER, ConnextBatch, ConnextEvent, ConnextIngestor, encode_control_record};

impl ConnextIngestor {
    pub(super) fn decode_control(&mut self, frame: &[u8], now_ms: u64, batch: &mut ConnextBatch) {
        let body = frame.get(CONTROL_HEADER..).unwrap_or(&[]).to_vec();
        if self.authenticated() && body.as_slice() == GREETING_BODY {
            let first = self.record_start_ms.unwrap_or(now_ms);
            let quiet = self.last_record_ms.map(|t| first.saturating_sub(t));
            if quiet.unwrap_or_default() < 3000 {
                return;
            }
            let tail = core::mem::take(&mut self.buffer);
            self.reset();
            self.buffer = tail;
            batch.events.push(ConnextEvent::Restart);
        }
        if self.phase == ConnextHandshakePhase::AwaitGreeting && body.as_slice() == GREETING_BODY {
            self.phase = ConnextHandshakePhase::AwaitHandshake;
            batch.writes.push(encode_controller_open());
        } else if self.phase == ConnextHandshakePhase::AwaitHandshake
            && body.as_slice() == DEVICE_COUNTER_BODY
        {
            self.phase = ConnextHandshakePhase::AwaitAuthorization;
            batch
                .writes
                .push(encode_control_record(CONTROLLER_COUNTER_BODY));
        } else if self.authenticated()
            && self.registration_sent
            && !self.fpl_negotiation_sent
            && body.len() >= 16
        {
            batch.writes.push(encode_fpl_filetype_negotiation());
            self.fpl_negotiation_sent = true;
        }
        batch.events.push(ConnextEvent::Control(body));
    }
}
