import Foundation
import flightdeck_ffiFFI

/// Speed and altitude that times, fuel and winds are worked out for.
struct PlannedCruise: Codable, Equatable {
    let knots: Double
    /// `nil` for a level of `VFR`, which names no altitude.
    let altitudeFt: Int?

    /// What the cruise written in `plan` means.
    init?(writtenIn plan: IcaoFlightPlan) {
        self.init(speed: plan.cruisingSpeed, level: plan.cruisingLevel)
    }

    init?(speed: CruisingSpeed, level: CruisingLevel) {
        let written = WrittenCruise(cruisingSpeed: speed, cruisingLevel: level)
        guard let planned: Self = Self.ask(written, flightdeck_fpl_planned_cruise_json) else { return nil }
        self = planned
    }

    init(knots: Double, altitudeFt: Int?) {
        self.knots = knots
        self.altitudeFt = altitudeFt
    }

    /// Writes the cruise into `plan`. What has not changed keeps the form it was written in.
    func write(into plan: inout IcaoFlightPlan, isAltitudeChosen: Bool) {
        let request = Replanned(
            written: WrittenCruise(cruisingSpeed: plan.cruisingSpeed, cruisingLevel: plan.cruisingLevel),
            planned: self,
            isAltitudeChosen: isAltitudeChosen
        )
        guard let written: WrittenCruise = Self.ask(request, flightdeck_fpl_write_cruise_json) else { return }
        plan.cruisingSpeed = written.cruisingSpeed
        plan.cruisingLevel = written.cruisingLevel
    }

    private struct WrittenCruise: Codable {
        let cruisingSpeed: CruisingSpeed
        let cruisingLevel: CruisingLevel
    }

    private struct Replanned: Encodable {
        let written: WrittenCruise
        let planned: PlannedCruise
        let isAltitudeChosen: Bool
    }

    private static func ask<Request: Encodable, Answer: Decodable>(
        _ request: Request,
        _ entry: (UnsafePointer<CChar>?) -> FlightDeckByteBuffer
    ) -> Answer? {
        guard let json = FlightPlanRustBridge.encodeUtf8(request) else { return nil }
        let data = json.withCString { FlightPlanRustBridge.takeBuffer(entry($0)) }
        return try? JSONDecoder().decode(Answer.self, from: data)
    }
}
