import AuthenticationServices
import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Whether this device has the same pilot, aircraft and flight plans as the pilot's other devices.
struct PadAccountSyncSection: View {
    let controller: FlightDeckController

    @State private var isUnlocking = false
    @State private var failure: String?
    @State private var coordinator = PadPasskeyAuthCoordinator()
    private let store = BriefingSettingsStore()

    var body: some View {
        PadSection(
            "Sync between devices",
            note: "Pilot, aircraft and flight plans are encrypted end to end. Only your own devices can read them."
        ) {
            state
            if controller.docSyncUiState == .needsPasskeyUnlock,
               let settings = store.oidcSettings(), let session = store.oidcSession {
                PadDivider()
                PadActionRow(title: "Unlock with a passkey") {
                    Task { await unlock(settings, session) }
                }
                .disabled(isUnlocking)
            }
            if let failure {
                PadDivider()
                PadStatusLabel(status: .stop, text: "Sync was not unlocked: \(failure)").padRow()
            }
        }
    }

    @ViewBuilder
    private var state: some View {
        if isUnlocking {
            PadPlaceholder(kind: .loading, title: "Unlocking")
        } else {
            switch controller.docSyncUiState {
            case let .synced(date):
                PadStatusLabel(status: .good, text: "Up to date, last checked at \(PadFormat.zulu(date))").padRow()
            case .syncing:
                PadPlaceholder(kind: .loading, title: "Syncing")
            case .offline:
                PadStatusLabel(
                    status: .caution, text: "Not connected. Changes are sent when the connection is back."
                ).padRow()
            case .needsPasskeyUnlock:
                PadStatusLabel(status: .caution, text: "Locked until you confirm your passkey on this device").padRow()
            case .signedOut:
                PadStatusLabel(status: .note, text: "Sign in to keep your devices the same").padRow()
            }
        }
    }

    private func unlock(_ settings: OidcSettings, _ session: OidcSession) async {
        isUnlocking = true
        failure = nil
        defer { isUnlocking = false }
        do {
            try await coordinator.unlockSyncWithPasskey(
                settings: settings, relyingPartyId: store.oidcRelyingPartyId(), into: session
            )
            await controller.runDocSyncCycle(online: true)
        } catch let error as ASAuthorizationError where error.code == .canceled {
            // The pilot closed the passkey sheet.
        } catch {
            failure = error.localizedDescription
        }
    }
}
