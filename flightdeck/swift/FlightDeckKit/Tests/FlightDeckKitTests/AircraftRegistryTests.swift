import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Aircraft Registry & JO 7360.1 Wake Wiring")
struct AircraftRegistryTests {
    @Test("N-number classification computes offline Mode S Hex and FAA inquiry URL")
    func classifiesUSNNumbers() throws {
        let info = try AircraftRegistryBridge.classify(" n777ua ")
        #expect(info.authority == .usFaa)
        #expect(info.normalized == "N777UA")
        #expect(info.supportsOnlineLookup)
        #expect(info.modeSHexOffline == "AA84CB")
        #expect(info.lookupUrl?.contains("nNumberTxt=777UA") == true)
    }

    @Test("FAA Registry HTML lookup resolves Heavy, Medium, Dual-Wake, and Helicopter airframes through FplBridge")
    func registryLookupDrivesVehicleEditorWakeAndHints() throws {
        struct Case {
            let tail: String
            let mfr: String
            let rawModel: String
            let expectedModel: String
            let expectedIcao: String
            let expectedSuggestedWake: String
            let expectedEditorWake: WakeTurbulenceCategory
            let hintSubstring: String?
        }

        let cases: [Case] = [
            Case(tail: "N777UA", mfr: "BOEING", rawModel: "777-222", expectedModel: "777-222", expectedIcao: "B772", expectedSuggestedWake: "H", expectedEditorWake: .heavy, hintSubstring: nil),
            Case(tail: "N501DN", mfr: "AIRBUS SAS", rawModel: "A350-941", expectedModel: "A350-941", expectedIcao: "A359", expectedSuggestedWake: "H", expectedEditorWake: .heavy, hintSubstring: nil),
            Case(tail: "N380XX", mfr: "AIRBUS", rawModel: "A380-841", expectedModel: "A380-841", expectedIcao: "A388", expectedSuggestedWake: "J", expectedEditorWake: .heavy, hintSubstring: "Super (J)"),
            Case(tail: "N350KA", mfr: "BEECH", rawModel: "B300", expectedModel: "B300", expectedIcao: "B350", expectedSuggestedWake: "L/M", expectedEditorWake: .light, hintSubstring: "L/M"),
            Case(tail: "N628TS", mfr: "GULFSTREAM AEROSPACE CORP", rawModel: "GVI (G650ER)", expectedModel: "GVI (G650ER)", expectedIcao: "GLF6", expectedSuggestedWake: "M", expectedEditorWake: .medium, hintSubstring: nil),
            Case(tail: "N135EC", mfr: "EUROCOPTER DEUTSCHLAND GMBH", rawModel: "EC 135 T2&#x2B;", expectedModel: "EC 135 T2+", expectedIcao: "EC35", expectedSuggestedWake: "L", expectedEditorWake: .light, hintSubstring: nil),
        ]

        for item in cases {
            let html = """
            <tr><td data-label="Status">Valid</td></tr>
            <tr><td data-label="Manufacturer Name">\(item.mfr)</td><td data-label="Model">\(item.rawModel)</td></tr>
            <tr><td data-label="Classification">Standard</td></tr>
            """
            let rec = try AircraftRegistryBridge.parseLookupResponse(
                authority: .usFaa,
                normalizedTail: item.tail,
                body: html
            )
            #expect(rec.status == .valid)
            #expect(rec.model == item.expectedModel)
            #expect(rec.suggestedIcaoType == item.expectedIcao)
            #expect(rec.suggestedWake == item.expectedSuggestedWake)

            let seed = UserVehicle(
                id: "test-\(item.tail)",
                ownerUserId: "pilot",
                displayName: "",
                isDefault: false,
                identity: VehicleIdentity(registration: rec.registration, aircraftType: .icao(""))
            )
            var editor = try FplBridge.vehicleEditorInit(seed)
            editor = try FplBridge.vehicleEditorReduce(
                editor,
                action: .setAircraftType(code: item.expectedIcao, typDescription: nil, autoWake: true)
            )
            #expect(editor.vehicle.identity.wakeTurbulence == item.expectedEditorWake)
            if let expectedHint = item.hintSubstring {
                #expect(editor.wakeTurbulenceHint?.contains(expectedHint) == true)
            } else {
                #expect(editor.wakeTurbulenceHint == nil)
            }
        }
    }

    @Test("Deregistered and unassigned FAA N-numbers return structured status or NotFound")
    func handlesDeregisteredAndUnassignedNNumbers() throws {
        let dereg = try AircraftRegistryBridge.parseLookupResponse(
            authority: .usFaa,
            normalizedTail: "N73700",
            body: "<div>N73700 is Deregistered</div>"
        )
        #expect(dereg.status == .deregistered)
        #expect(dereg.modeSHex == "A9E77D")
        #expect(dereg.suggestedIcaoType == nil)

        do {
            _ = try AircraftRegistryBridge.parseLookupResponse(
                authority: .usFaa,
                normalizedTail: "N9998Q",
                body: "<div>N9998Q is Not Assigned/Reserved</div>"
            )
            Issue.record("Expected unassigned N-number to fail with NotFound")
        } catch let error as AircraftRegistryError {
            guard case let .rust(code, _) = error else {
                Issue.record("Expected .rust error, got \(error)")
                return
            }
            #expect(code == "RegistryParseError")
        }
    }
}
