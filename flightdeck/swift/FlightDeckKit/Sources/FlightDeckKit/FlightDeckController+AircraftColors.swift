import Foundation

/// An aircraft has the same paint on every flight, so the colors of a saved aircraft and of its
/// flight plan are one value that can be edited in either place.
extension FlightDeckController {
    /// Change that gives `record` the colors of its saved aircraft, or nil when there is nothing to
    /// change. A filed plan keeps what was filed.
    public func aircraftColorChange(for record: FlightPlanRecord) -> FlightPlanFormAction? {
        guard record.filing == .draft, let aircraft = savedAircraft(of: record) else { return nil }
        let colors = aircraft.sar.colorAndMarkings
        guard !colors.isEmpty, colors != record.plan.supplementary.colorAndMarkings else { return nil }
        return .setAircraftColor(colors)
    }

    /// Stores the colors in `record` with its saved aircraft.
    public func saveAircraftColors(of record: FlightPlanRecord) throws {
        let colors = record.plan.supplementary.colorAndMarkings
        guard !colors.isEmpty, var aircraft = savedAircraft(of: record),
              aircraft.sar.colorAndMarkings != colors else { return }
        aircraft.sar.colorAndMarkings = colors
        userVehicles = try FplBridge.upsertVehicle(baseDir: fplStoreBaseDir, vehicle: aircraft)
        markDocSyncDirty("fleet")
    }

    private func savedAircraft(of record: FlightPlanRecord) -> UserVehicle? {
        userVehicles.first { $0.id == record.aircraftId }
    }
}
