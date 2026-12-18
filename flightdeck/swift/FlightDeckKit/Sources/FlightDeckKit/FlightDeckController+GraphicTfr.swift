import Foundation

extension FlightDeckController {
    /// Graphic TFRs are independent of the Leidos route briefing and offline chart cycle.
    public var graphicTfrGeoJson: String {
        guard primaryBody == .earth, tfrOverlayVisible, let graphicTfrSnapshot else {
            return BriefingGeoJsonBuilder.emptyFeatureCollection
        }
        return graphicTfrSnapshot.overlay.geojson
    }

    /// A UTC boundary must trigger a redraw even while a network refresh is in progress.
    public var nextGraphicTfrChangeUtc: Int64? {
        guard dataPackStore.referenceUtcOverride == nil, primaryBody == .earth, tfrOverlayVisible else {
            return nil
        }
        return graphicTfrSnapshot?.overlay.nextChange
    }

    /// Loads the national FAA graphic layer while the Earth view is active.
    public func monitorGraphicTfrs(online: Bool) async {
        let client = GraphicTfrClient()
        let now = Date()
        let cached = await client.cached(now: now, reference: dataPackStore.effectiveReferenceUtc, stale: true)
        guard !Task.isCancelled else { return }
        if let cached {
            publishGraphicTfrs(cached, stale: true)
        } else if !online || graphicTfrSnapshot != nil {
            publishGraphicTfrs(nil, stale: true)
        }
        guard online else { return }
        while !Task.isCancelled {
            do {
                let frame = try await client.refresh(
                    cache: graphicTfrSnapshot?.catalog ?? "",
                    now: Date(),
                    reference: dataPackStore.referenceUtcOverride
                )
                try Task.checkCancellation()
                publishGraphicTfrs(frame, stale: false)
            } catch {
                guard !Task.isCancelled else { return }
                let fallback = await client.cached(
                    now: Date(), reference: dataPackStore.effectiveReferenceUtc, stale: true
                )
                guard !Task.isCancelled else { return }
                publishGraphicTfrs(fallback, stale: true)
            }
            do { try await Task.sleep(for: .seconds(300)) } catch { return }
        }
    }

    /// Re-evaluates published UTC windows locally at the next activation or expiration.
    public func advanceGraphicTfrs(at boundary: Int64) async {
        while Date().timeIntervalSince1970 < Double(boundary) {
            let delay = max(0, Double(boundary) - Date().timeIntervalSince1970)
            do { try await Task.sleep(for: .seconds(delay)) } catch { return }
        }
        guard !Task.isCancelled, let frame = graphicTfrSnapshot, boundary == nextGraphicTfrChangeUtc else { return }
        let stale = graphicTfrStale
        let updated = await GraphicTfrClient().snapshot(
            cache: frame.catalog, reference: dataPackStore.effectiveReferenceUtc, stale: stale
        )
        guard !Task.isCancelled, frame.catalog == graphicTfrSnapshot?.catalog, stale == graphicTfrStale else { return }
        publishGraphicTfrs(updated, stale: stale)
    }

    func publishGraphicTfrs(_ frame: GraphicTfrSnapshot?, stale: Bool) {
        let changed = graphicTfrSnapshot?.overlay.geojson != frame?.overlay.geojson
            || graphicTfrStale != stale || graphicTfrSnapshot?.overlay.mappedIds != frame?.overlay.mappedIds
            || graphicTfrSnapshot?.overlay.timedIds != frame?.overlay.timedIds
        graphicTfrSnapshot = frame
        graphicTfrStale = stale
        if changed {
            briefingOverlayRevision &+= 1
            graphicTfrRevision &+= 1
        }
        guard let overlay = frame?.overlay else {
            graphicTfrStatus = "FAA graphics unavailable · Check NOTAMs"
            return
        }
        let checked = Date(timeIntervalSince1970: TimeInterval(overlay.checkedAt))
        let components = Calendar(identifier: .gregorian).dateComponents(in: .gmt, from: checked)
        let utc = String(format: "%02d:%02d", components.hour ?? 0, components.minute ?? 0)
        if stale {
            graphicTfrStatus = "FAA stale · \(utc)Z · Check NOTAMs"
        } else {
            let missing = overlay.pending > 0 ? " · \(overlay.pending) missing" : ""
            graphicTfrStatus = "FAA · \(overlay.mappedIds.count)/\(overlay.listed) plotted · \(utc)Z\(missing)"
        }
    }

    func graphicTfrHits(latitude: Double, longitude: Double) -> [InspectedAirspace] {
        guard tfrOverlayVisible, primaryBody == .earth, let graphicTfrSnapshot else { return [] }
        return graphicTfrSnapshot.hits(
            at: Int64(dataPackStore.effectiveReferenceUtc.timeIntervalSince1970),
            stale: graphicTfrStale, latitude: latitude, longitude: longitude
        )
    }

    /// Preserve unmatched, selected and stale-feed briefing items, including route-specific details.
    func briefingMapItems(_ items: [BriefingAttentionItem], selected: Set<String>) -> [BriefingAttentionItem] {
        guard !graphicTfrStale, tfrOverlayVisible, let ids = graphicTfrSnapshot?.overlay.timedIds else {
            return items
        }
        return items.filter { item in
            guard item.category == .tfr, !selected.contains(item.id) else { return true }
            if ids.contains(item.code) { return false }
            let words = item.encodedText.split(maxSplits: 2, whereSeparator: \.isWhitespace)
            guard let prefix = words.first, prefix == "!FDC" || prefix == "FDC",
                  let id = words.dropFirst().first else { return true }
            return !ids.contains(String(id))
        }
    }
}
