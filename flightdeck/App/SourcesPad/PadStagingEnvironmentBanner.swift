#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI

/// Compact staging/test environment indicator compiled **only** when `FLIGHTDECK_STAGING` is set.
///
/// Completely omitted from Production builds so real flight screens remain uncluttered.
struct PadStagingEnvironmentBanner: View {
    var subtitle: String? = nil
    @State private var isExpanded = false

    private let store = BriefingSettingsStore()

    private var relayHost: String {
        store.loadSettings().normalizedBaseURL?.host ?? "unconfigured"
    }

    private var oidcHost: String {
        store.oidcSettings()?.issuer.host ?? "none"
    }

    private var bundleId: String {
        Bundle.main.bundleIdentifier ?? "unknown"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button {
                withAnimation(.easeInOut(duration: 0.16)) {
                    isExpanded.toggle()
                }
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "flask.fill")
                        .font(.caption.weight(.bold))
                        .foregroundStyle(.black.opacity(0.85))
                    VStack(alignment: .leading, spacing: 1) {
                        HStack(spacing: 6) {
                            Text("STAGING")
                                .font(.caption2.weight(.heavy))
                                .tracking(0.6)
                                .foregroundStyle(.black)
                            Text("· \(relayHost)")
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(.black.opacity(0.78))
                                .lineLimit(1)
                        }
                        if let subtitle {
                            Text(subtitle)
                                .font(.caption2.weight(.medium))
                                .foregroundStyle(.black.opacity(0.75))
                                .lineLimit(1)
                        }
                    }
                    Spacer(minLength: 4)
                    Image(systemName: isExpanded ? "chevron.up" : "chevron.down")
                        .font(.caption2.weight(.bold))
                        .foregroundStyle(.black.opacity(0.65))
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(Color.orange.opacity(0.92), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Staging environment details")

            if isExpanded {
                VStack(alignment: .leading, spacing: 3) {
                    detailRow("Bundle ID", bundleId)
                    detailRow("Relay", store.loadSettings().baseURLString)
                    detailRow("OIDC", oidcHost)
                    detailRow("RP ID", store.oidcRelyingPartyId() ?? "none")
                    detailRow("FQT NOTAMs", "Allowed (staging-env)")
                }
                .font(.caption2)
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(Color.orange.opacity(0.16), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
        }
    }

    private func detailRow(_ label: String, _ value: String) -> some View {
        HStack(spacing: 6) {
            Text(label)
                .foregroundStyle(.secondary)
            Spacer(minLength: 8)
            Text(value)
                .font(.caption2.monospaced())
                .foregroundStyle(.primary)
                .lineLimit(1)
                .truncationMode(.middle)
        }
    }
}
#endif
