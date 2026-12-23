import FlightDeckKit
import SwiftUI

/// The approach seen from the side, with the altitude at each fix.
struct PadPlanApproachChart: View {
    let snapshot: VerticalProfileSnapshot
    @ScaledMetric(relativeTo: .caption2) private var textScale: CGFloat = 1

    var body: some View {
        Canvas { context, size in
            let scale = PadProfileScale(
                size: size, textScale: textScale, lengthNm: snapshot.totalDistanceNm,
                floorFt: snapshot.minChartFt, topFt: snapshot.maxChartFt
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
