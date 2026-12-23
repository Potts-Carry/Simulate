import FlightDeckKit
import Foundation

extension PadFilingModel {
    var departureDate: Date? {
        record?.plan.departureSchedule.departureUtcUnix.map { Date(timeIntervalSince1970: TimeInterval($0)) }
    }

    func adoptSchedule(of record: FlightPlanRecord) {
        let schedule = record.plan.departureSchedule
        let date = schedule.departureUtcUnix.map { Date(timeIntervalSince1970: TimeInterval($0)) }
        zone = PadFilingZone(
            label: schedule.tzLabel, offsetMinutes: Int(schedule.tzOffsetMinutes), at: date ?? Date()
        )
        activationTime = date ?? Date()
    }

    func setDeparture(_ date: Date) {
        send(
            .setLocalDeparture(
                dateMmddyyyy: Self.text(date, "MM/dd/yyyy", zone.timeZone),
                hhmm: Self.text(date, "HHmm", zone.timeZone),
                tzOffsetMinutes: Int32(zone.timeZone.secondsFromGMT(for: date) / 60),
                tzLabel: zone.identifier
            ),
            touching: .departureTime
        )
    }

    /// Departure `minutes` from now, on the next whole minute.
    func setDeparture(minutesFromNow minutes: Int) {
        let time = Date().timeIntervalSince1970 + Double(minutes) * 60
        setDeparture(Date(timeIntervalSince1970: (time / 60).rounded(.up) * 60))
    }

    /// Shows and enters the time in another zone. The departure stays at the same moment.
    func use(_ zone: PadFilingZone) {
        guard zone != self.zone else { return }
        self.zone = zone
        if let departureDate { setDeparture(departureDate) }
    }

    /// Zone of the departure airport. The database holds no time zones, so it comes from the
    /// longitude and does not know about daylight saving.
    var departureAirportZone: PadFilingZone? {
        guard let airport = record?.plan.departure?.icaoString,
              let identifier = controller.estimatedDepartureTimezoneIdentifier(forAirport: airport) else { return nil }
        return PadFilingZone(identifier: identifier, name: "\(airport), from its longitude")
    }

    private static func text(_ date: Date, _ pattern: String, _ timeZone: TimeZone) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = timeZone
        formatter.dateFormat = pattern
        return formatter.string(from: date)
    }

    // MARK: Time en route and fuel

    /// The plan as the Route page works it out, with the forecast winds. Another saved plan has
    /// none, because only the active one is on the map.
    func plannedLog(for slot: PlanSlotId = .active) -> NavLog? {
        isAuthoritative ? controller.planEvaluation(for: slot)?.log : nil
    }

    /// Time en route along the planned route.
    var plannedMinutesEnRoute: Int? {
        plannedLog().map { max(Int(($0.eteS / 60).rounded()), 1) }
    }

    /// Fuel left after landing. Rust reports a reserve that is too small as an issue.
    var reserveSummary: String? {
        if let fuel = plannedLog()?.fuel, let left = fuel.landingEnduranceMin {
            let reserve = PadFormat.duration(fuel.reserveMin * 60)
            return "\(PadFormat.duration(left * 60)) left after taxi and flight; the reserve is \(reserve)"
        }
        guard let plan = record?.plan, let fuel = plan.supplementary.fuelEndurance, let flight = plan.totalEet,
              fuel.totalMinutes >= flight.totalMinutes else { return nil }
        return "\(PadFormat.duration(Double(fuel.totalMinutes - flight.totalMinutes) * 60)) more than the time en route"
    }
}
