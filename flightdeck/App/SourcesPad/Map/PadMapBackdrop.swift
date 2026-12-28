import Metal
import QuartzCore

/// Reads how bright the drawn map is under the buttons on it. Glass is made for a dark or for a light
/// background and does not find out which it has. The map can be either with every choice of layers: a
/// chart is paper where it has a sheet, and ends in a dark sea.
@MainActor
final class PadMapBackdrop {
    private var pixels: MTLBuffer?
    private var isReading = false
    private var lastReadAt: CFTimeInterval = 0

    /// Pixels across the patch that is read. A row of them has the 256 bytes that Metal copies at least.
    private static let side = 64
    private static let bytesPerPixel = 4
    /// Seconds between two reads while the map moves.
    private static let pause = 0.2

    /// Copies a patch of `map` around `middle` along with the frame that `commands` puts on the screen, and
    /// says later how bright it is, from 0 to 1. The last frame of a move is always read.
    func read(
        _ map: MTLTexture, around middle: CGPoint, isMapMoving: Bool, with commands: MTLCommandBuffer,
        then note: @escaping @MainActor @Sendable (Double) -> Void
    ) {
        let now = CACurrentMediaTime()
        guard !isReading, !isMapMoving || now - lastReadAt > Self.pause,
              map.pixelFormat == .bgra8Unorm || map.pixelFormat == .bgra8Unorm_srgb
              || map.pixelFormat == .rgba8Unorm || map.pixelFormat == .rgba8Unorm_srgb,
              map.width >= Self.side, map.height >= Self.side else { return }
        let bytesPerRow = Self.side * Self.bytesPerPixel
        let length = bytesPerRow * Self.side
        if pixels == nil { pixels = map.device.makeBuffer(length: length, options: .storageModeShared) }
        guard let pixels, let copy = commands.makeBlitCommandEncoder() else { return }
        func start(_ middle: CGFloat, _ size: Int) -> Int { min(max(Int(middle) - Self.side / 2, 0), size - Self.side) }
        copy.copy(
            from: map, sourceSlice: 0, sourceLevel: 0,
            sourceOrigin: MTLOrigin(x: start(middle.x, map.width), y: start(middle.y, map.height), z: 0),
            sourceSize: MTLSize(width: Self.side, height: Self.side, depth: 1),
            to: pixels, destinationOffset: 0, destinationBytesPerRow: bytesPerRow, destinationBytesPerImage: length
        )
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
        return Double(sum) / Double(4 * 255 * Self.side * Self.side)
    }
}
