import flightdeck_ffiFFI
import Foundation

/// A kind of data the pilot can keep on the device, whoever publishes it.
public enum OfflineProduct: String, Codable, CaseIterable, Sendable {
    case vfrCharts, terminalCharts, ifrCharts, plates, terrain
}

/// Where data is wanted. Points are latitude and longitude in degrees.
public enum OfflinePlace: Hashable, Sendable {
    /// A part of the world, by its identifier in ``OfflineNamedArea``.
    case named(String)
    case around(centre: [Double], radiusNm: Double)
    /// The corridor of a planned route: its path, and its airports with the alternates.
    case route(places: [[Double]], airports: [[Double]])

    private struct OutlineRequest: Encodable { let place: OfflinePlace }

    /// How it looks on a map.
    public func outline() -> CoverageOutline {
        RustAnswer.decode(OutlineRequest(place: self), through: flightdeck_offline_outline_json) ?? CoverageOutline()
    }
}

/// One entry of the pilot's list of areas.
public struct OfflineArea: Codable, Hashable, Identifiable, Sendable {
    public let id: String
    /// Name to show.
    public var title: String
    public var place: OfflinePlace
    /// When it is no longer wanted, seconds since 1970; `nil` for good.
    public var untilS: Double?
    /// The plan it came with. The area of a changed route takes its place. `nil` when the pilot added it.
    public internal(set) var planId: String?
    /// `true` when it came with its plan and the pilot never asked for it.
    var cameByItself: Bool?

    public init(id: String, title: String, place: OfflinePlace, until: Date? = nil) {
        self.id = id
        self.title = title
        self.place = place
        untilS = until?.timeIntervalSince1970
    }

    /// Whether its time is over at `date`.
    public func hasEnded(at date: Date) -> Bool { untilS.map { $0 < date.timeIntervalSince1970 } ?? false }
}

/// What the pilot keeps on the device: products, and the areas they are kept for.
public struct OfflineChoice: Codable, Equatable, Sendable {
    public var products: Set<OfflineProduct>
    public var areas: [OfflineArea]

    public init(products: Set<OfflineProduct> = [], areas: [OfflineArea] = []) {
        self.products = products
        self.areas = areas
    }
}

/// The files that belong to a choice, as `flightdeck-map` works them out; see `offline/plan.rs`.
public struct OfflinePlan: Decodable, Equatable, Sendable {
    /// A published file that is wanted.
    public struct File: Decodable, Equatable, Sendable {
        public let key: String
        public let product: OfflineProduct
        /// Identifiers of the areas it is wanted for; empty when only the pilot asks for it.
        public let areas: [String]
        /// Whether all of it is wanted, and not only the part within its areas.
        public let whole: Bool
        public let installed: Bool
    }

    /// One product within one area.
    public struct Product: Decodable, Equatable, Sendable {
        public let product: OfflineProduct
        /// Files that cover the area; none when nobody publishes the product there.
        public let keys: [String]
        public let bytes: Int64
        public let missingBytes: Int64
    }

    /// What one area needs.
    public struct Area: Decodable, Equatable, Sendable {
        public let id: String
        /// Whether its time is over, so that it needs nothing.
        public let ended: Bool
        /// Whether this version of the app can read it.
        public let known: Bool
        public let products: [Product]
        public let bytes: Int64
        public let missingBytes: Int64
    }

    public internal(set) var files: [File] = []
    public internal(set) var areas: [Area] = []
    /// Keys of the files that came with an area and that nothing asks for any more.
    public internal(set) var unneeded: [String] = []
    public internal(set) var bytes: Int64 = 0
    public internal(set) var missingBytes: Int64 = 0

    /// A published file, as the rule wants to know it.
    struct Published: Encodable {
        let key: String
        let product: OfflineProduct
        let bytes: Int64
        let boxes: [[Double]]
        let states: [String]
        let installed: Bool
        let cameWithArea: Bool
    }

    private struct Request: Encodable {
        struct Choice: Encodable {
            let products: [OfflineProduct]
            let areas: [OfflineArea]
            let kept: [String]
        }
        let choice: Choice
        let published: [Published]
        let nowS: Double
    }

    /// The plan without a file, which removes nothing either.
    static let nothing = OfflinePlan()

    private init() {}

    /// Works out the files for `choice` and for those in `kept`, which the pilot chose one by one.
    init?(choice: OfflineChoice, kept: Set<String>, published: [Published], now: Date) {
        let request = Request(
            choice: Request.Choice(products: Array(choice.products), areas: choice.areas, kept: Array(kept)),
            published: published, nowS: now.timeIntervalSince1970
        )
        guard let plan: Self = RustAnswer.decode(request, through: flightdeck_offline_plan_json) else { return nil }
        self = plan
    }
}

/// A part of the world that can be chosen by name.
public struct OfflineNamedArea: Decodable, Identifiable, Hashable, Sendable {
    /// For example `us`, `us-northeast`, `us-nj` or `eu-de`.
    public let id: String
    public let title: String
    /// Heading to list it under.
    public let group: String
    /// Postal codes of the states it consists of; empty outside the United States.
    public let states: [String]
    /// Boxes that enclose it: west, south, east, north.
    public let boxes: [[Double]]

    private struct Request: Encodable { let text: String }

    /// Areas that answer to `text`, in the order to show them; all of them when it is empty.
    public static func matching(_ text: String) -> [OfflineNamedArea] {
        RustAnswer.decode(Request(text: text), through: flightdeck_offline_areas_json) ?? []
    }
}

/// Asks a function of the Rust library that takes and gives JSON.
enum RustAnswer {
    static func decode<Answer: Decodable>(
        _ request: some Encodable, through call: (UnsafePointer<CChar>?) -> FlightDeckByteBuffer
    ) -> Answer? {
        guard let json = try? JSONEncoder().encode(request) else { return nil }
        return decode(String(decoding: json, as: UTF8.self).withCString { call($0) })
    }

    static func decode<Answer: Decodable>(_ buffer: FlightDeckByteBuffer) -> Answer? {
        try? JSONDecoder().decode(Answer.self, from: take(buffer))
    }

    /// The bytes of an answer, which is given back to the library.
    static func take(_ buffer: FlightDeckByteBuffer) -> Data {
        defer { flightdeck_byte_buffer_free(buffer) }
        guard let bytes = buffer.ptr, buffer.len > 0 else { return Data() }
        return Data(bytes: bytes, count: buffer.len)
    }
}

extension OfflinePlace: Codable {
    private enum Keys: String, CodingKey { case kind, area, centre, radiusNm, places, airports }
    private enum Kind: String, Codable { case named, around, route }

    public init(from decoder: any Decoder) throws {
        let values = try decoder.container(keyedBy: Keys.self)
        switch try values.decode(Kind.self, forKey: .kind) {
        case .named:
            self = .named(try values.decode(String.self, forKey: .area))
        case .around:
            self = .around(
                centre: try values.decode([Double].self, forKey: .centre),
                radiusNm: try values.decode(Double.self, forKey: .radiusNm)
            )
        case .route:
            self = .route(
                places: try values.decode([[Double]].self, forKey: .places),
                airports: try values.decode([[Double]].self, forKey: .airports)
            )
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var values = encoder.container(keyedBy: Keys.self)
        switch self {
        case .named(let area):
            try values.encode(Kind.named, forKey: .kind)
            try values.encode(area, forKey: .area)
        case .around(let centre, let radiusNm):
            try values.encode(Kind.around, forKey: .kind)
            try values.encode(centre, forKey: .centre)
            try values.encode(radiusNm, forKey: .radiusNm)
        case .route(let places, let airports):
            try values.encode(Kind.route, forKey: .kind)
            try values.encode(places, forKey: .places)
            try values.encode(airports, forKey: .airports)
        }
    }
}
