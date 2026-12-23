import Foundation

/// A place or airspace that was found before.
struct PadRecentSearch: Codable, Identifiable, Equatable {
    enum Kind: String, Codable { case point = "nav", airspace }

    private static let key = "flightdeck.pad.recentMapSearches.v1"
    private static let limit = 8

    let title: String
    let subtitle: String
    let kind: Kind
    let query: String

    var id: String { "\(kind.rawValue)|\(query)" }

    static func all() -> [PadRecentSearch] {
        UserDefaults.standard.data(forKey: key)
            .flatMap { try? JSONDecoder().decode([PadRecentSearch].self, from: $0) } ?? []
    }

    func remember() {
        let others = Self.all().filter { $0.id != id }
        guard let data = try? JSONEncoder().encode([self] + others.prefix(Self.limit - 1)) else { return }
        UserDefaults.standard.set(data, forKey: Self.key)
    }

    static func clear() { UserDefaults.standard.removeObject(forKey: key) }
}
