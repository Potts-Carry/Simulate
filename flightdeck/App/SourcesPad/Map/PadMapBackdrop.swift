import Metal
import QuartzCore

/// Reads how bright the drawn map is under the controls on it. Glass is made for a dark or for a light
/// background and does not find out which it has. A chart can be either: it is paper where it has a sheet, and
/// ends in a dark sea.
@MainActor
final class PadMapBackdrop {
    private var pixels: MTLBuffer?
    private var isReading = false
    private var lastReadAt: CFTimeInterval = 0

    /// Pixels across and down a patch that is read. A row of them has the 256 bytes that Metal copies at least.
    private static let width = 64
    private static let height = 16
    private static let bytesPerPixel = 4
    /// Where the patches are, as parts of the width and the height of the map: along the top and the bottom and
    /// at the side of the buttons. All controls look alike, so what counts is how bright these are together.
    private static let places: [(across: CGFloat, down: CGFloat)] = [
        (0.1, 0.06), (0.5, 0.06), (0.9, 0.06), (0.95, 0.25), (0.95, 0.4), (0.1, 0.94), (0.5, 0.94), (0.9, 0.94),
    ]
    /// Seconds between two reads while the map moves.
    private static let pause = 0.2

    /// Copies the patches of `map` along with the frame that `commands` puts on the screen, and says later how
    /// bright they are, from 0 to 1. The last frame of a move is always read.
    func read(
        _ map: MTLTexture, isMapMoving: Bool, with commands: MTLCommandBuffer,
        then note: @escaping @MainActor @Sendable (Double) -> Void
    ) {
        let now = CACurrentMediaTime()
        guard !isReading, !isMapMoving || now - lastReadAt > Self.pause,
              map.pixelFormat == .bgra8Unorm || map.pixelFormat == .bgra8Unorm_srgb
              || map.pixelFormat == .rgba8Unorm || map.pixelFormat == .rgba8Unorm_srgb,
              map.width >= Self.width, map.height >= Self.height else { return }
        let bytesPerRow = Self.width * Self.bytesPerPixel
        let bytesPerPatch = bytesPerRow * Self.height
        let length = bytesPerPatch * Self.places.count
        if pixels == nil { pixels = map.device.makeBuffer(length: length, options: .storageModeShared) }
        guard let pixels, let copy = commands.makeBlitCommandEncoder() else { return }
        for (index, place) in Self.places.enumerated() {
            copy.copy(
                from: map, sourceSlice: 0, sourceLevel: 0,
                sourceOrigin: MTLOrigin(
                    x: Int(place.across * CGFloat(map.width - Self.width)),
                    y: Int(place.down * CGFloat(map.height - Self.height)), z: 0
                ),
                sourceSize: MTLSize(width: Self.width, height: Self.height, depth: 1),
                to: pixels, destinationOffset: index * bytesPerPatch, destinationBytesPerRow: bytesPerRow,
                destinationBytesPerImage: bytesPerPatch
            )
        }
        copy.endEncoding()
        isReading = true
        lastReadAt = now
        commands.addCompletedHandler { [weak self] _ in
            Task { @MainActor in
                guard let self else { return }
                self.isReading = false
                if let brightness = self.brightness { note(brightness) }
            }
        }
    }

    /// Red and blue count the same, so the order of the bytes does not matter.
    private var brightness: Double? {
        guard let pixels else { return nil }
        let bytes = UnsafeRawBufferPointer(start: pixels.contents(), count: pixels.length)
        var sum = 0
        for pixel in stride(from: 0, to: bytes.count - 3, by: Self.bytesPerPixel) {
            sum += Int(bytes[pixel]) + 2 * Int(bytes[pixel + 1]) + Int(bytes[pixel + 2])
        }
        return Double(sum) / Double(255 * bytes.count)
    }
}
