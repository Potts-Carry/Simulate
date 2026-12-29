import AuthenticationServices
import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Creates an account that is opened with a passkey.
struct PadCreateAccountPage: View {
    let settings: OidcSettings
    let relyingPartyId: String?
    let oidc: OidcSession
    let onCreated: () -> Void

    @State private var name = ""
    @State private var phase: AccountCreationPhase?
    @State private var failure: String?
    @State private var attempt: Task<Void, Never>?
    @State private var coordinator = PadPasskeyAuthCoordinator()

    private static let longestName = 32

    var body: some View {
        PadPage {
            PadSection(note: "No email address or password is needed. This \(PadDevice.name) keeps the passkey that opens the account.") {
                PadTextRow(
                    label: "Your name", detail: "Names the passkey", prompt: "Required",
                    text: Binding { name } set: { name = String($0.prefix(Self.longestName)) }
                )
                .textContentType(.givenName)
                .textInputAutocapitalization(.words)
                .disabled(phase != nil)
                PadDivider()
                step
                if let failure {
                    PadDivider()
                    PadStatusLabel(status: .stop, text: failure).padRow()
                }
            }
        }
        .navigationTitle("Create an account")
        .navigationBarTitleDisplayMode(.inline)
        .onDisappear(perform: stop)
    }

    @ViewBuilder
    private var step: some View {
        if let phase {
            PadPlaceholder(kind: .loading, title: Self.title(of: phase))
            if phase == .preparing {
                PadDivider()
                PadActionRow(title: "Cancel", action: stop)
            }
        } else {
            Button(action: create) { Text("Create account").frame(maxWidth: .infinity) }
                .padButton(isFirst: true)
                .controlSize(.large)
                .disabled(trimmedName.isEmpty)
                .padRow()
        }
    }

    private var trimmedName: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    private static func title(of phase: AccountCreationPhase) -> String {
        switch phase {
        case .preparing: "Preparing, this can take a moment"
        case .awaitingPasskey: "Waiting for the passkey"
        case .finishing: "Finishing"
        }
    }

    private func create() {
        failure = nil
        phase = .preparing
        attempt = Task {
            do {
                try await coordinator.createAccount(
                    settings: settings, relyingPartyId: relyingPartyId, into: oidc, displayName: trimmedName
                ) { reached in
                    // A step of an attempt that was stopped says nothing about the page.
                    if !Task.isCancelled { phase = reached }
                }
                phase = nil
                onCreated()
            } catch {
                guard !Task.isCancelled else { return }
                phase = nil
                failure = Self.isStoppedByPilot(error) ? nil : error.localizedDescription
            }
        }
    }

    private func stop() {
        attempt?.cancel()
        attempt = nil
        phase = nil
    }

    private static func isStoppedByPilot(_ error: Error) -> Bool {
        switch error {
        case is CancellationError: true
        case let error as URLError: error.code == .cancelled
        case let error as ASAuthorizationError: error.code == .canceled
        case let error as ASWebAuthenticationSessionError: error.code == .canceledLogin
        default: false
        }
    }
}
