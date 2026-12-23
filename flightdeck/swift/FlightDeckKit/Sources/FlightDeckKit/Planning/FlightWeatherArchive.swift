import CryptoKit
import Foundation

/// Keeps the last received flight weather on the device, so a plan made on the ground still shows
/// its weather, with its age, after a restart without a connection.
struct FlightWeatherArchive: Sendable {
    struct Entry: Codable, Equatable, Sendable {
        let receipt: WeatherReceipt
        let file: String
    }

    /// Older weather says nothing about a flight that is still ahead.
    static let keepFor: TimeInterval = 12 * 3_600

    let directory: URL

    static func standard() -> FlightWeatherArchive? {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first.map {
            FlightWeatherArchive(directory: $0.appendingPathComponent("FlightWeather", isDirectory: true))
        }
    }

    func save(_ receipt: WeatherReceipt, _ data: Data) throws {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        AeroChartTileProxy.markExcludedFromBackup(directory)
        let entry = Entry(receipt: receipt, file: Self.fileName(for: receipt))
        try data.write(to: directory.appendingPathComponent(entry.file), options: .atomic)
        try JSONEncoder().encode(entry)
            .write(to: directory.appendingPathComponent(entry.file + ".json"), options: .atomic)
    }

    /// Copies from these addresses, oldest first, so newer ones replace them on reading. Removes
    /// every copy that is too old.
    func load(_ addresses: Set<String>, now: Date = Date()) -> [(WeatherReceipt, Data)] {
        let files = (try? FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)) ?? []
        var kept: [(WeatherReceipt, Data)] = []
        for file in files where file.pathExtension == "json" {
            guard let entry = try? JSONDecoder().decode(Entry.self, from: Data(contentsOf: file)) else { continue }
            let payload = directory.appendingPathComponent(entry.file)
            guard now.timeIntervalSince(entry.receipt.fetchedAt) < Self.keepFor else {
                try? FileManager.default.removeItem(at: payload)
                try? FileManager.default.removeItem(at: file)
                continue
            }
            if addresses.contains(entry.receipt.url), let data = try? Data(contentsOf: payload) {
                kept.append((entry.receipt, data))
            }
        }
        return kept.sorted { $0.0.fetchedAt < $1.0.fetchedAt }
    }

    private static func fileName(for receipt: WeatherReceipt) -> String {
        let digest = SHA256.hash(data: Data(receipt.url.utf8)).prefix(8)
        return "\(receipt.product.rawValue)-" + digest.map { String(format: "%02x", $0) }.joined()
    }
}
