import FlightDeckKit
import Testing

@Suite("Controls over the map")
struct MapControlsTests {
    @Test("The first tap finds the aircraft, the next ones turn the map, and the compass turns it back")
    func follow() {
        #expect(MapFollowMode.free.afterFollowTap == .northUp)
        #expect(MapFollowMode.northUp.afterFollowTap == .trackUp)
        #expect(MapFollowMode.trackUp.afterFollowTap == .northUp)
        #expect(MapFollowMode.trackUp.afterCompassTap == .northUp)
        #expect(MapFollowMode.free.afterCompassTap == .free)
    }

    @Test("A tap leans a flat map and lays a leaning one flat")
    func lean() {
        let leaning = MapButtons.leanAfterTap(pitchDeg: 0)
        #expect(leaning > MapButtons.leastLeanDeg)
        #expect(MapButtons.leanAfterTap(pitchDeg: leaning) == 0)
    }

    @Test("Controls are light over bright paper only, and shaded over all else that can be bright")
    func tone() {
        #expect(MapGround(baseSurface: "vectorDark", chart: "none") == .dark)
        #expect(MapGround(baseSurface: "terrain", chart: "none") == .relief)
        #expect(MapGround(baseSurface: "satellite", chart: "none") == .photo)
        #expect(MapGround(baseSurface: "satellite", chart: "ifrLow") == .chart)
        for ground in MapGround.allCases {
            let isPaper = ground == .chart || ground == .relief
            let whereDark: MapControlsTone = ground == .dark ? .dark : .shaded
            #expect(ground.tone(brightness: 0.95, now: .dark) == (isPaper ? .light : whereDark), "\(ground)")
            #expect(ground.tone(brightness: 0.1, now: .light) == whereDark, "\(ground)")
        }
    }

    @Test("Every sign can be read on light glass, and none looks like another")
    func colorsOnLightGlass() {
        // Light glass over a map that is just bright enough for it.
        let glass = AvionicsRgb(214, 214, 214)
        let signs = AvionicsColorSystem.OnLight.signs
        for (name, sign) in signs + [("label", AvionicsColorSystem.OnLight.label)] {
            #expect(sign.contrastRatio(against: glass) >= 4.5, "\(name)")
        }
        for (index, one) in signs.enumerated() {
            for other in signs.dropFirst(index + 1) {
                #expect(one.rgb.deltaE2000(to: other.rgb) >= 10, "\(one.name) and \(other.name)")
            }
        }
        #expect(AvionicsColorSystem.OnLight.value.contrastRatio(against: AvionicsColorSystem.OnLight.control) >= 4.5)
        #expect(AvionicsColorSystem.OnLight.label.contrastRatio(against: AvionicsColorSystem.OnLight.control) >= 4.5)
    }
}
