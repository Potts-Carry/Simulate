import FlightDeckKit
import SwiftUI

private struct ClearanceDeliveryProviderKey: EnvironmentKey {
    static let defaultValue: any ClearanceDeliveryProvider = UnavailableClearanceProvider()
}

extension EnvironmentValues {
    /// Service that delivers departure clearances by data. No airport offers one until a provider
    /// is injected.
    var clearanceDeliveryProvider: any ClearanceDeliveryProvider {
        get { self[ClearanceDeliveryProviderKey.self] }
        set { self[ClearanceDeliveryProviderKey.self] = newValue }
    }
}
