import SwiftUI

/// Content that opens something when tapped, or only stands there when there is nothing to open.
///
/// A disabled button dims what it shows, and a dimmed hazard or value reads as one that does not count.
struct PadRowButton<Content: View>: View {
    let action: (() -> Void)?
    @ViewBuilder let content: Content

    var body: some View {
        if let action {
            Button(action: action) { content }.buttonStyle(.plain)
        } else {
            content.accessibilityElement(children: .combine)
        }
    }
}
