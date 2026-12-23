import FlightDeckKit
import SwiftUI

/// Terrain, airspace, advisories, wind and the planned path.
///
/// What the path crosses has an edge. What only lies in the corridor beside it is fainter, like the
/// ground there.
struct PadPlanProfileChart: View {
    let evaluation: PlanEvaluation
    let terrain: [PlanTerrainSample]
    let showsWind: Bool
    @Binding var touchedNm: Double?
    @Binding var picked: PadProfilePick?
    @ScaledMetric(relativeTo: .caption2) private var textScale: CGFloat = 1

    var body: some View {
        GeometryReader { geometry in
            let scale = PadProfileScale(
                size: geometry.size, textScale: textScale, lengthNm: evaluation.log.distanceNm,
                floorFt: min(terrain.map(\.elevationFt).min() ?? 0, 0), topFt: evaluation.profile.topFt
            )
            Canvas { context, _ in draw(in: context, scale: scale) }
                .overlay { cursor(scale) }
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 8)
                        .onChanged {
                            picked = nil
                            touchedNm = scale.distance(at: $0.location.x)
                        }
                        .onEnded { _ in touchedNm = nil }
                )
                .simultaneousGesture(SpatialTapGesture().onEnded { tap(at: $0.location, scale) })
        }
        .background(Color.padSky, in: RoundedRectangle(cornerRadius: PadStyle.controlRadius, style: .continuous))
        .accessibilityElement()
        .accessibilityLabel("Side view of the route")
        .accessibilityValue(spoken)
    }

    /// A second touch without anything there ends the reading.
    private func tap(at point: CGPoint, _ scale: PadProfileScale) {
        let pick = PadProfilePick(at: point, in: evaluation.profile, scale: scale)
        let wasReading = touchedNm != nil
        withAnimation(.snappy) {
            picked = pick
            touchedNm = pick == nil && wasReading ? nil : scale.distance(at: point.x)
        }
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
        let ground = PadProfileMath.stretches(of: terrain, lengthNm: evaluation.log.distanceNm)
        var names = PadProfileNames(scale: scale, track: profile.track)
        scale.drawGrid(in: context)
        for stretch in ground {
            context.fill(
                scale.ground(stretch.map { ($0.distanceNm, $0.corridorFt) }), with: .color(.padGround.opacity(0.4))
            )
        }
        drawAirspace(profile.airspaces, in: context, scale: scale, names: &names)
        // Those with a top first, because they have less room for their names.
        drawHazards(
            profile.hazards.filter { $0.ceilingFt != nil } + profile.hazards.filter { $0.ceilingFt == nil },
            in: context, scale: scale, names: &names
        )
        if showsWind { drawWind(profile.air, in: context, scale: scale) }
        drawFreezingLevel(profile.freezingLevel, in: context, scale: scale)
        for stretch in ground {
            scale.drawGround(stretch.map { ($0.distanceNm, $0.elevationFt) }, in: context)
        }
        drawSurfaceWind(profile.hazards.filter(\.isAtSurface), in: context, scale: scale, names: &names)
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
        names: inout PadProfileNames
    ) {
        for airspace in airspaces where !airspace.shape.onPath.isEmpty {
            context.fill(scale.shape(airspace.shape.inCorridor), with: .color(airspace.tint.opacity(0.07)))
        }
        // Small ones last, so that a large one does not cover them.
        for airspace in airspaces.sorted(by: { $0.endNm - $0.startNm > $1.endNm - $1.startNm }) {
            let shape = scale.shape(airspace.outlines)
            let isBeside = airspace.shape.onPath.isEmpty
            context.fill(shape, with: .color(airspace.tint.opacity(isBeside ? 0.12 : 0.18)))
            context.stroke(
                shape, with: .color(airspace.tint.opacity(isBeside ? 0.45 : 0.85)),
                style: StrokeStyle(lineWidth: 1, dash: airspace.classCode.uppercased() == "D" ? [5, 3] : [])
            )
        }
        for pick in picked?.airspaces(in: evaluation.profile) ?? [] {
            let shape = scale.shape(pick.shelf?.shape ?? pick.airspace.shape.inCorridor)
            context.fill(shape, with: .color(pick.airspace.tint.opacity(0.3)))
            context.stroke(shape, with: .color(pick.airspace.tint), lineWidth: 2)
        }
        for airspace in airspaces where airspace.isRestriction {
            let place = airspace.abeam.map { ", \($0.distance) \($0.side.rawValue)" } ?? ""
            names.point(airspace.shortName + place, to: airspace.outlines, tint: airspace.tint, context: context)
        }
        for airspace in airspaces where !airspace.isRestriction {
            names.add([airspace.shortName, airspace.placeName], in: airspace.outlines, tint: airspace.tint, context: context)
        }
    }

    private func drawHazards(
        _ hazards: [PlanProfile.Hazard], in context: GraphicsContext, scale: PadProfileScale,
        names: inout PadProfileNames
    ) {
        for hazard in hazards where !hazard.isAtSurface {
            let tint = hazard.isSigmet ? PadTheme.warning : PadTheme.caution
            let isBeside = hazard.shape.onPath.isEmpty
            let outlines = isBeside ? hazard.shape.inCorridor : hazard.shape.onPath
            let shape = scale.shape(outlines)
            let area = shape.boundingRect
            guard !area.isNull else { continue }
            // Without a published top it fades out, because how far up it reaches is not known.
            func shade(_ strength: Double) -> GraphicsContext.Shading {
                .linearGradient(
                    Gradient(colors: [tint.opacity(hazard.ceilingFt == nil ? 0 : strength), tint.opacity(strength)]),
                    startPoint: CGPoint(x: 0, y: area.minY), endPoint: CGPoint(x: 0, y: area.maxY)
                )
            }
            if !isBeside { context.fill(scale.shape(hazard.shape.inCorridor), with: shade(0.07)) }
            var stripes = context
            stripes.clip(to: shape)
            stripes.stroke(
                Path { path in
                    for offset in stride(from: -area.height, to: area.width, by: 12) {
                        path.move(to: CGPoint(x: area.minX + offset, y: area.maxY))
                        path.addLine(to: CGPoint(x: area.minX + offset + area.height, y: area.minY))
                    }
                },
                with: shade(hazard.onPath ? 0.35 : 0.2), lineWidth: 1.5
            )
            context.stroke(shape, with: shade(isBeside ? 0.4 : 0.6), lineWidth: 1)
            if hazard.ceilingFt == nil {
                names.label(hazard.hazard.words, in: area, tint: tint, context: context)
            } else {
                names.add([hazard.hazard.words], in: outlines, tint: tint, context: context)
            }
        }
    }

    private func drawSurfaceWind(
        _ hazards: [PlanProfile.Hazard], in context: GraphicsContext, scale: PadProfileScale,
        names: inout PadProfileNames
    ) {
        for hazard in hazards {
            let ends = scale.x(hazard.startNm)...max(scale.x(hazard.endNm), scale.x(hazard.startNm) + 1)
            let line = Path { path in
                path.addLines(stride(from: ends.lowerBound, through: ends.upperBound, by: 2).map { x in
                    CGPoint(x: x, y: scale.y(PadProfileMath.elevation(terrain, at: scale.distance(at: x)) ?? 0))
                })
            }
            context.stroke(line, with: .color(PadTheme.caution.opacity(hazard.onPath ? 1 : 0.6)), lineWidth: 3)
            let above = line.boundingRect.insetBy(dx: 0, dy: -PadStyle.target).offsetBy(dx: 0, dy: -PadStyle.target)
            names.label(hazard.hazard.words, in: above, tint: PadTheme.caution, context: context)
        }
    }

    private func drawFreezingLevel(
        _ points: [PlanProfile.Point], in context: GraphicsContext, scale: PadProfileScale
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
        let entered = evaluation.profile.airspaces.filter { $0.entered != nil }.map(\.name)
        return "Up to \(PadFormat.altitude(evaluation.log.topAltitudeFt)) over "
            + "\(String(format: "%.0f", evaluation.log.distanceNm)) nautical miles. "
            + (entered.isEmpty ? "" : "Through \(entered.joined(separator: ", ")). ")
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
