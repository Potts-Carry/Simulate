import FlightDeckKit
import SwiftUI

/// Aircraft, time and rules of the flight, and the way to its briefing and filing.
struct PadPlanFlightSection: View {
    @Bindable var controller: FlightDeckController
    @Binding var tab: PadPlanTab
    @Binding var presented: PadPlanPresentation?
    let onBriefingLoaded: (LeidosBriefingBundle) -> Void

    private var plan: IcaoFlightPlan? { controller.authoritativePlanRecord?.plan }

    var body: some View {
        PadSection("Flight") {
            aircraft
            PadDivider()
            departure
            PadDivider()
            rules
            PadDivider()
            alternate
            if pilotIsIncomplete {
                PadDivider()
                Button { presented = .pilot } label: {
                    PadValueRow(
                        label: "Pilot", value: "", detail: "Filing needs your name, phone number and home base.",
                        status: .caution, opens: true
                    )
                }
                .buttonStyle(.plain)
            }
            PadDivider()
            PadPlanBriefingRow(controller: controller, presented: $presented, onBriefingLoaded: onBriefingLoaded)
            PadDivider()
            Button { tab = .file } label: {
                PadValueRow(label: "Flight plan", value: filingState, opens: true)
            }
            .buttonStyle(.plain)
        }
    }

    private var aircraft: some View {
        let vehicle = controller.selectedUserVehicle
        let name = Self.name(vehicle)
        return Menu {
            ForEach(controller.userVehicles) { other in
                Button {
                    if let id = UUID(uuidString: other.id) { controller.selectAircraft(id: id) }
                } label: {
                    let title = Self.name(other).isEmpty ? "Unnamed aircraft" : Self.name(other)
                    if other.id == vehicle.id { Label(title, systemImage: "checkmark") } else { Text(title) }
                }
            }
            Divider()
            Button("Manage aircraft", systemImage: "slider.horizontal.3") { presented = .aircraft }
        } label: {
            PadValueRow(
                label: "Aircraft", value: name.isEmpty ? "Not set up" : name, status: name.isEmpty ? .caution : nil,
                opens: true
            )
        }
        .buttonStyle(.plain)
    }

    private static func name(_ vehicle: UserVehicle) -> String {
        [vehicle.identity.registration, vehicle.identity.aircraftType.displayCode]
            .filter { !$0.isEmpty }.joined(separator: ", ")
    }

    private var departure: some View {
        let unix = plan?.departureSchedule.departureUtcUnix
        let isPast = unix.map { Date(timeIntervalSince1970: TimeInterval($0)) < Date() } ?? false
        let detail = unix.map {
            isPast ? "\(PadFormat.zulu($0)) has passed. Times below count from now." : PadFormat.zuluDay($0)
        }
        return PadControlRow(label: "Departure", detail: detail) {
            if unix == nil {
                Button("Set time") { setDeparture(Self.nextHalfHour()) }.frame(minHeight: PadStyle.target)
            } else {
                DatePicker("Departure, local time", selection: departureTime)
                    .labelsHidden()
                    .datePickerStyle(.compact)
            }
        }
    }

    private var rules: some View {
        HStack {
            Text("Rules").font(.padBody).accessibilityHidden(true)
            Spacer()
            Picker("Flight rules", selection: Binding {
                plan?.flightRules ?? .vfr
            } set: {
                _ = controller.applyFormAction(.setFlightRules($0))
            }) {
                Text("VFR").tag(FlightRules.vfr)
                Text("IFR").tag(FlightRules.ifr)
            }
            .pickerStyle(.segmented)
            .fixedSize()
        }
        .padRow()
    }

    @ViewBuilder
    private var alternate: some View {
        let idents = [PlanSlotId.alternate1, .alternate2].compactMap { controller.waypoints(for: $0).last?.ident }
        if idents.isEmpty {
            PadPlanAddAlternateRow(controller: controller)
        } else {
            PadValueRow(label: "Alternate", value: idents.joined(separator: ", "))
        }
    }

    private var departureTime: Binding<Date> {
        Binding {
            Date(timeIntervalSince1970: TimeInterval(plan?.departureSchedule.departureUtcUnix ?? 0))
        } set: {
            setDeparture($0)
        }
    }

    private func setDeparture(_ date: Date) {
        let zone = TimeZone.current
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = zone
        formatter.dateFormat = "MM/dd/yyyy HHmm"
        let parts = formatter.string(from: date).split(separator: " ").map(String.init)
        guard let day = parts.first, let time = parts.last else { return }
        _ = controller.applyFormAction(.setLocalDeparture(
            dateMmddyyyy: day, hhmm: time, tzOffsetMinutes: Int32(zone.secondsFromGMT(for: date) / 60),
            tzLabel: zone.identifier
        ))
    }

    /// At least half an hour from now, which leaves time to brief and file.
    private static func nextHalfHour(after now: Date = Date()) -> Date {
        let half = 30.0 * 60
        return Date(timeIntervalSince1970: ((now.timeIntervalSince1970 + half) / half).rounded(.up) * half)
    }

    private var pilotIsIncomplete: Bool {
        let contact = controller.pilotProfile.contact
        return [contact.fullName, contact.phone, contact.homeBase].contains {
            $0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        }
    }

    private var filingState: String {
        guard let record = controller.activeFlightPlanRecord, case let .filed(meta) = record.filing else {
            return "Not filed"
        }
        switch meta.status {
        case .proposed: return "Filed"
        case .active: return "Active"
        case .overdue: return "Overdue"
        case .closed: return "Closed"
        case .cancelled: return "Cancelled"
        }
    }
}

struct PadPlanAddAlternateRow: View {
    let controller: FlightDeckController
    @State private var isAsking = false
    @State private var airport = ""

    var body: some View {
        Button {
            airport = ""
            isAsking = true
        } label: {
            PadValueRow(label: "Alternate", value: "None", opens: true)
        }
        .buttonStyle(.plain)
        .alert("Add an alternate", isPresented: $isAsking) {
            TextField("Airport, for example KABE", text: $airport)
                .textInputAutocapitalization(.characters)
                .autocorrectionDisabled()
            Button("Add") {
                let code = airport.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
                if !code.isEmpty { _ = controller.applyFormAction(.setAlternate1(code)) }
            }
            Button("Cancel", role: .cancel) {}
        }
    }
}

/// State of the official briefing and the way to get one.
struct PadPlanBriefingRow: View {
    let controller: FlightDeckController
    @Binding var presented: PadPlanPresentation?
    let onBriefingLoaded: (LeidosBriefingBundle) -> Void

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Official briefing").font(.padBody)
                if let failure = controller.briefingErrorMessage {
                    PadStatusLabel(status: .caution, text: failure)
                } else if let briefing = controller.activeBriefing {
                    TimelineView(.everyMinute) { _ in
                        Text("Received \(PadFormat.age(since: briefing.fetchedAt))")
                            .font(.padNote)
                            .foregroundStyle(.secondary)
                    }
                } else {
                    Text("Weather, NOTAMs and TFRs from Flight Service, on record under your name.")
                        .font(.padNote)
                        .foregroundStyle(.secondary)
                }
                if let unread = controller.compiledRoute(for: .active)?.unresolvedTokens, !unread.isEmpty {
                    PadStatusLabel(
                        status: .caution,
                        text: "The briefing follows the points of the route. It leaves out \(unread.joined(separator: ", "))."
                    )
                }
                if let missing = controller.compiledRoute(for: .active)?.missingPointsNote {
                    PadStatusLabel(status: .caution, text: missing)
                }
            }
            Spacer(minLength: PadStyle.Space.medium)
            if controller.isFetchingBriefing {
                ProgressView()
            } else {
                Button(controller.activeBriefing == nil ? "Get briefing" : "Update", action: brief)
                    .buttonStyle(.bordered)
            }
            if controller.activeBriefing != nil { more }
        }
        .padRow()
    }

    private var more: some View {
        Menu {
            Toggle("Show on map", isOn: Binding {
                controller.briefingOverlayVisible
            } set: {
                controller.setBriefingOverlayVisible($0)
            })
            Button("Remove briefing", systemImage: "trash", role: .destructive) { controller.clearActiveBriefing() }
        } label: {
            Image(systemName: "ellipsis.circle").frame(width: PadStyle.target, height: PadStyle.target)
        }
        .accessibilityLabel("Briefing actions")
    }

    private func brief() {
        if BriefingSettingsStore().needsSignIn {
            presented = .account
            return
        }
        Task {
            if let briefing = await controller.requestCurrentRouteBriefing() { onBriefingLoaded(briefing) }
        }
    }
}
