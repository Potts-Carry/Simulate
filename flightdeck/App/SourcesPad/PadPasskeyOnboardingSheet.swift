import AuthenticationServices
import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Explicit user-driven passkey sign-in and account-creation sheet.
/// Never auto-prompts or re-prompts on dismissal; waits cleanly for a user tap.
struct PadPasskeyOnboardingSheet: View {
    let settings: OidcSettings
    let relyingPartyId: String?
    let oidc: OidcSession
    var onSignedIn: (() -> Void)? = nil

    @Environment(\.dismiss) private var dismiss
    @State private var authCoordinator = PadPasskeyAuthCoordinator()
    @State private var showingCreateAccount: Bool
    @State private var displayName = ""
    @State private var activeAction: ActionKind?
    @State private var creationPhase: AccountCreationPhase?
    @State private var errorMessage: String?
    @State private var activeTask: Task<Void, Never>?

    private enum ActionKind: Equatable {
        case passkeySignIn
        case createAccount
        case webSignIn
    }

    init(
        settings: OidcSettings,
        relyingPartyId: String?,
        oidc: OidcSession,
        initialErrorMessage: String? = nil,
        startInCreateAccount: Bool = false,
        onSignedIn: (() -> Void)? = nil
    ) {
        self.settings = settings
        self.relyingPartyId = relyingPartyId
        self.oidc = oidc
        self.onSignedIn = onSignedIn
        _showingCreateAccount = State(initialValue: startInCreateAccount)
        _errorMessage = State(initialValue: initialErrorMessage)
    }

    private var trimmedDisplayName: String {
        displayName.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    VStack(alignment: .leading, spacing: 6) {
                        Label("Sign in to Sokoly EFB", systemImage: "person.badge.key")
                            .font(.headline)
                        Text("Use an existing passkey on this or a nearby device, or create a new passkey account without an email or password.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    .padding(.vertical, 4)
                }

                Section {
                    Button {
                        runPasskeySignIn()
                    } label: {
                        HStack {
                            Label("Sign in with a passkey", systemImage: "person.badge.key.fill")
                            Spacer()
                            if activeAction == .passkeySignIn {
                                ProgressView()
                            }
                        }
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(activeAction != nil)

                    Button {
                        errorMessage = nil
                        showingCreateAccount = true
                    } label: {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Label("Create a new account", systemImage: "person.crop.circle.badge.plus")
                                Text("First time here")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Image(systemName: "chevron.right")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.tertiary)
                        }
                    }
                    .disabled(activeAction != nil)

                    Button {
                        runWebSignIn()
                    } label: {
                        HStack {
                            Label("Sign in on the web", systemImage: "safari")
                            Spacer()
                            if activeAction == .webSignIn {
                                ProgressView()
                            }
                        }
                    }
                    .disabled(activeAction != nil)
                }

                if let errorMessage, !errorMessage.isEmpty {
                    Section {
                        Text(errorMessage)
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle("Account")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Not now") {
                        cancelActiveTask()
                        dismiss()
                    }
                }
            }
            .navigationDestination(isPresented: $showingCreateAccount) {
                createAccountView
            }
            .onDisappear {
                cancelActiveTask()
            }
        }
    }

    private var createAccountView: some View {
        Form {
            Section {
                TextField("Display name", text: $displayName)
                    .textContentType(.givenName)
                    .textInputAutocapitalization(.words)
                    .disabled(activeAction != nil)
                    .onChange(of: displayName) { _, next in
                        if next.count > 32 {
                            displayName = String(next.prefix(32))
                        }
                    }
            } header: {
                Text("Display name")
            } footer: {
                Text("Required, up to 32 characters (\(trimmedDisplayName.count)/32). Used to label this passkey in your Keychain.")
            }

            if activeAction == .createAccount, creationPhase == .preparing {
                Section {
                    HStack(spacing: 10) {
                        ProgressView()
                        Text("Preparing…")
                            .font(.subheadline)
                        Spacer()
                        Button("Cancel", role: .cancel) {
                            cancelActiveTask()
                        }
                    }
                }
            } else {
                Section {
                    Button {
                        runCreateAccount()
                    } label: {
                        HStack {
                            Label("Create a new account", systemImage: "person.crop.circle.badge.plus")
                            Spacer()
                            if activeAction == .createAccount {
                                ProgressView()
                            }
                        }
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(trimmedDisplayName.isEmpty || activeAction != nil)
                } footer: {
                    Text("Protected by on-device proof of work before saving a passkey.")
                }
            }

            if let errorMessage, !errorMessage.isEmpty {
                Section {
                    Text(errorMessage)
                        .font(.footnote)
                        .foregroundStyle(.red)
                }
            }
        }
        .navigationTitle("Create a new account")
        .navigationBarTitleDisplayMode(.inline)
        .onDisappear {
            cancelActiveTask()
        }
    }

    private func cancelActiveTask() {
        activeTask?.cancel()
        activeTask = nil
        activeAction = nil
        creationPhase = nil
    }

    private func runPasskeySignIn() {
        activeTask?.cancel()
        activeTask = Task {
            activeAction = .passkeySignIn
            errorMessage = nil
            defer {
                activeAction = nil
                activeTask = nil
            }
            do {
                try await authCoordinator.signIn(
                    settings: settings,
                    relyingPartyId: relyingPartyId,
                    into: oidc,
                    mode: .interactive
                )
                onSignedIn?()
                dismiss()
            } catch {
                handleActionError(error)
            }
        }
    }

    private func runCreateAccount() {
        let name = String(trimmedDisplayName.prefix(32))
        guard !name.isEmpty else { return }
        activeTask?.cancel()
        activeTask = Task {
            activeAction = .createAccount
            creationPhase = .preparing
            errorMessage = nil
            defer {
                activeAction = nil
                creationPhase = nil
                activeTask = nil
            }
            do {
                try await authCoordinator.createAccount(
                    settings: settings,
                    relyingPartyId: relyingPartyId,
                    into: oidc,
                    displayName: name
                ) { phase in
                    creationPhase = phase
                }
                onSignedIn?()
                dismiss()
            } catch is CancellationError {
                errorMessage = nil
            } catch let urlErr as URLError where urlErr.code == .cancelled {
                errorMessage = nil
            } catch {
                handleActionError(error)
            }
        }
    }

    private func runWebSignIn() {
        activeTask?.cancel()
        activeTask = Task {
            activeAction = .webSignIn
            errorMessage = nil
            defer {
                activeAction = nil
                activeTask = nil
            }
            do {
                try await authCoordinator.signInInBrowser(settings: settings, into: oidc)
                onSignedIn?()
                dismiss()
            } catch let webErr as ASWebAuthenticationSessionError where webErr.code == .canceledLogin {
                errorMessage = nil
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func handleActionError(_ error: Error) {
        if let authError = error as? ASAuthorizationError, authError.code == .canceled {
            errorMessage = nil
            return
        }
        if let webError = error as? ASWebAuthenticationSessionError, webError.code == .canceledLogin {
            errorMessage = nil
            return
        }
        if let challengeError = error as? AuthorizationChallengeError {
            errorMessage = challengeError.localizedDescription
            return
        }
        errorMessage = error.localizedDescription
    }
}
