import FlightDeckKit
import Foundation

/// Ensures bundled offline basemap/glyphs are wired onto `AeroChartTileProxy.shared` and falls back
/// directly to `pmtiles://file://` when the loopback proxy is unavailable so the coverage basemap
/// is always available offline.
enum CoverageProxyBootstrap {
    static func basemapAndGlyphConfig() -> (tileUrl: String?, maxZoom: Int, glyphsUrl: String?) {
        let proxy = AeroChartTileProxy.shared
        let proxyReady = (proxy.startIfNeeded() != nil)
        let basemapPath = Bundle.main.path(forResource: "world_basemap", ofType: "pmtiles")
        if let basemapPath {
            proxy.configureBasemapArchive(filePath: basemapPath)
        }
        if let fontsUrl = Bundle.main.resourceURL?.appendingPathComponent("fonts", isDirectory: true),
           FileManager.default.fileExists(atPath: fontsUrl.path) {
            proxy.configureBundledFontsDirectory(fontsUrl)
        }
        if proxyReady, let templateUrl = proxy.basemapTileTemplateUrl() {
            let maxZoom = proxy.isNetworkReachable ? 6 : min(6, proxy.maxAvailableOfflineBasemapZoom())
            return (templateUrl, maxZoom, proxy.glyphsTemplateUrl())
        }
        if let basemapPath {
            let directUrl = "pmtiles://\(URL(fileURLWithPath: basemapPath).absoluteString)"
            return (directUrl, 5, proxy.glyphsTemplateUrl())
        }
        return (nil, 5, proxy.glyphsTemplateUrl())
    }
}
