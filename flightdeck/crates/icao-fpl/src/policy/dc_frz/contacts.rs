//! Whom to call and where to read about the DC FRZ. A change of the FAA is a change of this file.

/// A telephone line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhoneLine {
    /// Number as people read it.
    pub number: &'static str,
    /// Number as a phone dials it (RFC 3966).
    pub dial: &'static str,
}

/// Flight Data Unit of Washington Center, which takes flight plans for the zone (FDC NOTAM 4/2565).
pub const FLIGHT_DATA_UNIT: PhoneLine = PhoneLine {
    number: "703-771-3476",
    dial: "+17037713476",
};

/// Potomac Approach, for the clearance and the squawk before takeoff (College Park Airport,
/// procedures for the SFRA and FRZ).
pub const POTOMAC_CLEARANCE: PhoneLine = PhoneLine {
    number: "866-599-3874",
    dial: "+18665993874",
};

/// Flight Service, 1-800-WX-BRIEF.
pub const FLIGHT_SERVICE: PhoneLine = PhoneLine {
    number: "800-992-7433",
    dial: "+18009927433",
};

/// Mail address of the Flight Data Unit, from the AOPA page "Flight plans and the FRZ" (edition of
/// 2022-03-25). No FAA page was found that names an address, so the pilot is told where it is from.
pub const FLIGHT_DATA_UNIT_MAIL: &str = "frz@faa.gov";

/// Name of the notice that sets the rules of the zone.
pub const NOTICE_NAME: &str = "FDC NOTAM 4/2565";

/// Text of [`NOTICE_NAME`].
pub const NOTICE_URL: &str = "https://www.faa.gov/air_traffic/publications/us_restrictions/procedures/doc/FRZ%20NOTAM%20%204-2565.pdf";

/// Airport inside the zone with a prescribed way in and out (FDC NOTAM 4/2565).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneGate {
    /// FAA identifier.
    pub airport: &'static str,
    /// The sector in words.
    pub sector: &'static str,
}

/// Prescribed sectors, by airport.
pub const ZONE_GATES: [ZoneGate; 2] = [
    ZoneGate {
        airport: "CGS",
        sector: "College Park: fly in and out between DCA radial 345 at 15 NM and DCA radial 105 at 13 NM.",
    },
    ZoneGate {
        airport: "VKX",
        sector: "Potomac Airfield: fly in and out between DCA radial 123 at 13 NM and DCA radial 202 at 13 NM.",
    },
];
