import CoreGraphics
import CoreText
import Foundation
import RealityKit
import simd

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

extension SvsRealityScene {
    /// Rebuilds conformal 3D perspective SVS / XR traffic symbology following **RTCA DO-317B**,
    /// **RTCA DO-315B**, and **FAA TSO-C119d (TCAS II)** standards:
    /// - **No UI cards or pill boxes** (`100%` transparent background around every symbol and character).
    /// - **Viewport-aligned TCAS II / ADS-B symbols**:
    ///   - `RA`: Filled red square (`#FF453A`)
    ///   - `TA`: Filled amber circle (`#FFB020`)
    ///   - `Proximate`: Filled cyan diamond (`#00FFFF`)
    ///   - `Other`: Hollow (open) white diamond (`#ECF0F3`, transparent center)
    ///   - `Designated`: Segmented 4-corner HUD target-lock reticle (`⌜ ⌝ / ⌞ ⌟`)
    /// - **Standard TCAS II data tag**: Two-digit signed relative altitude (`+04↑` above symbol when above
    ///   ownship, `-05↓` below symbol when at/below ownship) + unboxed haloed Flight ID for proximate/threat/designated targets.
    func rebuildTrafficXr(
        _ targets: [TrafficTarget],
        designatedTrackId: UInt64?,
        declutterMode: TrafficXrDeclutterMode,
        showAltitudeStems: Bool,
        opacity: Float
    ) {
        let filtered = targets.filter { target in
            let isDesignated = designatedTrackId == target.trackId
            switch declutterMode {
            case .all:
                return true
            case .relevant:
                if isDesignated || target.threat >= .proximate { return true }
                return !target.onGround
                    && target.slantRangeNm <= 12.0
                    && abs(target.relAltitudeHundredsFt) <= 35
            case .threatsOnly:
                return isDesignated || target.threat >= .proximate
            }
        }

        var activeIds = Set<UInt64>()
        for target in filtered.prefix(28) {
            activeIds.insert(target.trackId)
            let pos = enuToScene(target.offsetEnuM)
            let dist = max(simd_length(pos), 3.0)
            // Range-scaled angular subtense per MIL-STD-1787D / RTCA DO-315B (`~1.2°–1.6°` symbol, `~9 mrad` characters).
            let rangeFactor = min(max(3.2 / max(target.slantRangeNm, 0.7), 0.72), 1.45)
            let baseSubtense = dist * 0.072 * rangeFactor
            let symbolHeightM = min(max(baseSubtense, 0.42), 24.0)
            let isDesignated = designatedTrackId == target.trackId
            let rgb = trafficColorRgb(target: target)
            let symOpacity = target.ownshipShadow ? opacity * 0.55 : opacity
            let altLine = formatRelAltitude(target.relAltitudeHundredsFt) + verticalSenseArrow(target.verticalTrend)
            let showCallsign = (isDesignated || target.threat >= .proximate)
                && !target.callsign.isEmpty
                && (isDesignated || target.callsign != target.addressHex)
            let callsignLine = showCallsign ? target.callsign : ""
            let placeAbove = target.relAltitudeHundredsFt > 0
            let billboardKey = "tcas|\(target.threat.rawValue)|\(target.ownshipShadow ? 1 : 0)|\(isDesignated ? 1 : 0)|\(placeAbove ? 1 : 0)|\(altLine)|\(callsignLine)|\(Int((symOpacity * 100).rounded()))"

            var node: TrafficEntityNode
            if let existing = trafficNodes[target.trackId] {
                node = existing
            } else {
                node = makePooledTrafficNode(for: target, initialRadius: symbolHeightM * 0.85)
                trafficGroup.addChild(node.container)
            }

            // 1. Update pooled container position, hit metadata, and collision sphere only on meaningful change.
            if node.lastCallsign != target.callsign {
                node.lastCallsign = target.callsign
                node.container.name = "svs.traffic.\(target.callsign)"
                node.container.components.set(
                    SvsTrafficHitComponent(trackId: target.trackId, callsign: target.callsign)
                )
            }
            node.container.position = pos
            let hitRadius = symbolHeightM * 0.85
            if abs(hitRadius - node.lastCollisionRadius) > max(node.lastCollisionRadius * 0.12, 0.05) {
                node.lastCollisionRadius = hitRadius
                node.container.components.set(
                    CollisionComponent(shapes: [.generateSphere(radius: hitRadius)])
                )
            }

            // 2. Orient pooled billboard upright toward the eye and regenerate texture only when key changes.
            node.symbolHolder.orientation = uprightBillboardOrientation(forWorldAlignedPos: pos)
            node.symbolCard.scale = SIMD3<Float>(symbolHeightM * (256.0 / 224.0), symbolHeightM, 1.0)
            if node.billboardKey != billboardKey {
                node.billboardKey = billboardKey
                node.symbolCard.model?.materials = [
                    cachedTcasReticleMaterial(
                        key: billboardKey,
                        threat: target.threat,
                        isDesignated: isDesignated,
                        ownshipShadow: target.ownshipShadow,
                        placeAltitudeAbove: placeAbove,
                        altText: altLine,
                        callsignText: callsignLine,
                        rgb: rgb,
                        opacity: symOpacity
                    ),
                ]
            }

            // 3. Update pooled 3D velocity trend vector in-place (`45 s` threats/designated, `30 s` proximate).
            if target.threat >= .proximate || isDesignated {
                let lookaheadSec: Float = target.threat >= .trafficAdvisory ? 45.0 : 30.0
                let velScene = SIMD3<Float>(
                    target.velocityEnuMps.x,
                    target.velocityEnuMps.z,
                    -target.velocityEnuMps.y
                ) * (collimationScale * lookaheadSec)
                if simd_length(velScene) > symbolHeightM * 0.45 {
                    _ = updateBarSegment(
                        node.velocityLeader,
                        from: .zero,
                        to: velScene,
                        thickness: max(symbolHeightM * 0.038, 0.008),
                        rgba: SIMD4<Float>(rgb.x, rgb.y, rgb.z, opacity * 0.72),
                        cachedColorKey: &node.velocityColorKey
                    )
                } else {
                    node.velocityLeader.isEnabled = false
                }
            } else {
                node.velocityLeader.isEnabled = false
            }

            // 4. Update pooled co-altitude reference stem in-place.
            if showAltitudeStems,
               !target.ownshipShadow,
               (target.threat >= .proximate || isDesignated),
               target.slantRangeNm <= 8.0,
               abs(pos.y) >= symbolHeightM * 0.20 {
                let clearance = copysign(symbolHeightM * 0.19, -pos.y)
                _ = updateBarSegment(
                    node.altitudeStem,
                    from: SIMD3<Float>(0, clearance, 0),
                    to: SIMD3<Float>(0, -pos.y, 0),
                    thickness: max(symbolHeightM * 0.020, 0.005),
                    rgba: SIMD4<Float>(rgb.x, rgb.y, rgb.z, opacity * 0.24),
                    cachedColorKey: &node.stemColorKey
                )
            } else {
                node.altitudeStem.isEnabled = false
            }

            trafficNodes[target.trackId] = node
        }

        // Remove expired tracks no longer in the filtered set.
        let expiredIds = trafficNodes.keys.filter { !activeIds.contains($0) }
        for id in expiredIds {
            trafficNodes[id]?.container.removeFromParent()
            trafficNodes.removeValue(forKey: id)
        }
    }

    private func makePooledTrafficNode(for target: TrafficTarget, initialRadius: Float) -> TrafficEntityNode {
        let container = Entity()
        container.name = "svs.traffic.\(target.callsign)"
        container.components.set(
            SvsTrafficHitComponent(trackId: target.trackId, callsign: target.callsign)
        )
        #if os(visionOS)
        container.components.set(InputTargetComponent())
        #endif
        container.components.set(
            CollisionComponent(shapes: [.generateSphere(radius: initialRadius)])
        )

        let symbolHolder = Entity()
        symbolHolder.name = "svs.traffic.symbol"
        let symbolCard = ModelEntity(mesh: unitPlane, materials: [UnlitMaterial()])
        symbolHolder.addChild(symbolCard)
        container.addChild(symbolHolder)

        let velocityLeader = ModelEntity(mesh: unitBox, materials: [UnlitMaterial()])
        velocityLeader.name = "svs.traffic.velocityLeader"
        velocityLeader.isEnabled = false
        container.addChild(velocityLeader)

        let altitudeStem = ModelEntity(mesh: unitBox, materials: [UnlitMaterial()])
        altitudeStem.name = "svs.traffic.altitudeStem"
        altitudeStem.isEnabled = false
        container.addChild(altitudeStem)

        return TrafficEntityNode(
            container: container,
            symbolHolder: symbolHolder,
            symbolCard: symbolCard,
            velocityLeader: velocityLeader,
            altitudeStem: altitudeStem,
            billboardKey: "",
            velocityColorKey: "",
            stemColorKey: "",
            lastCollisionRadius: initialRadius,
            lastCallsign: target.callsign
        )
    }

    /// Renders unboxed HUD/HMD off-boresight target edge cues on the `2.4 m` FoV rim whenever
    /// any `RA`, `TA`, or `designated` target lies `> 28°` outside the pilot's instantaneous head gaze.
    /// Pools up to 3 reusable cue slots inside `offAxisGroup`.
    func rebuildOffBoresightCues(
        _ targets: [TrafficTarget],
        designatedTrackId: UInt64?,
        headPose: PilotHeadPose,
        qBoresight: simd_quatf,
        enabled: Bool,
        opacity: Float
    ) {
        ensureOffAxisPool()
        guard enabled else {
            for slot in offAxisNodes {
                slot.holder.isEnabled = false
            }
            return
        }

        let qYaw = simd_quatf(angle: -headPose.yawRad, axis: SIMD3<Float>(0, 1, 0))
        let qPitch = simd_quatf(angle: headPose.pitchRad, axis: SIMD3<Float>(1, 0, 0))
        let qRoll = simd_quatf(angle: -headPose.rollRad, axis: SIMD3<Float>(0, 0, 1))
        let sceneFromHead = qBoresight * qYaw * qPitch * qRoll
        let headFromScene = sceneFromHead.inverse
        offAxisGroup.orientation = sceneFromHead

        let priorityTargets = targets.filter { t in
            guard !t.ownshipShadow else { return false }
            return t.trackId == designatedTrackId || t.threat >= .trafficAdvisory
        }

        let offAxisThresholdRad: Float = 28.0 * (.pi / 180.0)
        let coneHalfAngleRad: Float = 17.5 * (.pi / 180.0)
        let hwdRadius: Float = 2.4
        let rimR = hwdRadius * sin(coneHalfAngleRad)
        let rimZ = -hwdRadius * cos(coneHalfAngleRad)
        var usedSlots = 0

        for target in priorityTargets where usedSlots < 3 {
            let posWorldAligned = enuToScene(target.offsetEnuM)
            let posCockpit = worldAlignedRoot.orientation.act(posWorldAligned)
            let len = simd_length(posCockpit)
            guard len > 0.05 else { continue }

            let dirInGaze = headFromScene.act(posCockpit / len)
            let forwardCos = min(max(-dirInGaze.z, -1.0), 1.0)
            let offGazeRad = acos(forwardCos)
            guard offGazeRad > offAxisThresholdRad else { continue }

            var radial2D = SIMD2<Float>(dirInGaze.x, dirInGaze.y)
            let radialLen = simd_length(radial2D)
            radial2D = radialLen < 1e-4 ? SIMD2<Float>(1.0, 0.0) : (radial2D / radialLen)
            let ortho2D = SIMD2<Float>(-radial2D.y, radial2D.x)
            let tipPos = SIMD3<Float>(radial2D.x * rimR, radial2D.y * rimR, rimZ)

            let isDesignated = designatedTrackId == target.trackId
            let rgb = trafficColorRgb(target: target)
            let rgba = SIMD4<Float>(rgb.x, rgb.y, rgb.z, opacity * 0.92)

            var slot = offAxisNodes[usedSlots]
            slot.holder.isEnabled = true
            slot.holder.name = "svs.hwd.offAxis.\(target.callsign)"

            let armBack: Float = 0.072
            let armHalfSpan: Float = 0.046
            let wingA = tipPos
                - SIMD3<Float>(radial2D.x * armBack, radial2D.y * armBack, 0)
                + SIMD3<Float>(ortho2D.x * armHalfSpan, ortho2D.y * armHalfSpan, 0)
            let wingB = tipPos
                - SIMD3<Float>(radial2D.x * armBack, radial2D.y * armBack, 0)
                - SIMD3<Float>(ortho2D.x * armHalfSpan, ortho2D.y * armHalfSpan, 0)
            var segKeyA = slot.segColorKey
            _ = updateBarSegment(slot.segA, from: wingA, to: tipPos, thickness: 0.0068, rgba: rgba, cachedColorKey: &segKeyA)
            var segKeyB = slot.segColorKey
            _ = updateBarSegment(slot.segB, from: wingB, to: tipPos, thickness: 0.0068, rgba: rgba, cachedColorKey: &segKeyB)
            slot.segColorKey = segKeyA

            let arrow = verticalSenseArrow(target.verticalTrend)
            let altTag = formatRelAltitude(target.relAltitudeHundredsFt) + arrow
            let subTag = isDesignated ? target.callsign : String(format: "%.1fNM", target.slantRangeNm)
            let tagPos = tipPos - SIMD3<Float>(radial2D.x * 0.175, radial2D.y * 0.110, 0)
            slot.labelHolder.position = tagPos
            let maxChars = max(altTag.count, subTag.count, 3)
            let heightMeters: Float = 0.092
            let widthMeters = max(heightMeters * Float(maxChars) * 0.34, heightMeters * 1.4)
            slot.labelCard.scale = SIMD3<Float>(widthMeters, heightMeters, 1.0)

            let labelKey = "txt|\(altTag)\n\(subTag)|\(Int((rgb.x * 255).rounded()))|\(Int((rgb.y * 255).rounded()))|\(Int((rgb.z * 255).rounded()))"
            if slot.labelKey != labelKey {
                slot.labelKey = labelKey
                slot.labelCard.model?.materials = [
                    cachedHaloTextMaterial(key: labelKey, primaryLine: altTag, secondaryLine: subTag, rgb: rgb),
                ]
            }

            offAxisNodes[usedSlots] = slot
            usedSlots += 1
        }
        for idx in usedSlots..<offAxisNodes.count {
            offAxisNodes[idx].holder.isEnabled = false
        }
    }

    private func ensureOffAxisPool() {
        guard offAxisNodes.isEmpty else { return }
        for idx in 0..<3 {
            let holder = Entity()
            holder.name = "svs.hwd.offAxis.slot\(idx)"
            holder.isEnabled = false
            let segA = ModelEntity(mesh: unitBox, materials: [UnlitMaterial()])
            let segB = ModelEntity(mesh: unitBox, materials: [UnlitMaterial()])
            let labelHolder = Entity()
            let labelCard = ModelEntity(mesh: unitPlane, materials: [UnlitMaterial()])
            labelHolder.addChild(labelCard)
            holder.addChild(segA)
            holder.addChild(segB)
            holder.addChild(labelHolder)
            offAxisGroup.addChild(holder)
            offAxisNodes.append(
                OffAxisCueNode(
                    holder: holder,
                    segA: segA,
                    segB: segB,
                    labelHolder: labelHolder,
                    labelCard: labelCard,
                    segColorKey: "",
                    labelKey: ""
                )
            )
        }
    }

    func trafficColorRgb(target: TrafficTarget) -> SIMD3<Float> {
        if target.ownshipShadow {
            return Self.rgbFloat(AvionicsColorSystem.disabled)
        }
        switch target.threat {
        case .resolutionAdvisory:
            return Self.rgbFloat(AvionicsColorSystem.warning)
        case .trafficAdvisory:
            return Self.rgbFloat(AvionicsColorSystem.caution)
        case .proximate:
            return Self.rgbFloat(AvionicsColorSystem.commanded)
        case .other:
            return Self.rgbFloat(AvionicsColorSystem.value)
        }
    }

    private func formatRelAltitude(_ relHundreds: Int32) -> String {
        if relHundreds == 0 {
            return "00"
        }
        return String(format: "%+03d", relHundreds)
    }

    private func verticalSenseArrow(_ trend: TrafficVerticalTrend) -> String {
        switch trend {
        case .climbing: "↑"
        case .descending: "↓"
        case .level: ""
        }
    }

    /// Computes a full 3D upright billboard quaternion inside `worldAlignedRoot` so `+Z` faces the eye `(0, 0, 0)`
    /// and `+Y` remains upright in `rootEntity` regardless of aircraft pitch/bank or view elevation.
    func uprightBillboardOrientation(forWorldAlignedPos pos: SIMD3<Float>) -> simd_quatf {
        let pEye = worldAlignedRoot.orientation.act(pos)
        let len = simd_length(pEye)
        guard len > 1e-3 else { return worldAlignedRoot.orientation.inverse }
        let fwdToEye = -pEye / len
        let worldUp = SIMD3<Float>(0, 1, 0)
        let rawRight = simd_cross(worldUp, fwdToEye)
        let rightLen = simd_length(rawRight)
        let right = rightLen > 1e-3 ? (rawRight / rightLen) : SIMD3<Float>(1, 0, 0)
        let up = simd_normalize(simd_cross(fwdToEye, right))
        let eyeBasis = simd_quatf(simd_float3x3(columns: (right, up, fwdToEye)))
        return worldAlignedRoot.orientation.inverse * eyeBasis
    }

    private func cachedTcasReticleMaterial(
        key: String,
        threat: TrafficThreatLevel,
        isDesignated: Bool,
        ownshipShadow: Bool,
        placeAltitudeAbove: Bool,
        altText: String,
        callsignText: String,
        rgb: SIMD3<Float>,
        opacity: Float
    ) -> UnlitMaterial {
        if let cached = placardMaterialCache[key] {
            return cached
        }
        let built = Self.buildTcasReticleMaterial(
            threat: threat,
            isDesignated: isDesignated,
            ownshipShadow: ownshipShadow,
            placeAltitudeAbove: placeAltitudeAbove,
            altText: altText,
            callsignText: callsignText,
            rgb: rgb,
            opacity: opacity
        )
        if placardMaterialCache.count > 256 {
            placardMaterialCache.removeAll(keepingCapacity: true)
        }
        placardMaterialCache[key] = built
        return built
    }

    private func cachedHaloTextMaterial(
        key: String,
        primaryLine: String,
        secondaryLine: String?,
        rgb: SIMD3<Float>
    ) -> UnlitMaterial {
        if let cached = placardMaterialCache[key] {
            return cached
        }
        let built = Self.buildUnboxedHaloTextMaterial(
            primaryLine: primaryLine,
            secondaryLine: secondaryLine,
            rgb: rgb
        )
        if placardMaterialCache.count > 256 {
            placardMaterialCache.removeAll(keepingCapacity: true)
        }
        placardMaterialCache[key] = built
        return built
    }

    /// Creates an unboxed, stroke-haloed aviation text entity (zero background card/pill) for runways,
    /// airspace boundaries, and off-boresight cues.
    func makeUnboxedTextEntity(
        primaryLine: String,
        secondaryLine: String?,
        position: SIMD3<Float>,
        heightMeters: Float,
        rgb: SIMD3<Float>,
        inWorldAlignedSpace: Bool = true
    ) -> Entity {
        let holder = Entity()
        holder.position = position
        if inWorldAlignedSpace {
            holder.orientation = uprightBillboardOrientation(forWorldAlignedPos: position)
        }

        let maxChars = max(primaryLine.count, secondaryLine?.count ?? 0, 3)
        let lineAspect: Float = (secondaryLine != nil) ? 0.34 : 0.60
        let widthMeters = max(heightMeters * Float(maxChars) * lineAspect, heightMeters * 1.4)
        let cacheKey = "txt|\(primaryLine)\n\(secondaryLine ?? "")|\(Int((rgb.x * 255).rounded()))|\(Int((rgb.y * 255).rounded()))|\(Int((rgb.z * 255).rounded()))"
        let mat = cachedHaloTextMaterial(key: cacheKey, primaryLine: primaryLine, secondaryLine: secondaryLine, rgb: rgb)

        let card = ModelEntity(mesh: unitPlane, materials: [mat])
        card.scale = SIMD3<Float>(widthMeters, heightMeters, 1.0)
        holder.addChild(card)
        return holder
    }

    private static func buildTcasReticleMaterial(
        threat: TrafficThreatLevel,
        isDesignated: Bool,
        ownshipShadow: Bool,
        placeAltitudeAbove: Bool,
        altText: String,
        callsignText: String,
        rgb: SIMD3<Float>,
        opacity: Float
    ) -> UnlitMaterial {
        let w = 256
        let h = 224
        guard let ctx = CGContext(
            data: nil,
            width: w,
            height: h,
            bitsPerComponent: 8,
            bytesPerRow: w * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else {
            return UnlitMaterial()
        }
        ctx.clear(CGRect(x: 0, y: 0, width: w, height: h))

        let cx = CGFloat(w) * 0.5
        let cy = CGFloat(h) * 0.5
        let r: CGFloat = 23.0
        let fg = CGColor(srgbRed: CGFloat(rgb.x), green: CGFloat(rgb.y), blue: CGFloat(rgb.z), alpha: 1.0)
        let bgTok = AvionicsColorSystem.background
        let halo = CGColor(
            srgbRed: CGFloat(bgTok.redUnit),
            green: CGFloat(bgTok.greenUnit),
            blue: CGFloat(bgTok.blueUnit),
            alpha: 0.90
        )

        // 1. Standard TCAS II / DO-317B geometric symbol centered at `(cx, cy)`.
        drawTcasSymbolShape(ctx: ctx, cx: cx, cy: cy, r: r, threat: threat, ownshipShadow: ownshipShadow, fg: fg, halo: halo)

        // 2. Segmented 4-corner HUD designation brackets (`⌜ ⌝ / ⌞ ⌟`) when designated.
        if isDesignated {
            let actTok = AvionicsColorSystem.active
            let lockColor = CGColor(
                srgbRed: CGFloat(actTok.redUnit),
                green: CGFloat(actTok.greenUnit),
                blue: CGFloat(actTok.blueUnit),
                alpha: 1.0
            )
            let bHalf = r * 1.48
            let leg = r * 0.52
            let path = CGMutablePath()
            for sx: CGFloat in [-1.0, 1.0] {
                for sy: CGFloat in [-1.0, 1.0] {
                    let corner = CGPoint(x: cx + sx * bHalf, y: cy + sy * bHalf)
                    path.move(to: CGPoint(x: cx + sx * (bHalf - leg), y: corner.y))
                    path.addLine(to: corner)
                    path.addLine(to: CGPoint(x: corner.x, y: cy + sy * (bHalf - leg)))
                }
            }
            ctx.setLineCap(.square)
            ctx.setLineJoin(.miter)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(6.2)
            ctx.addPath(path)
            ctx.strokePath()
            ctx.setStrokeColor(lockColor)
            ctx.setLineWidth(3.2)
            ctx.addPath(path)
            ctx.strokePath()
        }

        // 3. Unboxed stroke-haloed TCAS relative altitude (`+04↑` above when `relAlt > 0`, `-05↓` below when `<= 0`).
        let altFont = CTFontCreateWithName("Menlo-Bold" as CFString, 32, nil)
        let symClearance = (isDesignated ? r * 1.62 : r * 1.24) + 7.0
        let altY: CGFloat = placeAltitudeAbove
            ? (cy + symClearance)
            : (cy - symClearance - 28.0)
        drawCenteredHaloText(ctx: ctx, text: altText, font: altFont, centerX: cx, baselineY: altY, fg: fg, halo: halo)

        // 4. Unboxed stroke-haloed Flight ID (`UAL1439`) on opposite side for proximate/threat/designated targets.
        if !callsignText.isEmpty {
            let csFont = CTFontCreateWithName("Menlo-Bold" as CFString, 24, nil)
            let csY: CGFloat = placeAltitudeAbove
                ? (cy - symClearance - 22.0)
                : (cy + symClearance + 2.0)
            drawCenteredHaloText(ctx: ctx, text: callsignText, font: csFont, centerX: cx, baselineY: csY, fg: fg, halo: halo)
        }

        guard let cgImage = ctx.makeImage(),
              let tex = try? TextureResource.generate(from: cgImage, options: .init(semantic: .color)) else {
            return UnlitMaterial()
        }
        var mat = UnlitMaterial()
        mat.color = .init(tint: .white, texture: .init(tex))
        if #available(macOS 15.0, iOS 18.0, visionOS 2.0, *) {
            mat.faceCulling = .none
        }
        mat.blending = .transparent(opacity: .init(floatLiteral: min(max(opacity, 0.05), 1.0)))
        return mat
    }

    private static func drawTcasSymbolShape(
        ctx: CGContext,
        cx: CGFloat,
        cy: CGFloat,
        r: CGFloat,
        threat: TrafficThreatLevel,
        ownshipShadow: Bool,
        fg: CGColor,
        halo: CGColor
    ) {
        if ownshipShadow {
            let rect = CGRect(x: cx - r * 0.65, y: cy - r * 0.65, width: r * 1.3, height: r * 1.3)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(5.5)
            ctx.strokeEllipse(in: rect)
            ctx.setStrokeColor(fg)
            ctx.setLineWidth(2.6)
            ctx.strokeEllipse(in: rect)
            return
        }
        switch threat {
        case .resolutionAdvisory:
            // TCAS II RA: Solid Filled Red Square
            let s = r * 0.86
            let rect = CGRect(x: cx - s, y: cy - s, width: s * 2.0, height: s * 2.0)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(5.5)
            ctx.stroke(rect)
            ctx.setFillColor(fg)
            ctx.fill(rect)
        case .trafficAdvisory:
            // TCAS II TA: Solid Filled Amber Circle
            let s = r * 0.92
            let rect = CGRect(x: cx - s, y: cy - s, width: s * 2.0, height: s * 2.0)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(5.5)
            ctx.strokeEllipse(in: rect)
            ctx.setFillColor(fg)
            ctx.fillEllipse(in: rect)
        case .proximate:
            // TCAS II Proximate: Solid Filled Cyan Diamond
            let diamond = makeDiamondPath(cx: cx, cy: cy, r: r)
            ctx.setLineJoin(.miter)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(5.5)
            ctx.addPath(diamond)
            ctx.strokePath()
            ctx.setFillColor(fg)
            ctx.addPath(diamond)
            ctx.fillPath()
        case .other:
            // TCAS II Other: Open (Hollow) White Diamond — transparent interior!
            let diamond = makeDiamondPath(cx: cx, cy: cy, r: r * 0.94)
            ctx.setLineJoin(.miter)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(7.2)
            ctx.addPath(diamond)
            ctx.strokePath()
            ctx.setStrokeColor(fg)
            ctx.setLineWidth(3.6)
            ctx.addPath(diamond)
            ctx.strokePath()
        }
    }

    private static func makeDiamondPath(cx: CGFloat, cy: CGFloat, r: CGFloat) -> CGPath {
        let p = CGMutablePath()
        p.move(to: CGPoint(x: cx, y: cy + r))
        p.addLine(to: CGPoint(x: cx + r, y: cy))
        p.addLine(to: CGPoint(x: cx, y: cy - r))
        p.addLine(to: CGPoint(x: cx - r, y: cy))
        p.closeSubpath()
        return p
    }

    private static func buildUnboxedHaloTextMaterial(
        primaryLine: String,
        secondaryLine: String?,
        rgb: SIMD3<Float>
    ) -> UnlitMaterial {
        let primaryFont = CTFontCreateWithName("Menlo-Bold" as CFString, 34, nil)
        let secondaryFont = CTFontCreateWithName("Menlo-Bold" as CFString, 26, nil)
        let fg = CGColor(srgbRed: CGFloat(rgb.x), green: CGFloat(rgb.y), blue: CGFloat(rgb.z), alpha: 1.0)
        let bgTok = AvionicsColorSystem.background
        let halo = CGColor(
            srgbRed: CGFloat(bgTok.redUnit),
            green: CGFloat(bgTok.greenUnit),
            blue: CGFloat(bgTok.blueUnit),
            alpha: 0.90
        )

        let l1 = CTLineCreateWithAttributedString(
            NSAttributedString(string: primaryLine, attributes: [.font: primaryFont])
        )
        let b1 = CTLineGetBoundsWithOptions(l1, .useOpticalBounds)
        var b2 = CGRect.zero
        if let sec = secondaryLine, !sec.isEmpty {
            let l2 = CTLineCreateWithAttributedString(
                NSAttributedString(string: sec, attributes: [.font: secondaryFont])
            )
            b2 = CTLineGetBoundsWithOptions(l2, .useOpticalBounds)
        }
        let hasSec = (secondaryLine?.isEmpty == false)
        let w = max(Int(ceil(max(b1.width, b2.width))) + 24, 64)
        let h = max(Int(ceil(b1.height + (hasSec ? b2.height + 8.0 : 0.0))) + 20, 44)

        guard let ctx = CGContext(
            data: nil,
            width: w,
            height: h,
            bitsPerComponent: 8,
            bytesPerRow: w * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else {
            return UnlitMaterial()
        }
        ctx.clear(CGRect(x: 0, y: 0, width: w, height: h))
        let cx = CGFloat(w) * 0.5
        if let sec = secondaryLine, !sec.isEmpty {
            drawCenteredHaloText(ctx: ctx, text: sec, font: secondaryFont, centerX: cx, baselineY: 10.0, fg: fg, halo: halo)
            drawCenteredHaloText(ctx: ctx, text: primaryLine, font: primaryFont, centerX: cx, baselineY: 16.0 + b2.height, fg: fg, halo: halo)
        } else {
            drawCenteredHaloText(ctx: ctx, text: primaryLine, font: primaryFont, centerX: cx, baselineY: 10.0, fg: fg, halo: halo)
        }

        guard let cgImage = ctx.makeImage(),
              let tex = try? TextureResource.generate(from: cgImage, options: .init(semantic: .color)) else {
            return UnlitMaterial()
        }
        var mat = UnlitMaterial()
        mat.color = .init(tint: .white, texture: .init(tex))
        if #available(macOS 15.0, iOS 18.0, visionOS 2.0, *) {
            mat.faceCulling = .none
        }
        mat.blending = .transparent(opacity: .init(floatLiteral: 0.96))
        return mat
    }

    private static func drawCenteredHaloText(
        ctx: CGContext,
        text: String,
        font: CTFont,
        centerX: CGFloat,
        baselineY: CGFloat,
        fg: CGColor,
        halo: CGColor
    ) {
        let haloAttr: [NSAttributedString.Key: Any] = [
            .font: font,
            .strokeColor: halo,
            .strokeWidth: 7.5,
        ]
        let fillAttr: [NSAttributedString.Key: Any] = [
            .font: font,
            .foregroundColor: fg,
        ]
        let haloLine = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: haloAttr))
        let fillLine = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: fillAttr))
        let bounds = CTLineGetBoundsWithOptions(fillLine, .useOpticalBounds)
        let x = centerX - bounds.width * 0.5 - bounds.origin.x
        let y = baselineY - bounds.origin.y
        ctx.saveGState()
        ctx.setLineJoin(.round)
        ctx.textPosition = CGPoint(x: x, y: y)
        CTLineDraw(haloLine, ctx)
        ctx.textPosition = CGPoint(x: x, y: y)
        CTLineDraw(fillLine, ctx)
        ctx.restoreGState()
    }
}
