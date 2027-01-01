import CoreGraphics
import Foundation

/// Lines the head-up display up with the view it is drawn over.
public enum HudRegistration {
    /// The frame that the display is drawn in, in its own units. It keeps its shape and is fitted into the room there is.
    static let designFrame = CGSize(width: 1280, height: 960)

    /// The angle between the upper and the lower edge of the drawn frame. With it a degree is as long on the display as
    /// in the view behind it, so the horizon and the runway lie on those of the view.
    public static func fieldOfViewRad(fittedInto room: CGSize, over view: CGSize, viewFieldOfViewRad: Double) -> Double {
        let drawnHeight = min(room.height, room.width * designFrame.height / designFrame.width)
        return 2 * atan(tan(viewFieldOfViewRad / 2) * Double(drawnHeight / max(view.height, 1)))
    }
}
