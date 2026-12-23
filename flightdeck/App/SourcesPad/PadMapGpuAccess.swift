import UIKit

/// Says when the maps may send work to the GPU.
///
/// iPadOS refuses GPU work from an app in the background, and it does so silently: the whole
/// command buffer is dropped with the sizes and textures it carried, while the renderer goes on as
/// if they had arrived. The system also lays the app out in other sizes there, for its app-switcher
/// pictures, so a resize can ask for a frame while none can be drawn.
@MainActor
enum PadMapGpuAccess {
    static var isAllowed: Bool {
        UIApplication.shared.applicationState != .background
    }
}
