import FlightDeckKit
import SwiftUI

/// Keep receiver ages moving even when the radio falls silent.
struct PadFisBReception: View {
    let controller: FlightDeckController
    @State private var snapshot: FisBReception?

    var body: some View {
        PadSection("FIS-B") {
            Text("Coverage may be incomplete. Check the full NOTAMs.")
                .font(.padBody).foregroundStyle(.secondary).padRow()
            if let snapshot {
                ForEach(snapshot.notices, id: \.self) { notice in
                    PadDivider()
                    Text(verbatim: notice).font(.padBody).padRow()
                }
                ForEach(snapshot.products) { product in
                    PadDivider()
                    PadValueRow(label: product.label, value: product.detail)
                    ForEach(product.reasons, id: \.self) { reason in
                        Text(verbatim: reason).font(.padBody).foregroundStyle(.secondary).padRow()
                    }
                }
                ForEach(snapshot.errors, id: \.self) { error in
                    Text(verbatim: error).font(.padBody).padRow()
                }
            } else {
                Text("Reception unknown").font(.padBody).padRow()
            }
        }
        .task {
            while !Task.isCancelled {
                let next = controller.fisBReception()
                if snapshot != next { snapshot = next }
                do { try await Task.sleep(for: .seconds(1)) } catch { return }
            }
        }
    }
}
