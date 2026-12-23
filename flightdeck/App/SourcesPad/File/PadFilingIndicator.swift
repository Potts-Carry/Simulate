import FlightDeckKit

/// One entry of Item 18, "other information". The raw value is the indicator as transmitted.
enum PadFilingIndicator: String, CaseIterable, Identifiable {
    case rmk = "RMK/", sts = "STS/", pbn = "PBN/", nav = "NAV/", com = "COM/", dat = "DAT/", sur = "SUR/"
    case dep = "DEP/", dest = "DEST/", dof = "DOF/", reg = "REG/", eet = "EET/", sel = "SEL/", typ = "TYP/"
    case code = "CODE/", dle = "DLE/", opr = "OPR/", orgn = "ORGN/", per = "PER/", altn = "ALTN/"
    case ralt = "RALT/", talt = "TALT/", rif = "RIF/"

    var id: String { rawValue }

    var label: String {
        switch self {
        case .rmk: "Remarks for ATC"
        case .sts: "Special handling"
        case .pbn: "Navigation performance"
        case .nav: "Other navigation equipment"
        case .com: "Other radios"
        case .dat: "Other data link"
        case .sur: "Other surveillance"
        case .dep: "Where the departure is"
        case .dest: "Where the destination is"
        case .dof: "Date of flight"
        case .reg: "Tail number"
        case .eet: "Times to boundaries"
        case .sel: "Selective call code"
        case .typ: "Type of aircraft in words"
        case .code: "Transponder address"
        case .dle: "Delay en route"
        case .opr: "Operator"
        case .orgn: "Address of the sender"
        case .per: "Performance category"
        case .altn: "Where the alternate is"
        case .ralt: "Alternates en route"
        case .talt: "Takeoff alternate"
        case .rif: "Route to another destination"
        }
    }

    var example: String {
        switch self {
        case .rmk: "Words for the controller"
        case .sts: "MEDEVAC"
        case .pbn: "B2D2"
        case .nav, .com, .dat, .sur: "Name of the equipment"
        case .dep, .dest, .altn: "Name, or bearing and distance from a fix"
        case .dof: "261224"
        case .reg: "N918SK"
        case .eet: "KZBW0045"
        case .sel: "ABCD"
        case .typ: "Name of the type"
        case .code: "A1B2C3"
        case .dle: "MXE0030"
        case .opr: "Name of the operator"
        case .orgn: "KZNYZQZX"
        case .per: "A, B, C, D, E or H"
        case .ralt, .talt: "KABE"
        case .rif: "DCT MXE KPHL"
        }
    }

    /// True for entries in ordinary words, which are sent as written.
    var keepsCase: Bool {
        switch self {
        case .rmk, .nav, .com, .dat, .sur, .typ, .opr: true
        default: false
        }
    }

    func value(in other: Field18) -> String {
        switch self {
        case .rmk: other.rmk ?? ""
        case .sts: other.sts.joined(separator: " ")
        case .pbn: other.pbn.joined()
        case .nav: other.nav ?? ""
        case .com: other.com ?? ""
        case .dat: other.dat ?? ""
        case .sur: other.sur ?? ""
        case .dep: other.dep ?? ""
        case .dest: other.dest ?? ""
        case .dof: other.dof ?? ""
        case .reg: other.reg ?? ""
        case .eet: other.eet.joined(separator: " ")
        case .sel: other.sel ?? ""
        case .typ: other.typ ?? ""
        case .code: other.code ?? ""
        case .dle: other.dle.joined(separator: " ")
        case .opr: other.opr ?? ""
        case .orgn: other.orgn ?? ""
        case .per: other.per ?? ""
        case .altn: other.altn ?? ""
        case .ralt: other.ralt ?? ""
        case .talt: other.talt ?? ""
        case .rif: other.rif ?? ""
        }
    }
}
