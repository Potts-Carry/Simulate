import FlightDeckKit
import SwiftUI

/// Places distances and altitudes on a chart.
struct PadProfileScale {
    let plot: CGRect
    let lengthNm: Double
    let floorFt: Double
    let topFt: Double

    init(size: CGSize, lengthNm: Double, floorFt: Double, topFt: Double) {
        plot = CGRect(x: 52, y: 12, width: max(size.width - 64, 1), height: max(size.height - 40, 1))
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

    func band(from startNm: Double, to endNm: Double, floorFt: Double, ceilingFt: Double) -> CGRect {
        CGRect(
            x: x(startNm), y: y(ceilingFt), width: max(x(endNm) - x(startNm), 2),
            height: max(y(floorFt) - y(ceilingFt), 2)
        )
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

    func drawGround(_ terrain: [(Double, Double)], in context: GraphicsContext) {
        guard let first = terrain.first, let last = terrain.last, terrain.count >= 2 else { return }
        var ground = path(terrain)
        ground.addLine(to: CGPoint(x: x(last.0), y: plot.maxY))
        ground.addLine(to: CGPoint(x: x(first.0), y: plot.maxY))
        ground.closeSubpath()
        context.fill(ground, with: .linearGradient(
            Gradient(colors: [.padGround, .padGround.opacity(0.55)]),
            startPoint: CGPoint(x: 0, y: plot.minY), endPoint: CGPoint(x: 0, y: plot.maxY)
        ))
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
            let limit = isLast ? .infinity : plot.maxX - 48
            guard isLast || (centre - width / 2 > free && centre + width / 2 < limit) else { continue }
            context.draw(name, at: CGPoint(x: centre, y: plot.maxY + 14))
            free = centre + width / 2 + 8
        }
    }
}

/// Names of the airspace and weather bands, drawn last on a plate so that nothing crosses them.
private struct PadBandNames {
    private var placed: [(text: GraphicsContext.ResolvedText, plate: CGRect)] = []

    /// Names a band when the name fits in it and does not cover another one.
    mutating func add(_ name: String, to band: CGRect, tint: Color, in context: GraphicsContext) {
        let text = context.resolve(Text(name).font(.caption2.weight(.semibold)).foregroundStyle(tint))
        let size = text.measure(in: CGSize(width: 400, height: 40))
        let plate = CGRect(x: band.minX + 4, y: band.minY + 4, width: size.width + 10, height: size.height + 4)
        guard plate.maxX <= band.maxX, plate.maxY <= band.maxY,
              !placed.contains(where: { $0.plate.intersects(plate) }) else { return }
        placed.append((text, plate))
    }

    func draw(in context: GraphicsContext) {
        for (text, plate) in placed {
            context.fill(Path(roundedRect: plate, cornerRadius: 4), with: .color(.padSky))
            context.draw(text, at: CGPoint(x: plate.midX, y: plate.midY))
        }
    }
}

/// Terrain, airspace, hazards, wind and the planned path.
struct PadPlanProfileChart: View {
    let evaluation: PlanEvaluation
    let terrain: [PlanTerrainSample]
    let showsWind: Bool
    @Binding var touchedNm: Double?

    var body: some View {
        GeometryReader { geometry in
            let scale = PadProfileScale(
                size: geometry.size, lengthNm: evaluation.log.distanceNm,
                floorFt: min(terrain.map(\.elevationFt).min() ?? 0, 0), topFt: evaluation.profile.topFt
            )
            Canvas { context, _ in draw(in: context, scale: scale) }
                .overlay { cursor(scale) }
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 8)
                        .onChanged { touchedNm = scale.distance(at: $0.location.x) }
                        .onEnded { _ in touchedNm = nil }
                )
                .simultaneousGesture(SpatialTapGesture().onEnded { tap in
                    touchedNm = touchedNm == nil ? scale.distance(at: tap.location.x) : nil
                })
        }
        .background(Color.padSky, in: RoundedRectangle(cornerRadius: PadStyle.controlRadius, style: .continuous))
        .accessibilityElement()
        .accessibilityLabel("Side view of the route")
        .accessibilityValue(spoken)
    }

    @ViewBuilder
    private func cursor(_ scale: PadProfileScale) -> some View {
        if let touchedNm, let altitude = PadProfileMath.altitude(evaluation.profile.track, at: touchedNm) {
            let x = scale.x(touchedNm)
            Path { $0.addLines([CGPoint(x: x, y: scale.plot.minY), CGPoint(x: x, y: scale.plot.maxY)]) }
                .stroke(Color.primary.opacity(0.7), lineWidth: 1)
            Circle()
                .fill(Color.primary)
                .frame(width: 10, height: 10)
                .position(x: x, y: scale.y(altitude))
        }
    }

    private func draw(in context: GraphicsContext, scale: PadProfileScale) {
        let profile = evaluation.profile
        scale.drawGrid(in: context)
        var names = PadBandNames()
        drawAirspace(profile.airspaces, in: context, scale: scale, names: &names)
        drawHazards(profile.hazards, in: context, scale: scale, names: &names)
        if showsWind { drawWind(profile.air, in: context, scale: scale) }
        drawFreezingLevel(profile.freezingLevel, in: context, scale: scale)
        scale.drawGround(terrain.map { ($0.distanceNm, $0.elevationFt) }, in: context)
        scale.drawPoints(points, in: context)
        context.stroke(
            scale.path(profile.track.map { ($0.distanceNm, $0.altitudeFt) }), with: .color(PadTheme.plan),
            style: StrokeStyle(lineWidth: 3, lineCap: .round, lineJoin: .round)
        )
        names.draw(in: context)
    }

    private var points: [(name: String, distanceNm: Double)] {
        var flown = 0.0
        var points = evaluation.log.legs.first.map { [(name: $0.from, distanceNm: 0.0)] } ?? []
        for leg in evaluation.log.legs {
            flown += leg.distanceNm
            points.append((name: leg.to, distanceNm: flown))
        }
        return points
    }

    private func drawAirspace(
        _ airspaces: [PlanProfile.Airspace], in context: GraphicsContext, scale: PadProfileScale,
        names: inout PadBandNames
    ) {
        for airspace in airspaces where airspace.floorFt < scale.topFt {
            let isControlled = airspace.classCode.count == 1
            let tint = isControlled ? PadTheme.accent : PadTheme.caution
            let band = scale.band(
                from: airspace.startNm, to: airspace.endNm, floorFt: airspace.floorFt, ceilingFt: airspace.ceilingFt
            )
            let shape = Path(roundedRect: band, cornerRadius: 3)
            context.fill(shape, with: .color(tint.opacity(0.10)))
            context.stroke(shape, with: .color(tint.opacity(0.55)), lineWidth: 1)
            names.add(isControlled ? airspace.classCode : airspace.name, to: band, tint: tint, in: context)
        }
    }

    private func drawHazards(
        _ hazards: [PlanProfile.Hazard], in context: GraphicsContext, scale: PadProfileScale,
        names: inout PadBandNames
    ) {
        for hazard in hazards where hazard.floorFt < scale.topFt {
            let band = scale.band(
                from: hazard.startNm, to: hazard.endNm, floorFt: hazard.floorFt,
                ceilingFt: hazard.ceilingFt ?? scale.topFt
            )
            let tint = hazard.isSigmet ? PadTheme.warning : PadTheme.caution
            var stripes = context
            stripes.clip(to: Path(band))
            stripes.stroke(
                Path { path in
                    for offset in stride(from: -band.height, to: band.width, by: 12) {
                        path.move(to: CGPoint(x: band.minX + offset, y: band.maxY))
                        path.addLine(to: CGPoint(x: band.minX + offset + band.height, y: band.minY))
                    }
                },
                with: .color(tint.opacity(hazard.onPath ? 0.45 : 0.22)), lineWidth: 2
            )
            context.stroke(Path(band), with: .color(tint.opacity(0.7)), lineWidth: 1)
            names.add(hazard.hazard.words, to: band, tint: tint, in: context)
        }
    }

    private func drawFreezingLevel(
        _ points: [PlanProfile.FreezingPoint], in context: GraphicsContext, scale: PadProfileScale
    ) {
        guard let last = points.last, points.contains(where: { $0.altitudeFt < scale.topFt }) else { return }
        context.stroke(
            scale.path(points.map { ($0.distanceNm, $0.altitudeFt) }), with: .color(.padFreezing),
            style: StrokeStyle(lineWidth: 1.5, dash: [6, 4])
        )
        context.draw(
            Text("0 °C").font(.caption2.weight(.semibold)).foregroundStyle(Color.padFreezing),
            at: CGPoint(x: scale.plot.maxX - 4, y: max(scale.y(last.altitudeFt) - 4, scale.plot.minY + 12)),
            anchor: .bottomTrailing
        )
    }

    private func drawWind(_ air: [PlanProfile.Air], in context: GraphicsContext, scale: PadProfileScale) {
        for sample in air {
            let ground = PadProfileMath.elevation(terrain, at: sample.distanceNm) ?? 0
            guard sample.altitudeFt > ground else { continue }
            var place = context
            place.translateBy(x: scale.x(sample.distanceNm), y: scale.y(sample.altitudeFt))
            place.rotate(by: .degrees(sample.fromTrueDeg))
            place.stroke(PadWindBarb.path(speedKt: sample.speedKt), with: .color(.primary.opacity(0.55)), lineWidth: 1)
        }
    }

    private var spoken: String {
        let hazards = evaluation.profile.hazards.filter(\.onPath).map(\.hazard.words)
        return "Up to \(PadFormat.altitude(evaluation.log.topAltitudeFt)) over "
            + "\(String(format: "%.0f", evaluation.log.distanceNm)) nautical miles. "
            + (hazards.isEmpty ? "No advisories on the path." : "On the path: \(hazards.joined(separator: ", ")).")
    }
}

/// The standard wind symbol, drawn for wind from the top.
enum PadWindBarb {
    static func path(speedKt: Double, length: CGFloat = 16) -> Path {
        var fives = Int((speedKt / 5).rounded())
        return Path { path in
            guard fives > 0 else {
                path.addEllipse(in: CGRect(x: -2.5, y: -2.5, width: 5, height: 5))
                return
            }
            path.addLines([.zero, CGPoint(x: 0, y: -length)])
            // A single half feather sits below the end, so that it cannot be taken for a full one.
            var y = fives == 1 ? -length + 3 : -length
            while fives >= 10 {
                path.addLines([CGPoint(x: 0, y: y), CGPoint(x: 6, y: y + 1.5), CGPoint(x: 0, y: y + 3)])
                y += 4
                fives -= 10
            }
            while fives > 0 {
                let feather: CGFloat = fives >= 2 ? 6 : 3
                path.addLines([CGPoint(x: 0, y: y), CGPoint(x: feather, y: y - feather / 3)])
                y += 3
                fives -= 2
            }
        }
    }
}

/// The approach seen from the side, with the altitude at each fix.
struct PadPlanApproachChart: View {
    let snapshot: VerticalProfileSnapshot

    var body: some View {
        Canvas { context, size in
            let scale = PadProfileScale(
                size: size, lengthNm: snapshot.totalDistanceNm, floorFt: snapshot.minChartFt, topFt: snapshot.maxChartFt
            )
            scale.drawGrid(in: context)
            scale.drawGround(snapshot.terrainSamples.map { ($0.distanceNm, $0.elevationFt) }, in: context)
            scale.drawPoints(snapshot.fixes.map { (name: $0.ident, distanceNm: $0.distanceNm) }, in: context)
            context.stroke(
                scale.path(descent), with: .color(PadTheme.plan),
                style: StrokeStyle(lineWidth: 3, lineCap: .round, lineJoin: .round)
            )
            drawDescentPoint(in: context, scale: scale)
            drawOwnship(in: context, scale: scale)
        }
        .frame(height: 220)
        .background(Color.padSky, in: RoundedRectangle(cornerRadius: PadStyle.controlRadius, style: .continuous))
        .accessibilityElement()
        .accessibilityLabel("Side view of the approach")
        .accessibilityValue(snapshot.fixes.map { "\($0.ident) \($0.constraintLabel)" }.joined(separator: ", "))
    }

    private var isStepDown: Bool { snapshot.guidanceMode == .nonPrecisionStepdown }

    private var descent: [(Double, Double)] {
        guard isStepDown else {
            return snapshot.fixes.compactMap { fix in fix.glidepathAltitudeFt.map { (fix.distanceNm, $0) } }
        }
        var path: [(Double, Double)] = []
        for fix in snapshot.fixes {
            guard let altitude = fix.stepdownAltitudeFt else { continue }
            if let before = path.last { path.append((fix.distanceNm, before.1)) }
            path.append((fix.distanceNm, altitude))
        }
        return path
    }

    /// Visual descent point: from here a normal descent reaches the runway.
    private func drawDescentPoint(in context: GraphicsContext, scale: PadProfileScale) {
        guard isStepDown, let distance = snapshot.vdpDistanceNm,
              let minimum = snapshot.minimumDescentAltitudeFt else { return }
        let point = CGPoint(x: scale.x(distance), y: scale.y(minimum))
        context.stroke(
            Path {
                $0.addLines([
                    CGPoint(x: point.x - 5, y: point.y - 9), point, CGPoint(x: point.x + 5, y: point.y - 9),
                ])
            },
            with: .color(PadTheme.caution), lineWidth: 2
        )
        context.draw(
            Text("VDP").font(.caption2.weight(.semibold)).foregroundStyle(PadTheme.caution),
            at: CGPoint(x: point.x, y: point.y - 11), anchor: .bottom
        )
    }

    private func drawOwnship(in context: GraphicsContext, scale: PadProfileScale) {
        guard let distance = snapshot.ownshipDistanceNm, let altitude = snapshot.ownshipAltitudeFt else { return }
        let point = CGPoint(x: scale.x(distance), y: scale.y(altitude))
        context.fill(
            Path(ellipseIn: CGRect(x: point.x - 6, y: point.y - 6, width: 12, height: 12)), with: .color(PadTheme.active)
        )
    }
}
