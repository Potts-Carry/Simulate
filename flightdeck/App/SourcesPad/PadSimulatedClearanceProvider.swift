#if FLIGHTDECK_STAGING
import FlightDeckKit
import Foundation
import os

/// Invents clearances so the clearance screen can be exercised without an ATC service.
///
/// Every clearance says it is simulated in each field a screen or a standby slot may show on its
/// own, not only in `isSimulated`.
struct PadSimulatedClearanceProvider: ClearanceDeliveryProvider {
    /// How a request ends.
    enum Outcome: Sendable {
        case clearance
        case failure(retryable: Bool)
    }

    /// What has been issued. The desk refuses a revision number it has seen before, so the numbers
    /// go on through repeated requests and copies of this value.
    private struct Issued {
        var lastRevision: UInt32
        var mayAmend = false
    }

    let outcome: Outcome
    /// Time ATC takes to answer.
    var responseDelay: Duration = .seconds(3)
    /// Time after which an unasked amendment follows a clearance; `nil` for none.
    var amendmentDelay: Duration? = .seconds(30)
    private let issued: OSAllocatedUnfairLock<Issued>

    /// `lastRevision` is the newest one the desk already has, or 0.
    init(outcome: Outcome = .clearance, lastRevision: UInt32 = 0) {
        self.outcome = outcome
        issued = OSAllocatedUnfairLock(initialState: Issued(lastRevision: lastRevision))
    }

    private static let label = "SIMULATED, NOT AN ATC CLEARANCE"

    func availability(departure _: String) async throws -> ClearanceAvailability {
        // No voice contact: an invented one could be called.
        .offered(voice: nil)
    }

    func requestClearance(for record: FlightPlanRecord) async throws -> DepartureClearance {
        try await Task.sleep(for: responseDelay)
        switch outcome {
        case .clearance:
            let revision = issued.withLock { issued in
                issued.lastRevision &+= 1
                issued.mayAmend = true
                return issued.lastRevision
            }
            return Self.clearance(for: record, revision: revision, isAmended: false)
        case let .failure(retryable):
            throw ClearanceDeliveryError(
                reason: "Simulated failure. No request was sent.",
                isRetryable: retryable
            )
        }
    }

    func acknowledge(_: DepartureClearance) async throws {
        try await Task.sleep(for: responseDelay)
    }

    func revisions(for record: FlightPlanRecord) -> AsyncStream<DepartureClearance> {
        AsyncStream { continuation in
            guard let amendmentDelay, case .clearance = outcome else {
                continuation.finish()
                return
            }
            let amendment = Task {
                // Cancellation means nobody is listening any more, so there is nothing to report.
                if (try? await Task.sleep(for: amendmentDelay)) != nil, let revision = nextAmendment() {
                    continuation.yield(Self.clearance(for: record, revision: revision, isAmended: true))
                }
                continuation.finish()
            }
            continuation.onTermination = { _ in amendment.cancel() }
        }
    }

    /// Revision of the one amendment that follows each clearance, or nil when there is none to
    /// amend.
    private func nextAmendment() -> UInt32? {
        issued.withLock { issued in
            guard issued.mayAmend else { return nil }
            issued.mayAmend = false
            issued.lastRevision &+= 1
            return issued.lastRevision
        }
    }

    /// An answer is as filed. An amendment drops the last route element and raises the altitude to
    /// expect, so the comparison views have something to show.
    private static func clearance(
        for record: FlightPlanRecord, revision: UInt32, isAmended: Bool
    ) -> DepartureClearance {
        let plan = record.plan
        let destination = plan.destination?.icaoString ?? "ZZZZ"
        let filed = plan.routeRaw.split(separator: " ")
        let route: ClearedRoute = isAmended && filed.count > 1
            ? .fullRoute(routeText: filed.dropLast().joined(separator: " "))
            : .asFiled
        let filedAltitude: UInt32 = switch plan.cruisingLevel {
        case let .altitudeHundredsFt(hundreds), let .flightLevel(hundreds): UInt32(hundreds) * 100
        default: 6_000
        }
        let expected = isAmended ? filedAltitude + 2_000 : filedAltitude
        let routeText = if case let .fullRoute(text) = route { "VIA \(text)" } else { "AS FILED" }
        // 1200 is the VFR code: harmless if someone does set it.
        let squawk = "1200"
        return DepartureClearance(
            callsign: plan.aircraftId.item7Code,
            departure: plan.departure?.icaoString ?? "ZZZZ",
            clearanceLimit: .airport(ident: destination),
            route: route,
            initialClimb: .maintain(altitudeFt: 3_000),
            expectAltitude: ExpectAltitude(altitudeFt: expected, minutesAfterDeparture: 10),
            squawk: squawk,
            issuingFacility: "SIMULATED FACILITY",
            issuedAtUnix: Int64(Date().timeIntervalSince1970),
            revision: revision,
            remarks: label,
            rawText: """
            \(label)
            CLEARED TO \(destination) \(routeText)
            MAINTAIN 3000 EXPECT \(expected) 10 MIN AFTER DEPARTURE
            SQUAWK \(squawk)
            \(label)
            """,
            isSimulated: true
        )
    }
}
#endif
