import FlightDeckKit
import MessageUI
import SwiftUI

/// The mail sheet of the system, filled in. The pilot reads and sends it.
struct PadMailComposer: UIViewControllerRepresentable {
    let mail: DcFrzFilingView.Mail
    let onDone: (_ wasSent: Bool) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(onDone: onDone) }

    func makeUIViewController(context: Context) -> MFMailComposeViewController {
        let composer = MFMailComposeViewController()
        composer.mailComposeDelegate = context.coordinator
        composer.setToRecipients([mail.to])
        composer.setSubject(mail.subject)
        composer.setMessageBody(mail.body, isHTML: false)
        return composer
    }

    func updateUIViewController(_ composer: MFMailComposeViewController, context: Context) {}

    final class Coordinator: NSObject, MFMailComposeViewControllerDelegate {
        private let onDone: (Bool) -> Void

        init(onDone: @escaping (Bool) -> Void) { self.onDone = onDone }

        func mailComposeController(
            _ controller: MFMailComposeViewController, didFinishWith result: MFMailComposeResult, error: Error?
        ) {
            onDone(result == .sent)
        }
    }
}
