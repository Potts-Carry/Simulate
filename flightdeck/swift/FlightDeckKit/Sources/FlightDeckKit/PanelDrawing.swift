import Foundation

extension PanelGuidanceSummary {
    /// One WGS-84 sample, clamped to terrain by the renderer.
    public struct Sample: Decodable, Equatable, Sendable {
        public let lat: Double
        public let lon: Double
    }

    /// The two sides meet at the selected fix.
    public struct Course: Decodable, Equatable, Sendable {
        public let inbound: [Sample]
        public let outbound: [Sample]
    }

    /// The panel may confirm a hold without enough information to draw it.
    public struct Hold: Decodable, Equatable, Sendable {
        public let fix: Point
        public let text: String
        public let label: String
        public let stale: Bool
        public let track: [Sample]?
    }
}

extension FlightDeckController {
    /// The unique row in this edition of the local route identified by Rust.
    public func holdingPoint(_ hold: PanelGuidanceSummary.Hold, in points: [FlightPlanWaypoint]) -> UUID? {
        guard hold.fix.hasCoords,
              let index = panelDecision(
                  local: points, history: [], manual: false, automatic: false, holdRow: hold.fix
              )?.index,
              points.indices.contains(index) else { return nil }
        return points[index].id
    }
}

/// A single value for the Metal ground tracks and their projected captions.
public struct PanelMapDrawing: Equatable, Sendable {
    public struct Line: Equatable, Sendable {
        public let name: String
        public let points: [PanelGuidanceSummary.Sample]
        public let dashed: Bool
        public let stale: Bool
    }

    public struct Label: Equatable, Sendable {
        public let fix: PanelGuidanceSummary.Point
        public let text: String
        public let stale: Bool
    }

    /// The age text can advance without repacking a line.
    public struct Paths: Equatable, Sendable {
        public fileprivate(set) var dimRoute = false
        public fileprivate(set) var lines: [Line] = []
    }

    public private(set) var paths = Paths()
    public private(set) var labels: [Label] = []

    public init(_ state: PanelGuidanceSummary = PanelGuidanceSummary()) {
        if let obs = state.obs, let fix = state.fix, let text = state.label {
            paths.dimRoute = true
            paths.lines.append(Line(name: "obs:in", points: obs.inbound, dashed: false, stale: state.stale))
            paths.lines.append(Line(name: "obs:out", points: obs.outbound, dashed: true, stale: state.stale))
            labels.append(Label(fix: fix, text: text, stale: state.stale))
        }
        if let hold = state.hold, hold.fix.hasCoords {
            if let track = hold.track {
                paths.lines.append(Line(name: "panel:hold", points: track, dashed: true, stale: hold.stale))
            }
            labels.append(Label(fix: hold.fix, text: hold.label, stale: hold.stale))
        }
    }
}
