import FlightDeckKit
import SwiftUI

/// Names of airspace and advisories, drawn last on a plate so that nothing crosses them.
struct PadProfileNames {
    private struct Placed {
        let text: GraphicsContext.ResolvedText
        let plate: CGRect
        let tint: Color
        /// Top of the shape, for a name that does not lie in it.
        let leadsTo: CGPoint?
    }

    let scale: PadProfileScale
    let track: [PlanProfile.TrackPoint]
    private var placed: [Placed] = []

    init(scale: PadProfileScale, track: [PlanProfile.TrackPoint]) {
        self.scale = scale
        self.track = track
    }

    /// Writes the first of the names that fits into one of the outlines.
    mutating func add(
        _ names: [String], in outlines: [PlanProfile.Outline], tint: Color, context: GraphicsContext
    ) {
        for name in names {
            let (text, size) = resolve(name, tint: tint, in: context)
            let plate = outlines.flatMap { scale.rooms(for: size, in: $0) }.first(where: isFree)
            guard let plate else { continue }
            placed.append(Placed(text: text, plate: plate, tint: tint, leadsTo: nil))
            return
        }
    }

    /// Writes a name at the start of an area, where it may be longer than the area, as low as it can.
    mutating func label(_ name: String, in shape: CGRect, tint: Color, context: GraphicsContext) {
        let (text, size) = resolve(name, tint: tint, in: context)
        let left = min(max(shape.minX + 4, scale.plot.minX), scale.plot.maxX - size.width)
        let plates = stride(from: shape.maxY - size.height - 4, through: shape.minY + 4, by: -8).map {
            CGRect(origin: CGPoint(x: left, y: $0), size: size)
        }
        guard let plate = plates.first(where: isFree) else { return }
        placed.append(Placed(text: text, plate: plate, tint: tint, leadsTo: nil))
    }

    /// Writes a name over a shape that must not go unnoticed, however small it is.
    mutating func point(_ name: String, to outlines: [PlanProfile.Outline], tint: Color, context: GraphicsContext) {
        let shape = scale.shape(outlines).boundingRect
        guard !shape.isNull else { return }
        let (text, size) = resolve(name, tint: tint, in: context)
        let left = min(max(shape.midX - size.width / 2, scale.plot.minX), scale.plot.maxX - size.width)
        let highest = max(shape.minY - 6 - size.height, scale.plot.minY)
        let plates = stride(from: highest, through: scale.plot.minY, by: -8).map {
            CGRect(origin: CGPoint(x: left, y: $0), size: size)
        }
        guard let plate = plates.first(where: isFree) ?? plates.first else { return }
        placed.append(Placed(text: text, plate: plate, tint: tint, leadsTo: CGPoint(x: shape.midX, y: shape.minY)))
    }

    func draw(in context: GraphicsContext) {
        for name in placed {
            if let point = name.leadsTo {
                context.stroke(
                    Path { $0.addLines([CGPoint(x: point.x, y: name.plate.maxY), point]) },
                    with: .color(name.tint.opacity(0.7)), lineWidth: 1
                )
            }
            context.fill(Path(roundedRect: name.plate, cornerRadius: 4), with: .color(.padSky.opacity(0.9)))
            context.draw(name.text, at: CGPoint(x: name.plate.midX, y: name.plate.midY))
        }
    }

    private func resolve(
        _ name: String, tint: Color, in context: GraphicsContext
    ) -> (GraphicsContext.ResolvedText, CGSize) {
        let text = context.resolve(Text(name).font(.caption2.weight(.semibold)).foregroundStyle(tint))
        let size = text.measure(in: CGSize(width: 400, height: 40))
        return (text, CGSize(width: size.width + 10, height: size.height + 4))
    }

    /// True when a plate covers neither another name nor the planned path.
    private func isFree(_ plate: CGRect) -> Bool {
        let covered = plate.insetBy(dx: -3, dy: -3)
        return !placed.contains { $0.plate.intersects(covered) }
            && !stride(from: covered.minX, through: covered.maxX, by: 4).contains { x in
                PadProfileMath.altitude(track, at: scale.distance(at: x))
                    .map { (covered.minY...covered.maxY).contains(scale.y($0)) } ?? false
            }
    }
}

/// What lies at a point the pilot touched, by name, so that it stays marked when new weather
/// changes the profile.
struct PadProfilePick {
    private let airspaces: [(id: String, shelf: Int?)]
    private let hazards: [String]

    /// `nil` where there is neither airspace nor an advisory.
    init?(at point: CGPoint, in profile: PlanProfile, scale: PadProfileScale) {
        func holds(_ outlines: [PlanProfile.Outline]) -> Bool { scale.shape(outlines).contains(point) }
        func isNear(_ outlines: [PlanProfile.Outline]) -> Bool {
            let shape = scale.shape(outlines).boundingRect
            guard !shape.isNull else { return false }
            return shape.insetBy(
                dx: min((shape.width - PadStyle.target) / 2, 0), dy: min((shape.height - PadStyle.target) / 2, 0)
            ).contains(point)
        }
        airspaces = profile.airspaces.compactMap { airspace in
            let shelf = airspace.shelves.firstIndex { holds($0.shape) }
                ?? (airspace.isSmall(on: scale) ? airspace.shelves.firstIndex { isNear($0.shape) } : nil)
            guard shelf != nil || holds(airspace.shape.inCorridor) else { return nil }
            return (airspace.id, shelf)
        }
        let distanceNm = scale.distance(at: point.x)
        hazards = profile.hazards.filter {
            $0.isAtSurface
                ? ($0.startNm...max($0.endNm, $0.startNm)).contains(distanceNm)
                : holds($0.shape.onPath) || holds($0.shape.inCorridor)
        }
        .map(\.id)
        if airspaces.isEmpty, hazards.isEmpty { return nil }
    }

    struct Airspace: Identifiable {
        let airspace: PlanProfile.Airspace
        /// The sector, or `nil` for a part of the airspace beside the path.
        let shelf: PlanProfile.Airspace.Shelf?
        var id: String { airspace.id }
    }

    func airspaces(in profile: PlanProfile) -> [Airspace] {
        airspaces.compactMap { picked in
            profile.airspaces.first { $0.id == picked.id }.map { airspace in
                let shelf = picked.shelf.flatMap { airspace.shelves.indices.contains($0) ? airspace.shelves[$0] : nil }
                return Airspace(airspace: airspace, shelf: shelf)
            }
        }
    }

    func hazards(in profile: PlanProfile) -> [PlanProfile.Hazard] {
        profile.hazards.filter { hazards.contains($0.id) }
    }
}

extension PlanProfile.Airspace {
    var tint: Color {
        switch classCode.uppercased() {
        case "B": .padClassB
        case "C": .padClassC
        case "D": .padClassD
        case "P", "TFR": PadTheme.warning
        default: PadTheme.caution
        }
    }

    /// Areas to stay out of.
    var isRestriction: Bool { ["P", "TFR"].contains(classCode.uppercased()) }

    /// The designator where the name begins with one, such as P-75.
    var shortName: String {
        let first = name.prefix { $0 != " " }
        return first.contains(where: \.isNumber) ? String(first) : name
    }

    /// The name without its class, such as CALDWELL. Several class D areas often lie side by side,
    /// so the class alone would not tell them apart.
    var placeName: String { name.components(separatedBy: " CLASS ").first ?? name }

    var kind: String { PadAirspaceWords.kind(classCode: classCode, localType: localType) }

    /// All of it, on the path or beside it.
    var outlines: [PlanProfile.Outline] { shape.onPath.isEmpty ? shape.inCorridor : shape.onPath }

    /// True when it is too small to be hit exactly with a finger.
    func isSmall(on scale: PadProfileScale) -> Bool {
        let size = scale.shape(outlines).boundingRect.size
        return min(size.width, size.height) < PadStyle.target
    }
}
