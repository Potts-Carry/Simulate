import Foundation

/// Speed and level as they are written in Item 15.
public struct WrittenCruise: Codable, Sendable, Equatable {
    public let cruisingSpeed: CruisingSpeed
    public let cruisingLevel: CruisingLevel
}

/// What the text of a flight plan says about the flight besides its route.
public struct ImportedFlight: Codable, Sendable, Equatable {
    /// The alternates that Item 16 names.
    public struct Alternates: Codable, Sendable, Equatable {
        public let places: [AerodromeLocation]
        public let details: String?
        public let unread: [String]
    }

    public let cruisingSpeed: CruisingSpeed?
    public let cruisingLevel: CruisingLevel?
    /// `nil` for text that holds only a route.
    public let alternates: Alternates?
    /// Numbers with units that do not go into the plan, such as a fuel flow.
    public let unused: [String]
}
