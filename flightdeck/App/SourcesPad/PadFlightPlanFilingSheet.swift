import SwiftUI
import FlightDeckKit

/// Thin SwiftUI modal wrapper around `PadIcaoFlightPlanFormContent`.
struct PadFlightPlanFilingSheet: View {
    @Bindable var controller: FlightDeckController
    var initialRecord: FlightPlanRecord
    @Environment(\.dismiss) private var dismiss

    @State private var latestRecord: FlightPlanRecord?
    @State private var isSyncing: Bool = false
    @State private var errorMessage: String?
    @State private var externalNotice: String?

    var body: some View {
        NavigationStack {
            PadIcaoFlightPlanFormContent(
                controller: controller,
                recordOverride: initialRecord,
                onNotice: { externalNotice = $0 },
                onRecordChanged: { latestRecord = $0 }
            )
            .navigationTitle("ICAO Flight Plan")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") { dismiss() }
                }
                ToolbarItemGroup(placement: .confirmationAction) {
                    if isFiledRecord {
                        Button {
                            Task { @MainActor in
                                await syncFromRelay()
                            }
                        } label: {
                            if isSyncing {
                                ProgressView()
                            } else {
                                Label("Sync", systemImage: "arrow.clockwise")
                            }
                        }
                        .disabled(isSyncing)
                    }
                    Button("Save Draft") {
                        let rec = latestRecord ?? initialRecord
                        do {
                            if controller.authoritativePlanRecord?.id == rec.id {
                                controller.commitAuthoritativePlan(rec, recordUndo: false, preserveRuntimeActiveId: true)
                            } else {
                                try controller.saveFlightPlanRecord(rec)
                            }
                            dismiss()
                        } catch {
                            errorMessage = error.localizedDescription
                        }
                    }
                }
            }
            .alert("Flight Plan Error", isPresented: Binding(
                get: { errorMessage != nil },
                set: { if !$0 { errorMessage = nil } }
            )) {
                Button("OK", role: .cancel) { errorMessage = nil }
            } message: {
                Text(errorMessage ?? "")
            }
            .onAppear {
                latestRecord = initialRecord
            }
            .onChange(of: externalNotice) { _, _ in
                // Handled inline inside PadIcaoFlightPlanFormContent
            }
        }
    }

    private var isFiledRecord: Bool {
        let rec = latestRecord ?? initialRecord
        if case .filed = rec.filing { return true }
        return false
    }

    @MainActor
    private func syncFromRelay() async {
        guard !isSyncing else { return }
        let targetRecord = latestRecord ?? initialRecord
        guard case .filed = targetRecord.filing else { return }
        isSyncing = true
        defer { isSyncing = false }
        let now = Int64(Date().timeIntervalSince1970)
        do {
            let updated = try await controller.syncFlightPlanFromRelay(record: targetRecord, nowUnix: now)
            latestRecord = updated
            if controller.authoritativePlanRecord?.id == updated.id {
                controller.commitAuthoritativePlan(updated, recordUndo: false, preserveRuntimeActiveId: true)
            }
            errorMessage = nil
        } catch {
            errorMessage = "Sync failed: \(error.localizedDescription)"
        }
    }
}

/// Reusable live ICAO flight-plan form shared by `PadFlightPlanFilingSheet` and `PadFplAndGcsSheet`'s `ICAO Form` tab.
/// Strictly driven by Rust `FlightPlanFormState` & `FlightPlanFormAction` (Groups A-H) and routed through
/// `controller.applyFormAction(...)` when editing the authoritative active plan.
struct PadIcaoFlightPlanFormContent: View {
    @Bindable var controller: FlightDeckController
    var recordOverride: FlightPlanRecord? = nil
    var onNotice: ((String?) -> Void)? = nil
    var onRecordChanged: ((FlightPlanRecord) -> Void)? = nil

    @State private var vm: FlightPlanFormState?
    @State private var arrivalCloseLocation: String = ""
    @State private var isSubmitting: Bool = false
    @State private var isSyncing: Bool = false
    @State private var errorMessage: String?
    @State private var lastActionNotice: String?
    @State private var isAccountSheetPresented: Bool = false
    @State private var useZuluTime: Bool = true
    @State private var departureTzIdentifier: String = TimeZone.current.identifier
    @State private var savedRegistrationForToggle: String = ""
    @State private var fallbackDepartureDate: Date = Date().addingTimeInterval(3600)
    @State private var activationDepartureDate: Date = Date()

    private static let standbyAmber = Color(red: 0.96, green: 0.69, blue: 0.25)
    private static let alternateBlue = Color(red: 0.49, green: 0.77, blue: 0.98)

    private var isEditingAuthoritative: Bool {
        guard let override = recordOverride else { return true }
        return controller.authoritativePlanRecord?.id == override.id
    }

    var body: some View {
        Form {
            #if FLIGHTDECK_STAGING
            Section {
                PadStagingEnvironmentBanner(subtitle: "Leidos Lab · Not Live ATC")
                    .listRowInsets(EdgeInsets(top: 4, leading: 0, bottom: 4, trailing: 0))
                    .listRowBackground(Color.clear)
            }
            #endif
            if let vm {
                slotSwitcherAndStandbySection(vm: vm)

                statusHeaderSection(vm: vm)

                if let blocked = vm.authBlockedReason {
                    let statusMessage: String = switch controller.filingAuthStatus {
                    case let .emailUnverified(_, _, _, reason), let .signInRequired(reason), let .oidcNotConfigured(reason):
                        reason
                    case .authenticated:
                        blocked
                    }
                    Section {
                        VStack(alignment: .leading, spacing: 10) {
                            Label(statusMessage, systemImage: "lock.shield")
                                .font(.callout)
                                .foregroundStyle(.red)
                            Button {
                                isAccountSheetPresented = true
                            } label: {
                                Label(
                                    controller.isOidcFilingConfigured
                                        ? "Sign in with Passkey / OIDC"
                                        : "Account & OIDC Settings…",
                                    systemImage: controller.isOidcFilingConfigured
                                        ? "person.badge.key"
                                        : "person.crop.circle"
                                )
                            }
                            .buttonStyle(.borderedProminent)
                        }
                        .padding(.vertical, 4)
                    }
                }

                if controller.activeFplEditingSlot == .standby, let standby = vm.record.standby {
                    standbyEditorSection(vm: vm, standby: standby)
                }

                Section("Aircraft & Flight Rules (Items 7-9)") {
                    Picker("Flight Rules", selection: Binding(
                        get: { vm.record.plan.flightRules },
                        set: { dispatch(.setFlightRules($0)) }
                    )) {
                        ForEach(FlightRules.allCases, id: \.self) { r in
                            Text(r.rawValue).tag(r)
                        }
                    }
                    .pickerStyle(.segmented)
                    .disabled(!vm.canEditFlightRules)

                    Picker("Flight Type (Item 8)", selection: Binding(
                        get: { vm.record.plan.flightType },
                        set: { dispatch(.setFlightType($0)) }
                    )) {
                        Text("None (Optional)").tag(FlightType?.none)
                        Text("S — Scheduled air service").tag(FlightType?.some(.S))
                        Text("N — Non-scheduled air transport").tag(FlightType?.some(.N))
                        Text("G — General Aviation").tag(FlightType?.some(.G))
                        Text("M — Military").tag(FlightType?.some(.M))
                        Text("D — DVFR").tag(FlightType?.some(.D))
                        Text("X — Other").tag(FlightType?.some(.X))
                    }

                    Picker("Item 7 Mode", selection: Binding(
                        get: { vm.record.plan.aircraftId.isCallsign },
                        set: { useCallsign in
                            if useCallsign {
                                if case let .registration(reg) = vm.record.plan.aircraftId {
                                    let cleaned = reg.trimmingCharacters(in: .whitespacesAndNewlines)
                                    if !cleaned.isEmpty {
                                        savedRegistrationForToggle = cleaned
                                    }
                                }
                                let defaultCs = controller.selectedUserVehicle.identity.defaultCallsign?
                                    .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                                let regFor18 = vm.record.plan.field18.reg?
                                    .trimmingCharacters(in: .whitespacesAndNewlines)
                                dispatch(.setAircraftId(.callsign(
                                    callsign: defaultCs,
                                    registration: (regFor18?.isEmpty == false) ? regFor18 : nil
                                )))
                            } else {
                                let reg = (vm.record.plan.field18.reg?.trimmingCharacters(in: .whitespacesAndNewlines))
                                    .flatMap { $0.isEmpty ? nil : $0 }
                                    ?? (savedRegistrationForToggle.isEmpty ? vm.record.plan.aircraftId.item7Code : savedRegistrationForToggle)
                                dispatch(.setAircraftId(.registration(reg)))
                            }
                        }
                    )) {
                        Text("Registration").tag(false)
                        Text("Callsign").tag(true)
                    }
                    .pickerStyle(.segmented)

                    TextField(
                        vm.record.plan.aircraftId.isCallsign
                            ? "Item 7 Callsign (e.g. SOK172)"
                            : "Item 7 Aircraft Registration (e.g. N172SP)",
                        text: Binding(
                            get: { vm.record.plan.aircraftId.item7Code },
                            set: { next in
                                if vm.record.plan.aircraftId.isCallsign {
                                    dispatch(.setAircraftId(.callsign(
                                        callsign: next,
                                        registration: vm.record.plan.field18.reg
                                    )))
                                } else {
                                    let trimmed = next.trimmingCharacters(in: .whitespacesAndNewlines)
                                    if !trimmed.isEmpty {
                                        savedRegistrationForToggle = trimmed
                                    }
                                    dispatch(.setAircraftId(.registration(next)))
                                }
                            }
                        )
                    )
                    .textInputAutocapitalization(.characters)
                    .keyboardType(.asciiCapable)
                    .autocorrectionDisabled(true)

                    LabeledContent("Encoded 10a / 10b") {
                        Text("\(vm.encoded10a) / \(vm.encoded10b)")
                            .font(.caption.monospaced())
                    }
                    if vm.requiresTypField18 {
                        TextField("TYP/ Aircraft Description (ZZZZ)", text: field18Binding("TYP/", vm.record.plan.field18.typ))
                    }
                    if vm.requiresRegField18 {
                        HStack(spacing: 8) {
                            TextField("REG/ Aircraft Tail Number (Required)", text: field18Binding("REG/", vm.record.plan.field18.reg))
                                .textInputAutocapitalization(.characters)
                                .keyboardType(.asciiCapable)
                                .autocorrectionDisabled(true)
                            let fallbackTail = savedRegistrationForToggle.isEmpty
                                ? controller.selectedUserVehicle.identity.registration
                                : savedRegistrationForToggle
                            if !fallbackTail.isEmpty,
                               (vm.record.plan.field18.reg ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                                Button("Use \(fallbackTail)") {
                                    dispatch(.setField18Subfield(tag: "REG/", value: fallbackTail))
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.small)
                            }
                        }
                    }
                }

                Section("Route & Schedule (Items 13-16)") {
                    TextField("Departure (ICAO / ZZZZ / AFIL)", text: Binding(
                        get: { vm.record.plan.departure?.icaoString ?? "" },
                        set: { dispatch(.setDeparture($0)) }
                    ))
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled(true)
                    if vm.requiresDepField18 {
                        TextField("DEP/ Non-standard Departure Detail", text: field18Binding("DEP/", vm.record.plan.field18.dep))
                    }

                    TextField("Destination (ICAO / ZZZZ)", text: Binding(
                        get: { vm.record.plan.destination?.icaoString ?? "" },
                        set: { dispatch(.setDestination($0)) }
                    ))
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled(true)
                    if vm.requiresDestField18 {
                        TextField("DEST/ Non-standard Destination Detail", text: field18Binding("DEST/", vm.record.plan.field18.dest))
                    }

                    departureScheduleControls(vm: vm)

                    TextField("Speed (e.g. N0115 or M084)", text: Binding(
                        get: { vm.record.plan.cruisingSpeed.icaoString },
                        set: { dispatch(.setCruisingSpeed($0)) }
                    ))
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled(true)
                    TextField(
                        vm.allowVfrNnnLevel ? "Level (A055, F240, or VFR/nnn)" : "Level (A055, F180, VFR)",
                        text: Binding(
                            get: { vm.record.plan.cruisingLevel.icaoString },
                            set: { dispatch(.setCruisingLevel($0)) }
                        )
                    )
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled(true)

                    TextField("Route (e.g. DCT or V3 MXE)", text: Binding(
                        get: { vm.record.plan.routeRaw },
                        set: { dispatch(.setRoute($0)) }
                    ))
                    .textInputAutocapitalization(.characters)
                    .keyboardType(.asciiCapable)
                    .autocorrectionDisabled(true)

                    TextField("Total EET (HHMM, e.g. 0115)", text: Binding(
                        get: { vm.record.plan.totalEet?.hhmmString ?? "" },
                        set: { dispatch(.setTotalEet($0)) }
                    ))
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled(true)

                    alternateFieldGroup(
                        title: "Alternate 1",
                        slot: .alternate1,
                        destinationText: Binding(
                            get: { vm.record.plan.alternate1?.icaoString ?? "" },
                            set: { dispatch(.setAlternate1($0)) }
                        ),
                        routeText: Binding(
                            get: { vm.record.alternate1Route?.routeRaw ?? "" },
                            set: { dispatch(.setAlternate1Route($0)) }
                        ),
                        isSet: vm.record.plan.alternate1 != nil || vm.record.alternate1Route != nil
                    )

                    alternateFieldGroup(
                        title: "Alternate 2",
                        slot: .alternate2,
                        destinationText: Binding(
                            get: { vm.record.plan.alternate2?.icaoString ?? "" },
                            set: { dispatch(.setAlternate2($0)) }
                        ),
                        routeText: Binding(
                            get: { vm.record.alternate2Route?.routeRaw ?? "" },
                            set: { dispatch(.setAlternate2Route($0)) }
                        ),
                        isSet: vm.record.plan.alternate2 != nil || vm.record.alternate2Route != nil
                    )

                    if vm.requiresAltnField18 {
                        TextField("ALTN/ Alternate Detail", text: field18Binding("ALTN/", vm.record.plan.field18.altn))
                    }
                }

                Section("Field 18 Other Information (A-16 / G-02)") {
                    PadField18EditorSection(
                        field18: vm.record.plan.field18,
                        encodedField18: vm.encodedField18,
                        rmkHint: vm.field18RmkHint,
                        onSetSubfield: { tag, value in
                            dispatch(.setField18Subfield(tag: tag, value: value))
                        }
                    )
                }

                Section("Supplementary Info (Item 19 / H-04 / G-01)") {
                    TextField("Fuel Endurance (HHMM)", text: Binding(
                        get: { vm.record.plan.supplementary.fuelEndurance?.hhmmString ?? "" },
                        set: { dispatch(.setFuelEndurance($0)) }
                    ))
                    TextField("Persons on Board (POB)", text: Binding(
                        get: { vm.record.plan.supplementary.personsOnBoard },
                        set: { dispatch(.setPersonsOnBoard($0)) }
                    ))
                    TextField("Aircraft Color & Marking (H-04)", text: Binding(
                        get: { vm.record.plan.supplementary.colorAndMarkings },
                        set: { dispatch(.setAircraftColor($0)) }
                    ))
                    .textInputAutocapitalization(.characters)
                    TextField("Supplemental Remarks (Flight Service Only)", text: Binding(
                        get: { vm.record.plan.supplementary.supplementalRemarks ?? "" },
                        set: { dispatch(.setSupplementalRemarks($0)) }
                    ))
                    Text(vm.supplementalRmkHint).font(.caption2).foregroundStyle(.secondary)
                }

                Section("Item 19 Survival Equipment (D-03)") {
                    PadSurvivalEquipmentFields(
                        sar: vm.record.plan.supplementary.sar,
                        onEmergencyRadios: { vhf, uhf, elba in
                            dispatch(.setEmergencyRadios(vhf: vhf, uhf: uhf, elba: elba))
                        },
                        onSurvivalEquipment: { polar, desert, maritime, jungle in
                            dispatch(.setSurvivalEquipment(polar: polar, desert: desert, maritime: maritime, jungle: jungle))
                        },
                        onLifeJackets: { light, fluorescent, uhf, vhf in
                            dispatch(.setLifeJackets(light: light, fluorescent: fluorescent, uhf: uhf, vhf: vhf))
                        },
                        onDinghies: { dinghies in
                            dispatch(.setDinghies(dinghies))
                        }
                    )
                }

                if case let .filed(meta) = vm.record.filing,
                   meta.status == .proposed,
                   vm.record.plan.flightRules == .vfr {
                    Section("VFR Activation Departure Time (C-05A / C-06A)") {
                        DatePicker(
                            "Activation Departure Time",
                            selection: $activationDepartureDate,
                            displayedComponents: [.date, .hourAndMinute]
                        )
                        .environment(\.timeZone, TimeZone(secondsFromGMT: 0) ?? .gmt)

                        HStack(spacing: 12) {
                            Button("Now") {
                                activationDepartureDate = Date()
                            }
                            .buttonStyle(.bordered)
                            if let plannedUnix = vm.record.plan.departureSchedule.departureUtcUnix {
                                Button("Planned ETD") {
                                    activationDepartureDate = Date(timeIntervalSince1970: TimeInterval(plannedUnix))
                                }
                                .buttonStyle(.bordered)
                            }
                        }
                        Text("Activation UTC: \(Self.formatUtcDateTime(activationDepartureDate))")
                            .font(.caption.monospaced())
                            .foregroundStyle(.secondary)
                    }
                }

                if case let .filed(meta) = vm.record.filing, meta.status == .overdue {
                    Section("Overdue Arrival Report (C-14A / F-02)") {
                        TextField("Landing Location Description (Required)", text: $arrivalCloseLocation)
                    }
                }

                if !vm.issues.isEmpty {
                    Section("Validation Issues") {
                        ForEach(vm.issues) { issue in
                            Label(issue.message, systemImage: "exclamationmark.triangle.fill")
                                .font(.caption)
                                .foregroundStyle(issue.severity == .error ? .red : .orange)
                        }
                    }
                }

                Section("Lifecycle Actions") {
                    let hasValidationErrors = vm.issues.contains { $0.severity == .error }
                    ForEach(vm.capabilities) { cap in
                        let promptSignInOnTap = !cap.enabled
                            && vm.authBlockedReason != nil
                            && cap.disabledReason == vm.authBlockedReason
                            && (!hasValidationErrors || cap.action == "brief")
                        VStack(alignment: .leading, spacing: 2) {
                            Button {
                                if promptSignInOnTap {
                                    isAccountSheetPresented = true
                                } else {
                                    executeCapability(cap.action)
                                }
                            } label: {
                                HStack {
                                    Text(promptSignInOnTap ? "\(cap.label) (Sign In Required)" : cap.label)
                                    Spacer()
                                    if promptSignInOnTap {
                                        Image(systemName: "person.badge.key")
                                            .foregroundStyle(.secondary)
                                    }
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .disabled((!cap.enabled && !promptSignInOnTap) || isSubmitting)
                            if let reason = cap.disabledReason, !cap.enabled {
                                Text(reason).font(.caption2).foregroundStyle(.secondary)
                            }
                        }
                    }
                }

                if let errorMessage {
                    Section {
                        Text(errorMessage).font(.caption).foregroundStyle(.red)
                    }
                }
            }
        }
        .onAppear {
            loadInitialRecord()
        }
        .task {
            if let target = resolvedInitialRecord(),
               case .filed = target.filing,
               controller.filingAuthStatus.isAuthenticated {
                await syncFromRelay()
            }
        }
        .onChange(of: controller.authoritativePlanRecord) { _, newRec in
            guard isEditingAuthoritative, let newRec, vm?.record != newRec else { return }
            initializeFormState(from: newRec)
        }
        .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
            refreshAuthAndForm()
        }
        .onChange(of: isAccountSheetPresented) { _, presented in
            if !presented {
                refreshAuthAndForm()
            }
        }
        .sheet(isPresented: $isAccountSheetPresented) {
            PadBriefingCredentialSheet(controller: controller)
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
        }
    }

    @ViewBuilder
    private func slotSwitcherAndStandbySection(vm: FlightPlanFormState) -> some View {
        let hasAlt1 = vm.record.plan.alternate1 != nil || vm.record.alternate1Route != nil
        let hasAlt2 = vm.record.plan.alternate2 != nil || vm.record.alternate2Route != nil

        Section("Route Slots & Standby Staging") {
            HStack(spacing: 6) {
                slotChip(.active, label: "Active", tint: PadFplPalette.activeLeg)
                if vm.hasStandby || controller.activeFplEditingSlot == .standby {
                    slotChip(.standby, label: "Standby", tint: Self.standbyAmber)
                }
                if hasAlt1 {
                    slotChip(.alternate1, label: "Alt 1", tint: Self.alternateBlue)
                }
                if hasAlt2 {
                    slotChip(.alternate2, label: "Alt 2", tint: Self.alternateBlue)
                }
                Spacer(minLength: 4)
            }

            if !vm.hasStandby {
                HStack(spacing: 8) {
                    Button {
                        dispatch(.duplicateActiveToStandby(label: "Standby Route"))
                        controller.showStandbyOnMap = true
                        controller.activeFplEditingSlot = .standby
                    } label: {
                        Label("Duplicate Active → Standby", systemImage: "doc.on.doc")
                            .font(.caption.weight(.semibold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .tint(Self.standbyAmber)

                    Button {
                        stageAtcAmendmentFromClipboard(vm: vm)
                    } label: {
                        Label("Paste ATC → Standby", systemImage: "doc.on.clipboard")
                            .font(.caption.weight(.semibold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
            } else if let standby = vm.record.standby {
                let isAtc = standby.source == .atcAmendment
                let badgeTint: Color = isAtc ? Self.standbyAmber : Color.cyan
                HStack(spacing: 8) {
                    Text(isAtc ? "ATC AMEND" : "STANDBY")
                        .font(.system(size: 10, weight: .heavy, design: .monospaced))
                        .padding(.horizontal, 7)
                        .padding(.vertical, 3)
                        .background(badgeTint.opacity(0.20), in: Capsule())
                        .foregroundStyle(badgeTint)
                    Text(standby.label.isEmpty ? "Standby Route" : standby.label)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                    Spacer()
                }

                if !vm.standbyDiffSummary.isEmpty {
                    VStack(alignment: .leading, spacing: 3) {
                        ForEach(vm.standbyDiffSummary, id: \.self) { line in
                            Text("• \(line)")
                                .font(.system(size: 11, design: .monospaced))
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                HStack(spacing: 12) {
                    Toggle("Map Standby", isOn: $controller.showStandbyOnMap)
                        .font(.caption)
                    Toggle("Map Alternates", isOn: $controller.showAlternatesOnMap)
                        .font(.caption)
                }

                HStack(spacing: 8) {
                    Button {
                        controller.activeFplEditingSlot = .active
                        dispatch(.promoteStandbyToActive)
                    } label: {
                        Label("Activate", systemImage: "checkmark.circle.fill")
                            .font(.caption.weight(.bold))
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.small)
                    .tint(Self.standbyAmber)

                    Button {
                        dispatch(.swapActiveAndStandby)
                    } label: {
                        Label("Swap", systemImage: "arrow.left.arrow.right")
                            .font(.caption.weight(.semibold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)

                    Button(role: .destructive) {
                        controller.activeFplEditingSlot = .active
                        dispatch(.discardStandby)
                    } label: {
                        Label("Discard", systemImage: "trash")
                            .font(.caption.weight(.semibold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
            }
        }
    }

    private func slotChip(_ slot: PlanSlotId, label: String, tint: Color) -> some View {
        let selected = controller.activeFplEditingSlot == slot
        return Button {
            controller.activeFplEditingSlot = slot
        } label: {
            Text(label)
                .font(.system(size: 11, weight: .bold, design: .monospaced))
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(selected ? tint.opacity(0.24) : PadFplPalette.surfaceWell, in: Capsule())
                .overlay(Capsule().strokeBorder(selected ? tint : Color.clear, lineWidth: 1.2))
                .foregroundStyle(selected ? tint : .secondary)
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func standbyEditorSection(vm: FlightPlanFormState, standby: StandbyPlanSlot) -> some View {
        Section("Standby Slot Route (Does Not Alter Active)") {
            TextField("Standby Departure (ICAO)", text: Binding(
                get: { standby.plan.departure?.icaoString ?? "" },
                set: { dispatch(.setStandbyDeparture($0)) }
            ))
            .textInputAutocapitalization(.characters)
            .autocorrectionDisabled(true)

            TextField("Standby Destination (ICAO)", text: Binding(
                get: { standby.plan.destination?.icaoString ?? "" },
                set: { dispatch(.setStandbyDestination($0)) }
            ))
            .textInputAutocapitalization(.characters)
            .autocorrectionDisabled(true)

            TextField("Standby Speed (e.g. N0115)", text: Binding(
                get: { standby.plan.cruisingSpeed.icaoString },
                set: { dispatch(.setStandbyCruisingSpeed($0)) }
            ))
            .textInputAutocapitalization(.characters)
            .autocorrectionDisabled(true)

            TextField("Standby Level (e.g. A065 / F240)", text: Binding(
                get: { standby.plan.cruisingLevel.icaoString },
                set: { dispatch(.setStandbyCruisingLevel($0)) }
            ))
            .textInputAutocapitalization(.characters)
            .autocorrectionDisabled(true)

            TextField("Standby Route (e.g. DCT or JFK180020 V3)", text: Binding(
                get: { standby.plan.routeRaw },
                set: { dispatch(.setStandbyRoute($0)) }
            ))
            .textInputAutocapitalization(.characters)
            .keyboardType(.asciiCapable)
            .autocorrectionDisabled(true)

            TextField("Standby Total EET (HHMM)", text: Binding(
                get: { standby.plan.totalEet?.hhmmString ?? "" },
                set: { dispatch(.setStandbyTotalEet($0)) }
            ))
            .textInputAutocapitalization(.characters)
            .autocorrectionDisabled(true)

            if !vm.standbyIssues.isEmpty {
                ForEach(vm.standbyIssues) { issue in
                    Label(issue.message, systemImage: "exclamationmark.triangle.fill")
                        .font(.caption)
                        .foregroundStyle(issue.severity == .error ? .red : .orange)
                }
            }
        }
    }

    @ViewBuilder
    private func alternateFieldGroup(
        title: String,
        slot: PlanSlotId,
        destinationText: Binding<String>,
        routeText: Binding<String>,
        isSet: Bool
    ) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                TextField("\(title) (Optional)", text: destinationText)
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled(true)
                if isSet {
                    Button {
                        dispatch(.divertToAlternate(slot))
                        controller.showStandbyOnMap = true
                        controller.activeFplEditingSlot = .standby
                        setNotice("Staged diversion to \(title) in Standby slot.")
                    } label: {
                        Label("Divert → Standby", systemImage: "arrow.uturn.right")
                            .font(.caption2.weight(.bold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                    .tint(Self.alternateBlue)
                }
            }
            if isSet {
                TextField("\(title) Route (e.g. DCT or V3 MXE)", text: routeText)
                    .font(.caption.monospaced())
                    .textInputAutocapitalization(.characters)
                    .keyboardType(.asciiCapable)
                    .autocorrectionDisabled(true)
            }
        }
    }

    private func stageAtcAmendmentFromClipboard(vm: FlightPlanFormState) {
        #if canImport(UIKit)
        let clip = (UIPasteboard.general.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clip.isEmpty else {
            errorMessage = "Clipboard is empty — copy an ATC amended route first."
            return
        }
        var proposed = vm.record.plan
        proposed.routeRaw = clip.uppercased()
        dispatch(.stageStandby(plan: proposed, source: .atcAmendment, label: "ATC Amended Route", note: "Pasted from clipboard"))
        controller.showStandbyOnMap = true
        controller.activeFplEditingSlot = .standby
        setNotice("Staged ATC amendment in Standby slot.")
        #endif
    }

    private func resolvedInitialRecord() -> FlightPlanRecord? {
        if let override = recordOverride {
            return override
        }
        if let auth = controller.authoritativePlanRecord {
            return auth
        }
        return try? controller.ensureActiveFlightPlanRecord()
    }

    private func loadInitialRecord() {
        guard let record = resolvedInitialRecord() else { return }
        initializeFormState(from: record)
    }

    private func setNotice(_ message: String?) {
        lastActionNotice = message
        onNotice?(message)
    }

    @ViewBuilder
    private func statusHeaderSection(vm: FlightPlanFormState) -> some View {
        Section("Status & Flight Service Header") {
            TimelineView(.periodic(from: .now, by: 1)) { context in
                LabeledContent("UTC (Zulu)") {
                    Text(Self.formatUtcDateTime(context.date))
                        .font(.subheadline.weight(.semibold).monospacedDigit())
                }
            }

            switch vm.record.filing {
            case .draft:
                LabeledContent("Status") {
                    statusPill("DRAFT", color: .secondary)
                }
            case let .filed(meta):
                LabeledContent("Status") {
                    HStack(spacing: 8) {
                        if let beacon = meta.beaconCode, !beacon.isEmpty {
                            Text("SQK \(beacon)")
                                .font(.caption.weight(.bold).monospaced())
                                .padding(.horizontal, 8)
                                .padding(.vertical, 3)
                                .background(Color.cyan.opacity(0.18))
                                .foregroundStyle(.cyan)
                                .clipShape(Capsule())
                        }
                        statusPill(meta.status.rawValue, color: statusColor(meta.status))
                    }
                }
                if !meta.providerPlanId.isEmpty {
                    LabeledContent("Flight Plan ID") {
                        Text(meta.providerPlanId)
                            .font(.caption.monospaced())
                    }
                }
                if meta.atcControlled {
                    LabeledContent("ATC Status") {
                        Label("ATC Controlled (Locked)", systemImage: "lock.fill")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.orange)
                    }
                } else if let sentAt = meta.sentToAtcAtUnix {
                    LabeledContent("ATC Status") {
                        Text("Sent to ATC: \(Self.formatUtcUnix(sentAt))")
                            .font(.caption.monospaced())
                            .foregroundStyle(.secondary)
                    }
                }
                if meta.sarActive {
                    Label("Search & Rescue ACTIVE — close with actual landing location", systemImage: "exclamationmark.octagon.fill")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.white)
                        .padding(8)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color.red)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                } else if meta.status == .closed {
                    Label("CLOSED — Search & Rescue stood down", systemImage: "checkmark.seal.fill")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.green)
                        .padding(8)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color.green.opacity(0.15))
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                }
                if !meta.lastCodedMessages.isEmpty {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Flight Service Messages")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                        ForEach(Array(meta.lastCodedMessages.enumerated()), id: \.offset) { _, msg in
                            Text(msg)
                                .font(.caption.monospaced())
                        }
                    }
                }
            }

            if let lastActionNotice {
                Label(lastActionNotice, systemImage: "checkmark.circle.fill")
                    .font(.caption)
                    .foregroundStyle(.green)
            }
        }
    }

    @ViewBuilder
    private func departureScheduleControls(vm: FlightPlanFormState) -> some View {
        let currentDepDate: Date = {
            if let unix = vm.record.plan.departureSchedule.departureUtcUnix {
                return Date(timeIntervalSince1970: TimeInterval(unix))
            }
            return fallbackDepartureDate
        }()

        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Departure Quick Presets")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Spacer()
                Picker("Time Zone Mode", selection: $useZuluTime) {
                    Text("Zulu (UTC)").tag(true)
                    Text("Airport Local").tag(false)
                }
                .pickerStyle(.segmented)
                .frame(maxWidth: 220)
                .onChange(of: useZuluTime) { _, _ in
                    applyDepartureDate(currentDepDate)
                }
            }

            if !useZuluTime {
                let tzOptions = availableTimezoneOptions(at: currentDepDate)
                Picker("Departure Time Zone (B-06)", selection: $departureTzIdentifier) {
                    ForEach(tzOptions) { opt in
                        Text("\(opt.label) (\(Self.formatUtcOffset(opt.timeZone, at: currentDepDate)))")
                            .tag(opt.identifier)
                    }
                }
                .onChange(of: departureTzIdentifier) { _, _ in
                    applyDepartureDate(currentDepDate)
                }
                if selectedTimeZone.secondsFromGMT(for: currentDepDate) != TimeZone.current.secondsFromGMT(for: currentDepDate) {
                    Text("Device TZ: \(TimeZone.current.identifier) (\(Self.formatUtcOffset(.current, at: currentDepDate))) · Converting \(selectedTimeZone.identifier) -> Zulu")
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach([
                        ("+5m", 5),
                        ("+30m", 30),
                        ("+60m", 60),
                        ("+65m", 65),
                        ("+75m", 75),
                        ("+80m", 80),
                        ("+24h", 24 * 60),
                    ], id: \.0) { label, mins in
                        Button(label) {
                            let target = Date().addingTimeInterval(TimeInterval(mins * 60))
                            fallbackDepartureDate = target
                            applyDepartureDate(target)
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                    }
                }
            }

            DatePicker(
                "Departure Date & Time",
                selection: Binding(
                    get: { currentDepDate },
                    set: { newDate in
                        fallbackDepartureDate = newDate
                        applyDepartureDate(newDate)
                    }
                ),
                displayedComponents: [.date, .hourAndMinute]
            )
            .environment(\.timeZone, selectedTimeZone)

            if let zulu = vm.zuluDeparturePreview {
                LabeledContent("Zulu / Local ETD") {
                    Text("\(zulu) (\(vm.localDeparturePreview ?? "—"))")
                        .font(.caption.monospaced())
                }
            } else {
                Text("Select a departure time above.")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
        }
    }

    private var selectedTimeZone: TimeZone {
        if useZuluTime {
            return TimeZone(secondsFromGMT: 0) ?? .gmt
        }
        return TimeZone(identifier: departureTzIdentifier) ?? .current
    }

    private func applyDepartureDate(_ date: Date) {
        let tz = selectedTimeZone
        let offsetMinutes = Int32(tz.secondsFromGMT(for: date) / 60)
        let tzLabel = useZuluTime ? "UTC" : tz.identifier

        let dateFmt = DateFormatter()
        dateFmt.locale = Locale(identifier: "en_US_POSIX")
        dateFmt.timeZone = tz
        dateFmt.dateFormat = "MM/dd/yyyy"

        let timeFmt = DateFormatter()
        timeFmt.locale = Locale(identifier: "en_US_POSIX")
        timeFmt.timeZone = tz
        timeFmt.dateFormat = "HHmm"

        dispatch(.setLocalDeparture(
            dateMmddyyyy: dateFmt.string(from: date),
            hhmm: timeFmt.string(from: date),
            tzOffsetMinutes: offsetMinutes,
            tzLabel: tzLabel
        ))
    }

    private func initializeFormState(from record: FlightPlanRecord) {
        let now = Int64(Date().timeIntervalSince1970)
        let initialized = try? FplBridge.planFormInit(
            record: record,
            authGate: controller.authSessionGate,
            nowUnix: now
        )
        vm = initialized
        let activeRec = initialized?.record ?? record
        onRecordChanged?(activeRec)
        syncScheduleUiState(from: activeRec)
        savedRegistrationForToggle = controller.selectedUserVehicle.identity.registration
    }

    private func syncScheduleUiState(from activeRec: FlightPlanRecord) {
        let sched = activeRec.plan.departureSchedule
        let labelUpper = sched.tzLabel.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        useZuluTime = sched.tzOffsetMinutes == 0
            && (labelUpper.isEmpty || labelUpper == "UTC" || labelUpper == "Z" || labelUpper == "GMT")
        if !useZuluTime {
            if let tz = TimeZone(identifier: sched.tzLabel) {
                departureTzIdentifier = tz.identifier
            } else if let matched = Self.standardTimezonePresets.first(where: {
                let tz = TimeZone(identifier: $0.identifier)
                let refDate = sched.departureUtcUnix.map { Date(timeIntervalSince1970: TimeInterval($0)) } ?? Date()
                return tz.map { Int32($0.secondsFromGMT(for: refDate) / 60) == sched.tzOffsetMinutes } ?? false
            }) {
                departureTzIdentifier = matched.identifier
            } else if let fixed = TimeZone(secondsFromGMT: Int(sched.tzOffsetMinutes) * 60) {
                departureTzIdentifier = fixed.identifier
            }
        }
        if let depUnix = sched.departureUtcUnix {
            let depDate = Date(timeIntervalSince1970: TimeInterval(depUnix))
            fallbackDepartureDate = depDate
            activationDepartureDate = depDate
        } else {
            fallbackDepartureDate = Date().addingTimeInterval(3600)
            activationDepartureDate = Date()
        }
    }

    @MainActor
    private func syncFromRelay() async {
        guard !isSyncing else { return }
        guard let targetRecord = vm?.record ?? resolvedInitialRecord() else { return }
        guard case .filed = targetRecord.filing else { return }
        isSyncing = true
        defer { isSyncing = false }
        let now = Int64(Date().timeIntervalSince1970)
        do {
            let updated = try await controller.syncFlightPlanFromRelay(record: targetRecord, nowUnix: now)
            if isEditingAuthoritative {
                controller.commitAuthoritativePlan(updated, recordUndo: false, preserveRuntimeActiveId: true)
            }
            vm = try FplBridge.planFormInit(
                record: updated,
                authGate: controller.authSessionGate,
                nowUnix: now
            )
            onRecordChanged?(updated)
            syncScheduleUiState(from: updated)
            errorMessage = nil
            setNotice("Synced with Flight Service at \(Self.formatUtcDateTime(Date(timeIntervalSince1970: TimeInterval(now))))")
        } catch {
            errorMessage = "Sync failed: \(error.localizedDescription)"
        }
    }

    private func refreshAuthAndForm() {
        controller.reloadUserFilingStore()
        guard let currentRecord = vm?.record ?? resolvedInitialRecord() else { return }
        vm = try? FplBridge.planFormInit(
            record: currentRecord,
            authGate: controller.authSessionGate
        )
        if let rec = vm?.record {
            onRecordChanged?(rec)
        }
    }

    private func field18Binding(_ tag: String, _ current: String?) -> Binding<String> {
        Binding(
            get: { current ?? "" },
            set: { dispatch(.setField18Subfield(tag: tag, value: $0)) }
        )
    }

    private func dispatch(_ action: FlightPlanFormAction) {
        if isEditingAuthoritative {
            if let reduced = controller.applyFormAction(action) {
                vm = reduced
                onRecordChanged?(reduced.record)
                errorMessage = nil
                return
            }
        }
        guard let current = vm else { return }
        do {
            let reduced = try FplBridge.planFormReduce(current, action: action)
            vm = reduced
            onRecordChanged?(reduced.record)
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    private func executeCapability(_ capAction: String) {
        guard let rec = vm?.record else { return }
        if capAction == "brief" {
            Task { @MainActor in
                _ = await controller.requestCurrentRouteBriefing()
            }
            return
        }
        let now = Int64(Date().timeIntervalSince1970)
        let trimmedCloseLoc = arrivalCloseLocation.trimmingCharacters(in: .whitespacesAndNewlines)
        let action: FilingAction? = switch capAction {
        case "file": .file(providerPlanId: "", beaconCode: nil)
        case "amend": .amend(proposedPlan: rec.plan)
        case "activate": .activate(departureUtcUnix: Int64(activationDepartureDate.timeIntervalSince1970))
        case "cancel": .cancel
        case "close": .close(arrivalLocation: trimmedCloseLoc.isEmpty ? nil : trimmedCloseLoc)
        default: nil
        }
        guard let action else { return }
        isSubmitting = true
        errorMessage = nil
        Task { @MainActor in
            defer { isSubmitting = false }
            do {
                let updated = try await controller.applyFlightPlanLifecycle(record: rec, action: action, nowUnix: now)
                if isEditingAuthoritative {
                    controller.commitAuthoritativePlan(updated, recordUndo: false, preserveRuntimeActiveId: true)
                }
                vm = try FplBridge.planFormInit(
                    record: updated,
                    authGate: controller.authSessionGate,
                    nowUnix: now
                )
                onRecordChanged?(updated)
                setNotice(actionConfirmationMessage(for: capAction, updated: updated))
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func actionConfirmationMessage(for capAction: String, updated: FlightPlanRecord) -> String {
        switch capAction {
        case "file":
            if case let .filed(meta) = updated.filing, !meta.providerPlanId.isEmpty {
                return "Filed with Flight Service (ID \(meta.providerPlanId))."
            }
            return "Filed with Flight Service."
        case "amend":
            return "Flight plan amendment accepted by Flight Service."
        case "activate":
            return "VFR flight plan activated."
        case "cancel":
            return "Flight plan cancelled."
        case "close":
            return "Flight plan closed — Search & Rescue stood down."
        default:
            return "Flight Service action completed."
        }
    }

    private func statusPill(_ title: String, color: Color) -> some View {
        Text(title)
            .font(.caption.weight(.bold))
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(color.opacity(0.2))
            .foregroundStyle(color)
            .clipShape(Capsule())
    }

    private func statusColor(_ status: FilingStatus) -> Color {
        switch status {
        case .proposed: return .blue
        case .active: return .green
        case .overdue: return .red
        case .closed: return .teal
        case .cancelled: return .gray
        }
    }

    private static func formatUtcDateTime(_ date: Date) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = TimeZone(secondsFromGMT: 0)
        f.dateFormat = "yyyy-MM-dd HH:mm:ss 'Z'"
        return f.string(from: date)
    }

    private static func formatUtcUnix(_ unix: Int64) -> String {
        formatUtcDateTime(Date(timeIntervalSince1970: TimeInterval(unix)))
    }

    private struct DepartureTimezoneOption: Identifiable, Hashable {
        let identifier: String
        let label: String
        var id: String { identifier }
        var timeZone: TimeZone { TimeZone(identifier: identifier) ?? .gmt }
    }

    private static let standardTimezonePresets: [DepartureTimezoneOption] = [
        DepartureTimezoneOption(identifier: "America/New_York", label: "Eastern — New York"),
        DepartureTimezoneOption(identifier: "America/Chicago", label: "Central — Chicago"),
        DepartureTimezoneOption(identifier: "America/Denver", label: "Mountain — Denver"),
        DepartureTimezoneOption(identifier: "America/Phoenix", label: "Arizona — Phoenix"),
        DepartureTimezoneOption(identifier: "America/Los_Angeles", label: "Pacific — Los Angeles"),
        DepartureTimezoneOption(identifier: "America/Anchorage", label: "Alaska — Anchorage"),
        DepartureTimezoneOption(identifier: "Pacific/Honolulu", label: "Hawaii — Honolulu"),
        DepartureTimezoneOption(identifier: "America/Puerto_Rico", label: "Atlantic — San Juan"),
        DepartureTimezoneOption(identifier: "Pacific/Guam", label: "Chamorro — Guam"),
        DepartureTimezoneOption(identifier: "America/Halifax", label: "Atlantic — Halifax"),
        DepartureTimezoneOption(identifier: "Europe/London", label: "UK — London"),
        DepartureTimezoneOption(identifier: "Europe/Berlin", label: "Central Europe — Berlin"),
        DepartureTimezoneOption(identifier: "Asia/Tokyo", label: "Japan — Tokyo"),
    ]

    private func availableTimezoneOptions(at date: Date) -> [DepartureTimezoneOption] {
        var options = Self.standardTimezonePresets
        let deviceId = TimeZone.current.identifier
        if !options.contains(where: { $0.identifier == deviceId }) {
            options.insert(
                DepartureTimezoneOption(identifier: deviceId, label: "Device Local — \(deviceId)"),
                at: 0
            )
        }
        if !departureTzIdentifier.isEmpty,
           !options.contains(where: { $0.identifier == departureTzIdentifier }),
           TimeZone(identifier: departureTzIdentifier) != nil {
            options.append(
                DepartureTimezoneOption(
                    identifier: departureTzIdentifier,
                    label: departureTzIdentifier
                )
            )
        }
        return options
    }

    private static func formatUtcOffset(_ tz: TimeZone, at date: Date) -> String {
        let mins = tz.secondsFromGMT(for: date) / 60
        let sign = mins >= 0 ? "+" : "-"
        let absMins = abs(mins)
        let h = absMins / 60
        let m = absMins % 60
        return m == 0 ? "UTC\(sign)\(h)" : String(format: "UTC%@%d:%02d", sign, h, m)
    }
}
