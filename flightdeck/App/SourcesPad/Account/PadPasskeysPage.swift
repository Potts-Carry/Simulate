import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Lists the passkeys that open the account, adds one and deletes one.
struct PadPasskeysPage: View {
    @State private var model: PadPasskeysModel
    @State private var name = ""
    @State private var unwanted: AccountPasskey?

    init(settings: OidcSettings, relyingPartyId: String?, oidc: OidcSession, controller: FlightDeckController?) {
        _model = State(
            initialValue: PadPasskeysModel(
                settings: settings, relyingPartyId: relyingPartyId, oidc: oidc, controller: controller
            )
        )
    }

    var body: some View {
        PadPage {
            switch model.list {
            case .loading:
                PadSection { PadPlaceholder(kind: .loading, title: "Loading passkeys") }
            case let .failed(message):
                PadSection {
                    PadPlaceholder(kind: .failed, title: "The passkeys are not available", message: message)
                    PadDivider()
                    PadActionRow(title: "Try again") { Task { await model.load() } }
                }
            case .needsConfirmation:
                confirmation
            case let .loaded(passkeys):
                list(passkeys)
                if !passkeys.isEmpty { addition }
            }
        }
        .navigationTitle("Passkeys")
        .navigationBarTitleDisplayMode(.inline)
        // Leaving would not stop a change that has begun, only hide how it ends.
        // Not on the page itself: with a value there, the stack rebuilds the page thousands of times as it opens.
        .background { if model.step != nil { Color.clear.navigationBarBackButtonHidden() } }
        .interactiveDismissDisabled(model.step != nil)
        .task { await model.load() }
        .alert(
            "Delete the passkey “\(unwanted?.name ?? "")”?",
            isPresented: Binding { unwanted != nil } set: { if !$0 { unwanted = nil } },
            presenting: unwanted
        ) { passkey in
            Button("Delete", role: .destructive) { Task { await model.delete(name: passkey.name) } }
            Button("Cancel", role: .cancel) {}
        } message: { _ in
            Text("It no longer opens the account, and all other devices are signed out. Delete it in your password manager as well.")
        }
    }

    private var confirmation: some View {
        PadSection(note: "Your last sign-in is too long ago to change passkeys.") {
            if model.step != nil {
                PadPlaceholder(kind: .loading, title: "Waiting for the passkey")
            } else {
                Button { Task { await model.confirmAccount() } } label: {
                    Label("Confirm it is you", systemImage: "person.badge.key").frame(maxWidth: .infinity)
                }
                .padButton(isFirst: true)
                .controlSize(.large)
                .padRow()
            }
            failure
        }
    }

    private func list(_ passkeys: [AccountPasskey]) -> some View {
        PadSection("On this account", note: Self.note(count: passkeys.count)) {
            if passkeys.isEmpty {
                PadPlaceholder(
                    kind: .empty, title: "No passkeys", message: "Add the first one on the account page on the web."
                )
            }
            ForEach(passkeys) { passkey in
                if passkey.id != passkeys.first?.id { PadDivider() }
                row(passkey, canDelete: passkeys.count > 1)
            }
            if model.deleted != nil {
                if let step = model.step {
                    PadDivider()
                    PadPlaceholder(kind: .loading, title: Self.title(of: step))
                }
                failure
            }
        }
    }

    private func row(_ passkey: AccountPasskey, canDelete: Bool) -> some View {
        HStack(spacing: PadStyle.Space.medium) {
            PadRowLabel(
                text: passkey.name,
                detail: "Added \(passkey.registered.formatted(date: .abbreviated, time: .omitted))"
            )
            Spacer(minLength: PadStyle.Space.medium)
            if canDelete {
                Button(role: .destructive) { unwanted = passkey } label: {
                    Image(systemName: "trash")
                        .foregroundStyle(PadTheme.warning)
                        .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(model.step != nil)
                .accessibilityLabel("Delete the passkey \(passkey.name)")
            }
        }
        .padRow()
    }

    private static func note(count: Int) -> String? {
        switch count {
        case 0: nil
        case 1: "The account always keeps one passkey."
        default: "Any of these opens the account."
        }
    }

    private var addition: some View {
        PadSection(
            "Add a passkey",
            note: "First confirm a passkey you have, then create the new one. For an Android phone or another tablet, choose “Save on Other Device” and scan the code with it."
        ) {
            PadTextRow(
                label: "Name", detail: "To tell your passkeys apart", prompt: "Required", isCorrectedWhileTyping: true,
                text: Binding { name } set: { name = PasskeyName.corrected($0) }
            )
            .textInputAutocapitalization(.words)
            .disabled(model.step != nil)
            PadDivider()
            if let step = model.step, model.deleted == nil {
                PadPlaceholder(kind: .loading, title: Self.title(of: step))
            } else {
                Button(action: add) { Text("Add a passkey").frame(maxWidth: .infinity) }
                    .padButton(isFirst: true)
                    .controlSize(.large)
                    .disabled(PasskeyName.final(name).isEmpty || model.step != nil)
                    .padRow()
            }
            if model.deleted == nil { failure }
            if let success = model.success {
                PadDivider()
                PadStatusLabel(status: .good, text: success).padRow()
            }
            if model.withoutSync != nil, model.step == nil { sync }
        }
    }

    @ViewBuilder
    private var sync: some View {
        PadDivider()
        PadStatusLabel(status: .caution, text: "It cannot open your synced data on a new device yet").padRow()
        PadDivider()
        PadActionRow(title: "Let it open the synced data", detail: "Asks for the new passkey once more") {
            Task { await model.shareSync() }
        }
    }

    @ViewBuilder
    private var failure: some View {
        if let failure = model.failure {
            PadDivider()
            PadStatusLabel(status: .stop, text: failure).padRow()
        }
    }

    private static func title(of step: PadPasskeysModel.Step) -> String {
        switch step {
        case .confirming: "Confirm a passkey you have"
        case .creating: "Create the new passkey"
        case .saving: "Saving"
        case .deleting: "Deleting"
        case .sharing: "Waiting for the new passkey"
        }
    }

    private func add() {
        Task {
            if await model.add(name: name) { name = "" }
        }
    }
}
