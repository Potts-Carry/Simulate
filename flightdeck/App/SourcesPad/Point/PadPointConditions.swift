import FlightDeckKit
import Foundation
import Observation

/// Weather reports and notices of the airport on the sheet.
@MainActor
@Observable
final class PadPointConditions {
    private(set) var weather: AirportWeatherSnapshot?
    private(set) var isLoadingWeather = false
    /// The last request brought nothing. The report shown, if any, is from an earlier one.
    private(set) var weatherFailed = false
    private(set) var notices: FacilityNotamSummaryModel?
    private(set) var isLoadingNotices = false

    private var ident: String?

    func load(_ ident: String?, from controller: FlightDeckController) async {
        if ident != self.ident {
            weather = nil
            weatherFailed = false
            isLoadingWeather = false
            notices = nil
            isLoadingNotices = false
            self.ident = ident
        }
        controller.setInspectedNoticeFacility(ident)
        guard let ident else { return }
        notices = controller.facilityNotams(for: ident)
        async let reports: Void = refreshWeather()
        async let list: Void = refreshNotices(from: controller)
        _ = await (reports, list)
    }

    func refreshWeather() async {
        guard let ident else { return }
        isLoadingWeather = true
        let received = await AirportWeatherSnapshot.fetch(stationCode: ident)
        guard self.ident == ident, !Task.isCancelled else { return }
        isLoadingWeather = false
        weatherFailed = received == nil
        if let received { weather = received }
    }

    private func refreshNotices(from controller: FlightDeckController) async {
        guard let ident else { return }
        let arguments = ProcessInfo.processInfo.arguments
        guard !arguments.contains("--offline"), !arguments.contains("--skip-background-sync") else { return }
        isLoadingNotices = true
        await controller.runNoticeSyncCycle(online: true)
        guard self.ident == ident, !Task.isCancelled else { return }
        isLoadingNotices = false
        notices = controller.facilityNotams(for: ident)
    }
}

extension AirportWeatherSnapshot {
    /// Nil also stands for a category that the report does not allow to work out.
    var category: WeatherCategory? {
        WeatherCategory(rawValue: flightCategory.trimmingCharacters(in: .whitespacesAndNewlines).lowercased())
    }

    /// When the station made the report. It carries only the day of the month and the time.
    func observedAt(now: Date = Date()) -> Date? {
        guard let match = rawMetar.firstMatch(of: /\b(\d{2})(\d{2})(\d{2})Z\b/),
              let day = Int(match.1), let hour = Int(match.2), let minute = Int(match.3) else { return nil }
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        var parts = calendar.dateComponents([.year, .month], from: now)
        (parts.day, parts.hour, parts.minute) = (day, hour, minute)
        guard let date = calendar.date(from: parts) else { return nil }
        return date > now.addingTimeInterval(3_600) ? calendar.date(byAdding: .month, value: -1, to: date) : date
    }
}
