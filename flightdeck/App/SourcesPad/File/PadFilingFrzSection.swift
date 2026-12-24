import FlightDeckKit
import MessageUI
import SwiftUI

/// Filing by phone with Washington Center. Rust decides when it is needed and has all the words.
struct PadFilingFrzSection: View {
    let model: PadFilingModel
    let filing: DcFrzFilingView

    @Environment(\.openURL) private var openURL
    @State private var writesMail = false
    @State private var trouble: Trouble?

    /// Why a link did not open. It is shown at the button of that link.
    private struct Trouble {
        let address: String
        let text: String
    }

    var body: some View {
        PadSection(filing.title) {
            Text(filing.detail).font(.padBody).padRow()
            if let unit = filing.unit {
                PadDivider()
                mail(unit.mail)
                ForEach(unit.checklist, id: \.self) { line in
                    PadDivider()
                    PadStatusLabel(status: .note, text: line).padRow()
                }
                PadDivider()
                phone(unit.call, isNext: unit.step != .confirmed)
                PadDivider()
                confirmation(unit)
                PadDivider()
                phone(unit.clearance, isNext: false)
            }
            PadDivider()
            notice
        }
        .sheet(isPresented: $writesMail) {
            if let mail = filing.unit?.mail {
                PadMailComposer(mail: mail) { wasSent in
                    writesMail = false
                    if wasSent { model.send(.markDcFrzTextSent) }
                }
                .ignoresSafeArea()
            }
        }
        .onChange(of: filing) { trouble = nil }
    }

    // MARK: Mail

    private func mail(_ mail: DcFrzFilingView.Mail) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            PadRowLabel(text: "Mail to \(mail.to)", detail: mail.note)
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                Text(mail.subject).font(.padDetail).foregroundStyle(.secondary)
                Text(mail.body)
                    .font(.padCode)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .accessibilityElement(children: .combine)
            HStack(spacing: PadStyle.Space.medium) {
                Button("Write mail") { write(mail) }
                Button("Copy text") {
                    UIPasteboard.general.string = mail.body
                    model.send(.markDcFrzTextSent)
                    model.report("Flight plan copied")
                }
            }
            .buttonStyle(.bordered)
            .disabled(mail.blockedReason != nil)
            if let reason = mail.blockedReason ?? trouble(at: mail.url) {
                PadStatusLabel(status: .caution, text: reason)
            }
        }
        .padRow()
    }

    /// Without an account in Mail, another mail app can still take the message.
    private func write(_ mail: DcFrzFilingView.Mail) {
        if MFMailComposeViewController.canSendMail() {
            writesMail = true
            return
        }
        let missing = "No mail is set up on this device. Copy the text, or read it out on the phone."
        open(mail.url, orSay: missing) { model.send(.markDcFrzTextSent) }
    }

    // MARK: Phone

    private func phone(_ phone: DcFrzFilingView.Phone, isNext: Bool) -> some View {
        let problem = trouble(at: phone.url)
        return PadControlRow(
            label: phone.label, detail: problem ?? phone.number, status: problem == nil ? nil : .caution
        ) {
            Button("Call") {
                open(phone.url, orSay: "This device cannot call. Dial \(phone.number).")
            }
            .padButton(isFirst: isNext)
            .accessibilityLabel("\(phone.label), \(phone.number)")
        }
    }

    private func confirmation(_ unit: DcFrzFilingView.Unit) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            if let text = unit.stepText {
                let time = unit.stepAtUnix.map { " \(PadFormat.zuluDay($0))" } ?? ""
                PadStatusLabel(status: Self.status(of: unit.step), text: text + time)
            }
            HStack(spacing: PadStyle.Space.medium) {
                if unit.step != .confirmed {
                    Button("They have the plan") { model.send(.confirmDcFrzCall) }
                }
                if unit.step != .notStarted {
                    Button("Undo") { model.send(.clearDcFrzCall) }
                }
            }
            .buttonStyle(.bordered)
        }
        .padRow()
    }

    private static func status(of step: DcFrzFilingView.Step) -> PadStatus {
        switch step {
        case .notStarted, .prepared: .note
        case .confirmed: .good
        case .changed: .caution
        }
    }

    // MARK: Rules

    @ViewBuilder
    private var notice: some View {
        if let url = URL(string: filing.notice.url) {
            Link(destination: url) {
                PadValueRow(label: "Rules of the zone", value: filing.notice.label, opens: true)
            }
            .buttonStyle(.plain)
        }
    }

    private func trouble(at address: String) -> String? {
        trouble?.address == address ? trouble?.text : nil
    }

    private func open(_ address: String, orSay text: String, then: @escaping () -> Void = {}) {
        trouble = nil
        let finish = { (isOpen: Bool) in
            if isOpen { then() } else { trouble = Trouble(address: address, text: text) }
        }
        guard let url = URL(string: address) else { return finish(false) }
        openURL(url, completion: finish)
    }
}
