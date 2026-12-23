import SwiftUI

extension View {
    /// Style of a step the pilot can take. Only the one that has to come first is prominent.
    @ViewBuilder
    func padButton(isFirst: Bool) -> some View {
        if isFirst {
            buttonStyle(.borderedProminent)
        } else {
            buttonStyle(.bordered)
        }
    }
}
