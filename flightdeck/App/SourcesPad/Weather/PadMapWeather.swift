import FlightDeckKit
import Foundation
import UIKit

/// Radar and winds as part of the map style.
///
/// The style holds an empty image and an empty set of barbs. `PadMapWeatherSync` fills them in the
/// running map, so new weather never rebuilds the style.
enum PadMapWeatherStyle {
    static let radarSourceId = "weather_radar"
    static let radarLayerId = "weather-radar"
    static let windSourceId = "winds_aloft"
    /// Charts stay readable through the heaviest echoes at this strength.
    static let radarOpacity = 0.6

    static func sources() -> [String: [String: Any]] {
        let corners = EarthStyleBuilder.defaultPlateCornersFlat
        return [
            radarSourceId: [
                "type": "image",
                "url": GeoPdfPlateRenderer.placeholderTransparentPngUrl().absoluteString,
                "coordinates": stride(from: 0, to: corners.count, by: 2).map { Array(corners[$0..<$0 + 2]) },
            ],
            windSourceId: [
                "type": "geojson", "maxzoom": 14, "buffer": 64,
                "data": ["type": "FeatureCollection", "features": [Any]()] as [String: Any],
            ],
        ]
    }

    static func radarLayer() -> [String: Any] {
        [
            "id": radarLayerId, "type": "raster", "source": radarSourceId,
            "paint": ["raster-opacity": 0.0, "raster-fade-duration": 0, "raster-resampling": "linear"],
        ]
    }

    static func windLayers() -> [[String: Any]] {
        let casing = AvionicsColorSystem.background.hex
        let ink = "#eef3f9"
        func kind(_ name: String) -> [Any] { ["==", ["get", "part"], name] }
        func line(_ id: String, _ color: String, _ width: Double) -> [String: Any] {
            [
                "id": id, "type": "line", "source": windSourceId,
                "filter": ["any", kind("line"), kind("pennant")],
                "metadata": ["maplibre-rs:terrain-structure": "overlay"],
                "layout": ["line-join": "round", "line-cap": "round"],
                "paint": ["line-color": color, "line-width": width],
            ]
        }
        return [
            line("winds-aloft-casing", casing, 4.5),
            line("winds-aloft-line", ink, 2.0),
            [
                "id": "winds-aloft-calm", "type": "circle", "source": windSourceId, "filter": kind("calm"),
                "paint": [
                    "circle-radius": 4.0, "circle-color": "rgba(0,0,0,0)", "circle-stroke-color": ink,
                    "circle-stroke-width": 1.8, "circle-pitch-alignment": "viewport",
                ],
            ],
            [
                "id": "winds-aloft-label", "type": "symbol", "source": windSourceId, "filter": kind("label"),
                "layout": [
                    "text-field": ["get", "label"], "text-font": ["Noto Sans Bold"],
                    "text-size": 11.5, "text-optional": true,
                ],
                "paint": ["text-color": ink, "text-halo-color": casing, "text-halo-width": 2.0],
            ],
        ]
    }

    /// The part of the world on screen, cut off at 180°.
    static func visibleArea(of camera: OrbitCameraState, viewport: CGSize) -> MapArea {
        let degreesPerPoint = 360 / (512 * pow(2, min(max(camera.zoom, 0.5), 16)))
        let tilt = 1 / max(cos(camera.pitchDeg * .pi / 180), 0.3)
        let reach = hypot(viewport.width, viewport.height) / 2 * degreesPerPoint * tilt
        let reachEast = reach / max(cos(camera.latitude * .pi / 180), 0.2)
        return MapArea(
            west: max(camera.longitude - reachEast, -180), south: max(camera.latitude - reach, -80),
            east: min(camera.longitude + reachEast, 180), north: min(camera.latitude + reach, 80)
        )
    }
}

/// Keeps radar, winds and reports for a running map up to date.
@MainActor
final class PadMapWeatherSync {
    /// Everything the drawn barbs depend on. The camera is rounded, so small movements keep them.
    private struct WindKey: Equatable {
        let latitudeStep: Int
        let longitudeStep: Int
        let zoomStep: Int
        let altitudeFt: Int
        let hour: Int64
        let weather: UInt64
    }

    private var radarUrl: String?
    private var radarOpacity: Double?
    private var radarTask: Task<Void, Never>?
    private var radarAskedAt: CFTimeInterval = 0
    private var windKey: WindKey?
    private var windTask: Task<Void, Never>?
    private var windGeoJson: String?
    private var isShowingRadar = false

    /// Forgets what the map holds, because a rebuilt style starts empty.
    func reset() {
        radarUrl = nil
        radarOpacity = nil
        windKey = nil
        windGeoJson = nil
    }

    /// Returns true when the map changed and has to be drawn. Called for every frame.
    func sync(
        map: OpaquePointer, controller: FlightDeckController, layers: PadLayerConfiguration, isAllowed: Bool,
        camera: OrbitCameraState, viewport: CGSize, now: CFTimeInterval
    ) -> Bool {
        let area = PadMapWeatherStyle.visibleArea(of: camera, viewport: viewport)
        let radarChanged = syncRadar(
            map: map, controller: controller, isShown: isAllowed && layers.weather && layers.weatherRadar,
            area: area, now: now
        )
        let windChanged = syncWinds(
            map: map, controller: controller, isShown: isAllowed && layers.weather && layers.windsAloft,
            area: area, camera: camera
        )
        if isAllowed, layers.weather, layers.flightCategories || layers.weatherAdvisories {
            controller.refreshMapReports(
                visible: area, wantsStations: layers.flightCategories, wantsAdvisories: layers.weatherAdvisories
            )
        }
        return radarChanged || windChanged
    }

    private func syncRadar(
        map: OpaquePointer, controller: FlightDeckController, isShown: Bool, area: MapArea, now: CFTimeInterval
    ) -> Bool {
        // A question still being answered is left alone; restarting it on every movement would
        // keep a slow connection from ever answering.
        if isShown, radarTask == nil, now - radarAskedAt > 0.5 {
            radarAskedAt = now
            radarTask = Task { [weak self] in
                await controller.showRadar(over: area)
                self?.radarTask = nil
            }
        } else if !isShown, isShowingRadar {
            radarTask?.cancel()
            radarTask = nil
            controller.radar.hide()
        }
        isShowingRadar = isShown

        var changed = false
        let image = isShown ? controller.radar.image : nil
        if let image, image.fileUrl.absoluteString != radarUrl {
            radarUrl = image.fileUrl.absoluteString
            changed = image.corners.withUnsafeBufferPointer { corners in
                maplibre_visionos_set_image_source(
                    map, PadMapWeatherStyle.radarSourceId, image.fileUrl.absoluteString, corners.baseAddress
                )
            }
        }
        let opacity = image == nil ? 0 : PadMapWeatherStyle.radarOpacity
        if opacity != radarOpacity {
            radarOpacity = opacity
            _ = maplibre_visionos_set_layer_opacity(map, PadMapWeatherStyle.radarLayerId, opacity)
            changed = true
        }
        return changed
    }

    private func syncWinds(
        map: OpaquePointer, controller: FlightDeckController, isShown: Bool, area: MapArea, camera: OrbitCameraState
    ) -> Bool {
        guard isShown else {
            windTask?.cancel()
            windTask = nil
            windGeoJson = nil
            guard windKey != nil else { return false }
            windKey = nil
            return maplibre_visionos_set_geojson_source(
                map, PadMapWeatherStyle.windSourceId, EarthStyleBuilder.emptyFeatureCollection
            )
        }
        let time = controller.windsShownAtUnix
        let span = max(area.north - area.south, 0.01)
        let key = WindKey(
            latitudeStep: Int((camera.latitude / span * 6).rounded()),
            longitudeStep: Int((camera.longitude / span * 6).rounded()),
            zoomStep: Int((camera.zoom * 4).rounded()), altitudeFt: controller.plannedCruiseAltitudeFt,
            hour: time / 3_600, weather: controller.planning.weatherRevision
        )
        if key != windKey {
            windKey = key
            windTask?.cancel()
            let query = WindBarbQuery(
                west: area.west, south: area.south, east: area.east, north: area.north,
                altitudeFt: Double(controller.plannedCruiseAltitudeFt), atUnix: time
            )
            windTask = Task { [weak self] in
                let barbs = await controller.planning.windBarbs(query)
                guard !Task.isCancelled else { return }
                self?.windGeoJson = barbs ?? EarthStyleBuilder.emptyFeatureCollection
            }
        }
        guard let ready = windGeoJson else { return false }
        windGeoJson = nil
        return maplibre_visionos_set_geojson_source(map, PadMapWeatherStyle.windSourceId, ready)
    }
}

extension FlightDeckController {
    /// Winds on the map are for the departure, or for now when it has passed or is not set.
    var windsShownAtUnix: Int64 {
        let now = Int64(Date().timeIntervalSince1970)
        return max(authoritativePlanRecord?.plan.departureSchedule.departureUtcUnix ?? now, now)
    }
}
