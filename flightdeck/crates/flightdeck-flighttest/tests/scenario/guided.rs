use super::{Flight, Recorder, encode_device_info_record, uplinks};
impl Recorder<'_> {
    pub(super) fn panel(&mut self, t: u64) {
        let bad = self.case == Flight::Fault;
        let route = b"FPN/RP:F:N51,N40350W074442:F:KJFK,N40384W073467";
        match t {
            455 if self.case == Flight::Quiet => {}
            0 | 455 => {
                let model = if matches!(self.case, Flight::Navigator | Flight::Hybrid) {
                    "GPS 175"
                } else {
                    "GTN 650"
                };
                self.wire(&encode_device_info_record("1.00", "TEST0001", model, ""));
            }
            1 if self.case == Flight::Short => {}
            1 => {
                self.mark("NOTE", "N000XX TEST0001 PRIVATE ABCDEF");
                self.data(0x1008, b"PRIVATE");
                self.data(2, b"PRIVATE");
                self.data(0x1009, &[1; 34]);
                self.data(0x1003, &[1]);
                self.data(0x1006, &[0; 24]);
            }
            5 => {
                self.data(0x1009, &[if bad { 2 } else { 1 }; 34]);
                self.data(0x2201, if bad { &[1] } else { &[] });
            }
            _ => self.plan(t, bad, route),
        }
    }
    fn plan(&mut self, t: u64, bad: bool, route: &[u8]) {
        match t {
            6 => {
                self.mark("STEP_START", "constraint");
                self.data(0x5001, b"FPN/RI:F:N51,N40350W074442:F:KJFK,N40384W073467");
            }
            7 => self.data(0x5002, route),
            14 => self.mark(
                "STEP_END",
                if bad {
                    "constraint value=2000->none"
                } else {
                    "constraint value=2000->2000"
                },
            ),
            15 => self.mark("STEP_START", "restart"),
            16 if self.case != Flight::Silence => self.data(0x5002, route),
            17 if !matches!(self.case, Flight::Polls | Flight::Silence | Flight::Quiet) => {
                if self.case == Flight::EmptyThenBack {
                    self.data(0x5002, b"FPN/RP");
                } else {
                    self.wire(&encode_device_info_record(
                        "1.00", "TEST0001", "GTN 650", "",
                    ));
                }
            }
            18 if self.case != Flight::Silence => self.data(
                0x5002,
                if bad {
                    b"FPN/RP:F:KJFK,N40384W073467"
                } else {
                    route
                },
            ),
            19 if self.case != Flight::Silence => self.mark("STEP_END", "restart value=checked"),
            20..=25 if self.case != Flight::Silence => self.holds(t, bad),
            26 if self.case == Flight::Silence => {
                self.data(0x5002, route);
                self.mark("STEP_END", "restart value=checked");
            }
            30 if bad && !self.real => self.data(0x5001, b"FPN/RI:F:N51,N40350W074442"),
            31 if bad && !self.real => self.data(0x5002, route),
            _ => self.airborne_events(t, bad, route),
        }
    }
    fn airborne_events(&mut self, t: u64, bad: bool, route: &[u8]) {
        match t {
            325 if matches!(self.case, Flight::Passage | Flight::Arrival) => {
                if self.case == Flight::Passage {
                    self.data(0x5010, b"FPN/RP:ON:KJFK,N40384W073467:OF:N51,N40350W074442");
                }
            }
            345 if self.case == Flight::Passage => {
                self.data(0x5010, b"FPN/RP:ON:N51,N40350W074442:OF:KJFK,N40384W073467")
            }
            475..=550 if self.case == Flight::Passage => {}
            27 => self.mark("STEP_START", "obs-vor"),
            28 if matches!(self.case, Flight::Passage | Flight::Arrival) => {}
            330 | 335 | 340 | 345 | 350 | 355
                if !matches!(self.case, Flight::Passage | Flight::Arrival) =>
            {
                self.data(0x5010, b"FPN/RP:ON:N33549W081012..N51,N40350W074442")
            }
            28 | 325 => self.data(0x5010, b"FPN/RP:ON:N33549W081012..N51,N40350W074442"),
            29 => self.mark(
                "STEP_END",
                if bad {
                    "obs-vor value=049"
                } else {
                    "obs-vor value=051"
                },
            ),
            360 | 545 => self.data(0x5002, route),
            365 => self.data(0x5010, b"FPN/RP"),
            410 => {
                if self.case != Flight::Quiet {
                    self.state(true, true);
                }
                uplinks::weather(self, bad);
            }
            411..=419 => uplinks::more(self, t, bad),
            426..=431 if t != 430 => uplinks::traffic(self, bad),
            432 => uplinks::traffic(self, bad),
            430 if self.real || self.case == Flight::Incomplete => uplinks::incomplete(self),
            425 => {
                self.state(true, false);
                uplinks::traffic(self, bad);
            }
            475 => self.data(0x5002, b"FPN/RP:F:N51,N40350W074442:AA:KJFK:AP:R04"),
            478 if self.case != Flight::Loaded => {
                self.data(0x5010, b"FPN/RP:ON:N40404W073308..KJFK,N40384W073467")
            }
            542 => self.data(0x5010, b"FPN/RP:ON:N40384W073467..SBJ,N40350W074445"),
            550 if bad => self.data(0x5002, b"FPN/RP"),
            _ => {}
        }
    }
    fn holds(&mut self, t: u64, bad: bool) {
        let split = self.real || self.case == Flight::SplitHolds;
        let (key, typed, fields) = match t {
            20 | 21 => (
                "hold-left",
                "244",
                if split {
                    "AA0000,000,L,000,0244,10,0"
                } else {
                    "AA2000,000,L,000,0244,20,1"
                },
            ),
            22 | 23 => (
                "hold-nm",
                "2",
                if split {
                    "AA0000,000,R,000,0100,20,1"
                } else {
                    "AA2000,000,L,000,0244,20,1"
                },
            ),
            _ => (
                "hold-altitude",
                "2000",
                if split {
                    "AA2000,000,R,000,0100,10,0"
                } else {
                    "AA2000,000,L,000,0244,20,1"
                },
            ),
        };
        if t.is_multiple_of(2) {
            self.mark("STEP_START", key);
            let fields = if bad {
                fields
                    .replace(",L,", ",R,")
                    .replace("0244", "0200")
                    .replace(",20,1", ",30,1")
                    .replace("AA2000", "AA3000")
            } else {
                fields.to_owned()
            };
            self.data(
                0x5002,
                format!("FPN/RP:F:N51,N40350W074442:H:N51,123,{fields}").as_bytes(),
            );
        } else {
            self.mark("STEP_END", &format!("{key} value={typed}"));
        }
    }
    pub(super) fn wait_step(&mut self, t: u64) {
        match t {
            30 => {
                self.mark("STEP_START", "send-wait");
                self.data(0x5001, b"FPN/RI:F:N51,N40350W074442:F:KJFK,N40384W073467");
            }
            35..=90 if t.is_multiple_of(5) => self.data(0x5002, b"FPN/RP:F:N51,N40350W074442"),
            91 if matches!(self.case, Flight::Fault | Flight::Different) => {
                self.data(0x5002, b"FPN/RP:F:KJFK,N40384W073467")
            }
            91 if self.case != Flight::Missing => self.data(
                0x5002,
                b"FPN/RP:F:N51,N403500W0744420:F:KJFK,N403840W0734670",
            ),
            92 => self.mark("STEP_END", "send-wait value=checked"),
            _ => {}
        }
    }
}
