import Testing
@testable import FlightDeckKit

@Suite("Texts of the filing form")
struct FilingFormTextTests {
    @Test("Every way to write a value ends in what the plan stores", arguments: [
        ("115", FilingTextKind.speed, "N0115"), ("M0.84", .speed, "M084"),
        ("90", .level, "A090"), ("5,500", .level, "A055"), ("FL210", .level, "F210"),
        ("VFR/055", .levelOrVfrAltitude, "VFR/055"), ("1:15", .duration, "0115"),
        ("tbn", .people, "TBN"), ("afil", .departure, "AFIL"), ("  ", .speed, ""),
    ])
    func reads(text: String, kind: FilingTextKind, stored: String) {
        #expect(FilingFormText.read(text, as: kind) == .value(stored))
    }

    @Test("A text that cannot be used says why", arguments: [
        ("AFIL", FilingTextKind.aerodrome), ("VFR/055", .level), ("1:75", .duration), ("fast", .speed),
    ])
    func refuses(text: String, kind: FilingTextKind) {
        guard case let .problem(why) = FilingFormText.read(text, as: kind) else {
            Issue.record("\(text) was read")
            return
        }
        #expect(!why.isEmpty)
    }

    @Test("Stored values are shown the way pilots write them")
    func shows() {
        #expect(FilingFormText.show("A055", as: .level) == FilingText(text: "5,500", editable: "5500", unit: "ft"))
        #expect(FilingFormText.show("F210", as: .level).unit == nil)
        #expect(FilingFormText.unit(of: "115", as: .speed) == "kt")
        #expect(FilingFormText.unit(of: "M084", as: .speed) == nil)
    }
}
