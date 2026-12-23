import FlightDeckKit
import SwiftUI

/// Places distances and altitudes on a chart.
struct PadProfileScale {
    let plot: CGRect
    let lengthNm: Double
    let floorFt: Double
    let topFt: Double
    private let textScale: CGFloat

    /// `textScale` is the size of the chart's text relative to the default. The margins that hold the
    /// altitudes and the names of the points grow with it.
    init(size: CGSize, textScale: CGFloat, lengthNm: Double, floorFt: Double, topFt: Double) {
        let margin = CGSize(width: 10 + 42 * textScale, height: 28 * textScale)
        plot = CGRect(
            x: margin.width, y: 12,
            width: max(size.width - margin.width - 12, 1), height: max(size.height - margin.height - 12, 1)
        )
        self.textScale = textScale
        self.lengthNm = max(lengthNm, 0.1)
        self.floorFt = floorFt
        self.topFt = max(topFt, floorFt + 500)
    }

    func x(_ distanceNm: Double) -> CGFloat {
        plot.minX + plot.width * min(max(distanceNm / lengthNm, 0), 1)
    }

    func y(_ altitudeFt: Double) -> CGFloat {
        plot.maxY - plot.height * min(max((altitudeFt - floorFt) / (topFt - floorFt), 0), 1)
    }

    func distance(at x: CGFloat) -> Double {
        min(max((x - plot.minX) / plot.width, 0), 1) * lengthNm
    }

    func path(_ points: [(Double, Double)]) -> Path {
        Path { path in
            path.addLines(points.map { CGPoint(x: x($0.0), y: y($0.1)) })
        }
    }

    func shape(_ outlines: [PlanProfile.Outline]) -> Path {
        Path { path in
            for outline in outlines where outline.floor.contains(where: { $0.altitudeFt < topFt }) {
                path.addLines((outline.ceiling + outline.floor.reversed()).map {
                    CGPoint(x: x($0.distanceNm), y: y($0.altitudeFt))
                })
                path.closeSubpath()
            }
        }
    }

    /// Places from left to right where a plate of this size lies inside the shape.
    func rooms(for size: CGSize, in outline: PlanProfile.Outline) -> [CGRect] {
        guard let first = outline.ceiling.first, let last = outline.ceiling.last else { return [] }
        let margin: CGFloat = 4
        let start = x(first.distanceNm) + margin
        let end = x(last.distanceNm) - margin - size.width
        guard end >= start else { return [] }
        return stride(from: start, through: end, by: max((end - start) / 12, 1)).compactMap { left in
            let ceiling = heights(of: outline.ceiling, from: left, to: left + size.width).max()
            let floor = heights(of: outline.floor, from: left, to: left + size.width).min()
            guard let ceiling, let floor, floor - ceiling >= size.height + margin * 2 else { return nil }
            return CGRect(origin: CGPoint(x: left, y: ceiling + margin), size: size)
        }
    }

    private func heights(of edge: [PlanProfile.Point], from left: CGFloat, to right: CGFloat) -> [CGFloat] {
        let (start, end) = (distance(at: left), distance(at: right))
        let points = edge.map { ($0.distanceNm, $0.altitudeFt) }
        let ends = [start, end].compactMap { PadProfileMath.interpolate(points, at: $0) }
        return (ends + points.filter { $0.0 > start && $0.0 < end }.map(\.1)).map(y)
    }

    func drawGrid(in context: GraphicsContext) {
        let step = PadProfileMath.step(for: topFt - floorFt)
        for altitude in stride(from: (floorFt / step).rounded(.up) * step, through: topFt, by: step) {
            let y = y(altitude)
            context.stroke(
                Path { $0.addLines([CGPoint(x: plot.minX, y: y), CGPoint(x: plot.maxX, y: y)]) },
                with: .color(.padLine.opacity(0.6)), lineWidth: 0.5
            )
            context.draw(
                Text(Int(altitude).formatted(.number.locale(Locale(identifier: "en_US"))))
                    .font(.caption2.monospacedDigit()).foregroundStyle(.secondary),
                at: CGPoint(x: plot.minX - 6, y: y), anchor: .trailing
            )
        }
    }

    /// Solid, so that nothing drawn before it shows below the ground.
    func drawGround(_ terrain: [(Double, Double)], in context: GraphicsContext) {
        context.fill(ground(terrain), with: .linearGradient(
            Gradient(colors: [.padGround, .padGroundDeep]),
            startPoint: CGPoint(x: 0, y: plot.minY), endPoint: CGPoint(x: 0, y: plot.maxY)
        ))
    }

    func ground(_ terrain: [(Double, Double)]) -> Path {
        guard let first = terrain.first, let last = terrain.last, terrain.count >= 2 else { return Path() }
        var ground = path(terrain)
        ground.addLine(to: CGPoint(x: x(last.0), y: plot.maxY))
        ground.addLine(to: CGPoint(x: x(first.0), y: plot.maxY))
        ground.closeSubpath()
        return ground
    }

    /// Names under the chart, leaving out those that would touch the one before.
    func drawPoints(_ points: [(name: String, distanceNm: Double)], in context: GraphicsContext) {
        var free = -CGFloat.infinity
        for (index, point) in points.enumerated() {
            let x = x(point.distanceNm)
            context.stroke(
                Path { $0.addLines([CGPoint(x: x, y: plot.minY), CGPoint(x: x, y: plot.maxY)]) },
                with: .color(.padLine.opacity(0.8)), style: StrokeStyle(lineWidth: 0.5, dash: [2, 4])
            )
            let name = context.resolve(Text(point.name).font(.caption2.monospacedDigit()).foregroundStyle(.secondary))
            let width = name.measure(in: plot.size).width
            let centre = min(max(x, plot.minX + width / 2), plot.maxX - width / 2)
            let isLast = index == points.count - 1
            // The destination is always named, so the points just before it give way.
            let limit = isLast ? .infinity : plot.maxX - 48 * textScale
            guard isLast || (centre - width / 2 > free && centre + width / 2 < limit) else { continue }
            context.draw(name, at: CGPoint(x: centre, y: plot.maxY + 14 * textScale))
            free = centre + width / 2 + 8
        }
    }
}

enum PadProfileMath {
    static func altitude(_ track: [PlanProfile.TrackPoint], at distanceNm: Double) -> Double? {
        interpolate(track.map { ($0.distanceNm, $0.altitudeFt) }, at: distanceNm)
    }

    static func elevation(_ terrain: [PlanTerrainSample], at distanceNm: Double) -> Double? {
        interpolate(terrain.map { ($0.distanceNm, $0.elevationFt) }, at: distanceNm)
    }

    /// Value between the two nearest points, or the end value just outside them.
    static func interpolate(_ points: [(x: Double, y: Double)], at x: Double) -> Double? {
        guard let after = points.firstIndex(where: { $0.x >= x }) else { return points.last?.y }
        guard after > 0 else { return points[after].y }
        let (low, high) = (points[after - 1], points[after])
        guard high.x > low.x else { return high.y }
        return low.y + (high.y - low.y) * (x - low.x) / (high.x - low.x)
    }

    /// Round step that gives about four grid lines.
    static func step(for span: Double) -> Double {
        [100, 200, 500, 1_000, 2_000, 5_000, 10_000].first { span / $0 <= 5 } ?? 20_000
    }

    /// Terrain without the stretches where none is known, which must not look like level ground.
    static func stretches(of terrain: [PlanTerrainSample], lengthNm: Double) -> [[PlanTerrainSample]] {
        let widest = max(lengthNm / 400, 0.25) * 1.5
        return terrain.reduce(into: []) { stretches, sample in
            if let last = stretches.last?.last, sample.distanceNm - last.distanceNm <= widest {
                stretches[stretches.count - 1].append(sample)
            } else {
                stretches.append([sample])
            }
        }
    }
}
