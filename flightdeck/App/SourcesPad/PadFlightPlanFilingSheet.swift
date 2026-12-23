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
    @State private var flushDrafts: (() -> FlightPlanRecord?)?

    var body: some View {
        NavigationStack {
            PadIcaoFlightPlanFormContent(
                controller: controller,
                recordOverride: initialRecord,
                onNotice: { externalNotice = $0 },
                onRecordChanged: { latestRecord = $0 },
                onRegisterDraftFlusher: { flusher in
                    flushDrafts = flusher
                }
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
                        let rec = flushDrafts?() ?? latestRecord ?? initialRecord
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
    var showSlotBar: Bool = true
    var onBriefingLoaded: ((LeidosBriefingBundle) -> Void)? = nil
    var onRegisterDraftFlusher: ((@escaping () -> FlightPlanRecord?) -> Void)? = nil

    private enum DraftField: Hashable, CaseIterable {
        case aircraftId
        case typField18
        case regField18
        case depField18
        case destField18
        case altnField18
        case departure
        case destination
        case speed
        case level
        case route
        case totalEet
        case alt1
        case alt1Route
        case alt2
        case alt2Route
        case fuelEndurance
        case personsOnBoard
        case aircraftColor
        case supplementalRemarks
        case standbyDeparture
        case standbyDestination
        case standbySpeed
        case standbyLevel
        case standbyRoute
        case standbyTotalEet
    }

    private enum PendingLifecycleConfirmation: String, Identifiable {
        case file
        case cancel
        case close
        var id: String { rawValue }
    }

    @State private var vm: FlightPlanFormState?
    @State private var drafts: [DraftField: String] = [:]
    @State private var lastSyncedRecordId: String?
    @State private var draftDebounceTask: Task<Void, Never>?
    @FocusState private var focusedField: DraftField?

    @State private var arrivalCloseLocation: String = ""
    @State private var isSubmitting: Bool = false
    @State private var isSyncing: Bool = false
    @State private var errorMessage: String?
    @State private var lastActionNotice: String?
    @State private var isAccountSheetPresented: Bool = false
    @State private var isVehicleEditorPresented: Bool = false
    @State private var pendingConfirmation: PendingLifecycleConfirmation?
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
                if showSlotBar {
                    slotSwitcherAndStandbySection(vm: vm)
                }

                if controller.activeFplEditingSlot == .alternate1 || controller.activeFplEditingSlot == .alternate2 {
                    alternateEditorSection(vm: vm, slot: controller.activeFplEditingSlot)
                }

                statusHeaderSection(vm: vm)

                if case .filed = vm.record.filing, vm.hasUnfiledLocalChanges {
                    unfiledLocalChangesBanner(vm: vm)
                }

                if let blocked = vm.authBlockedReason {
                    authBlockedSection(blocked: blocked)
                }

                if controller.activeFplEditingSlot == .standby, let standby = vm.record.standby {
                    standbyEditorSection(vm: vm, standby: standby)
                }

                aircraftAndRulesSection(vm: vm)

                routeAndScheduleSection(vm: vm)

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

                supplementarySection(vm: vm)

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
                    vfrActivationSection(vm: vm)
                }

                if case let .filed(meta) = vm.record.filing, meta.status == .overdue {
                    Section("Overdue Arrival Report (C-14A / F-02)") {
                        TextField("Landing Location Description (Required)", text: $arrivalCloseLocation)
                            .textInputAutocapitalization(.characters)
                            .autocorrectionDisabled(true)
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

                lifecycleActionsSection(vm: vm)

                if let errorMessage {
                    Section {
                        Text(errorMessage).font(.caption).foregroundStyle(.red)
                    }
                }
            }
        }
        .onAppear {
            loadInitialRecord()
            onRegisterDraftFlusher? {
                flushAllDirtyValidDrafts()
                return vm?.record
            }
        }
        .onDisappear {
            draftDebounceTask?.cancel()
            draftDebounceTask = nil
            flushAllDirtyValidDrafts()
        }
        .task {
            if let target = resolvedInitialRecord(),
               case .filed = target.filing,
               controller.filingAuthStatus.isAuthenticated {
                await syncFromRelay()
            }
        }
        .onChange(of: focusedField) { oldField, _ in
            draftDebounceTask?.cancel()
            draftDebounceTask = nil
            if let oldField {
                commitDraft(oldField)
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
        .onChange(of: isVehicleEditorPresented) { _, presented in
            if !presented {
                refreshAuthAndForm()
            }
        }
        .sheet(isPresented: $isAccountSheetPresented) {
            PadBriefingCredentialSheet(controller: controller)
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
        }
        .sheet(isPresented: $isVehicleEditorPresented) {
            PadVehicleEditorSheet(controller: controller)
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
        }
        .alert(
            confirmationTitle(for: pendingConfirmation),
            isPresented: Binding(
                get: { pendingConfirmation != nil },
                set: { if !$0 { pendingConfirmation = nil } }
            ),
            presenting: pendingConfirmation
        ) { confirmation in
            Button("Back", role: .cancel) {
                pendingConfirmation = nil
            }
            Button(
                confirmationButtonLabel(for: confirmation),
                role: confirmation == .cancel ? .destructive : nil
            ) {
                let action = confirmation.rawValue
                pendingConfirmation = nil
                executeCapability(action)
            }
        } message: { confirmation in
            Text(confirmationMessage(for: confirmation))
        }
    }

    // MARK: - Sections

    @ViewBuilder
    private func authBlockedSection(blocked: String) -> some View {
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

    @ViewBuilder
    private func unfiledLocalChangesBanner(vm: FlightPlanFormState) -> some View {
        let amendCap = vm.capability(for: "amend")
        let canAmend = amendCap?.enabled == true
        Section {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 6) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(Self.standbyAmber)
                    Text("Unfiled Local Changes")
                        .font(.subheadline.weight(.bold))
                        .foregroundStyle(Self.standbyAmber)
                    Spacer()
                }
                if !vm.filedDiffSummary.isEmpty {
                    VStack(alignment: .leading, spacing: 3) {
                        ForEach(vm.filedDiffSummary, id: \.self) { line in
                            Text("• \(line)")
                                .font(.caption.monospaced())
                                .foregroundStyle(.primary)
                        }
                    }
                }
                if canAmend {
                    Button {
                        flushAllDirtyValidDrafts()
                        executeCapability("amend")
                    } label: {
                        Label("Send Amend to FSS", systemImage: "paperplane.fill")
                            .font(.caption.weight(.bold))
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.small)
                    .tint(Self.standbyAmber)
                    .disabled(isSubmitting)
                } else {
                    Text(amendCap?.disabledReason ?? "ATC Controlled / Past Cutoff — Local Only")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.orange)
                }
            }
            .padding(10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Self.standbyAmber.opacity(0.14), in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(Self.standbyAmber.opacity(0.5), lineWidth: 1))
            .listRowInsets(EdgeInsets(top: 6, leading: 12, bottom: 6, trailing: 12))
            .listRowBackground(Color.clear)
        }
    }

    @ViewBuilder
    private func alternateEditorSection(vm: FlightPlanFormState, slot: PlanSlotId) -> some View {
        let isAlt1 = slot == .alternate1
        let title = isAlt1 ? "Alternate 1" : "Alternate 2"
        let destField: DraftField = isAlt1 ? .alt1 : .alt2
        let routeField: DraftField = isAlt1 ? .alt1Route : .alt2Route
        let compiled = controller.compiledRoute(for: slot)
        let isSet = isAlt1
            ? (vm.record.plan.alternate1 != nil || vm.record.alternate1Route != nil)
            : (vm.record.plan.alternate2 != nil || vm.record.alternate2Route != nil)

        Section("\(title) Route Editor") {
            validatedTextField(
                "\(title) Destination (ICAO / ZZZZ)",
                field: destField,
                uppercase: true,
                ascii: true,
                vm: vm
            )
            validatedTextField(
                "\(title) Route (e.g. DCT or V3 MXE)",
                field: routeField,
                uppercase: true,
                ascii: true,
                font: .callout.monospaced(),
                vm: vm
            )

            if let compiled {
                HStack(spacing: 14) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("DIST")
                            .font(.system(size: 10, weight: .bold, design: .monospaced))
                            .foregroundStyle(.secondary)
                        Text(String(format: "%.1f NM", compiled.totalDistanceNm))
                            .font(.caption.weight(.semibold).monospacedDigit())
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        Text("ETE")
                            .font(.system(size: 10, weight: .bold, design: .monospaced))
                            .foregroundStyle(.secondary)
                        Text(compiled.estimatedEteMinutes.map(Self.formatMinutesColon) ?? "—")
                            .font(.caption.weight(.semibold).monospacedDigit())
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        Text("FUEL")
                            .font(.system(size: 10, weight: .bold, design: .monospaced))
                            .foregroundStyle(.secondary)
                        Text(compiled.estimatedFuelGal.map { String(format: "%.1f gal", $0) } ?? "—")
                            .font(.caption.weight(.semibold).monospacedDigit())
                    }
                    Spacer()
                }
                if !compiled.unresolvedTokens.isEmpty {
                    Label("Unresolved: \(compiled.unresolvedTokens.joined(separator: " "))", systemImage: "exclamationmark.triangle.fill")
                        .font(.caption2)
                        .foregroundStyle(.orange)
                }
            } else {
                Text("Enter an alternate airport and route to preview distance, ETE, and fuel.")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }

            if isSet {
                Button {
                    flushAllDirtyValidDrafts()
                    controller.divertToAlternate(slot)
                    controller.showStandbyOnMap = true
                    controller.activeFplEditingSlot = .standby
                    setNotice("Staged diversion to \(title) in Standby slot.")
                } label: {
                    Label("Divert → Standby", systemImage: "arrow.uturn.right")
                        .font(.caption.weight(.bold))
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
                .tint(Self.alternateBlue)
            }
        }
    }

    @ViewBuilder
    private func aircraftAndRulesSection(vm: FlightPlanFormState) -> some View {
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

            validatedTextField(
                vm.record.plan.aircraftId.isCallsign
                    ? "Item 7 Callsign (e.g. SOK172)"
                    : "Item 7 Aircraft Registration (e.g. N172SP)",
                field: .aircraftId,
                uppercase: true,
                ascii: true,
                vm: vm
            )

            LabeledContent("Item 9 (Count / Type / Wake)") {
                Text("\(vm.record.plan.aircraftCount) · \(vm.record.plan.aircraftType.displayCode)/\(vm.record.plan.wakeTurbulence.rawValue)")
                    .font(.caption.weight(.semibold).monospaced())
            }

            HStack {
                Text("Encoded 10a / 10b")
                    .foregroundStyle(.primary)
                Spacer()
                Text("\(vm.encoded10a) / \(vm.encoded10b)")
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
                Button("Edit Aircraft & Equipment…") {
                    isVehicleEditorPresented = true
                }
                .buttonStyle(.bordered)
                .controlSize(.mini)
            }

            if vm.requiresTypField18 {
                validatedTextField("TYP/ Aircraft Description (ZZZZ)", field: .typField18, uppercase: false, ascii: true, vm: vm)
            }
            if vm.requiresRegField18 {
                HStack(spacing: 8) {
                    validatedTextField("REG/ Aircraft Tail Number (Required)", field: .regField18, uppercase: true, ascii: true, vm: vm)
                    let fallbackTail = savedRegistrationForToggle.isEmpty
                        ? controller.selectedUserVehicle.identity.registration
                        : savedRegistrationForToggle
                    if !fallbackTail.isEmpty,
                       (vm.record.plan.field18.reg ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        Button("Use \(fallbackTail)") {
                            drafts[.regField18] = fallbackTail.uppercased()
                            dispatch(.setField18Subfield(tag: "REG/", value: fallbackTail))
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func routeAndScheduleSection(vm: FlightPlanFormState) -> some View {
        let autoEetMinutes = suggestedEetMinutes()

        Section("Route & Schedule (Items 13-16)") {
            validatedTextField("Departure (ICAO / ZZZZ / AFIL)", field: .departure, uppercase: true, ascii: true, vm: vm)
            if vm.requiresDepField18 {
                validatedTextField("DEP/ Non-standard Departure Detail", field: .depField18, uppercase: true, ascii: true, vm: vm)
            }

            validatedTextField("Destination (ICAO / ZZZZ)", field: .destination, uppercase: true, ascii: true, vm: vm)
            if vm.requiresDestField18 {
                validatedTextField("DEST/ Non-standard Destination Detail", field: .destField18, uppercase: true, ascii: true, vm: vm)
            }

            departureScheduleControls(vm: vm)

            validatedTextField("Speed (e.g. N0115 or M084)", field: .speed, uppercase: true, ascii: true, vm: vm)
            validatedTextField(
                vm.allowVfrNnnLevel ? "Level (A055, F240, or VFR/nnn)" : "Level (A055, F180, VFR)",
                field: .level,
                uppercase: true,
                ascii: true,
                vm: vm
            )
            validatedTextField("Route (e.g. DCT or V3 MXE)", field: .route, uppercase: true, ascii: true, vm: vm)

            HStack(alignment: .top, spacing: 8) {
                validatedTextField("Total EET (HHMM, e.g. 0115)", field: .totalEet, uppercase: true, ascii: true, vm: vm)
                if let mins = autoEetMinutes, mins > 0 {
                    let hhmm = Self.formatMinutesHhmm(mins)
                    Button("Auto-fill (\(Self.formatMinutesColon(mins)))") {
                        drafts[.totalEet] = hhmm
                        dispatch(.setTotalEet(hhmm))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
            }

            alternateFieldGroup(
                title: "Alternate 1",
                slot: .alternate1,
                destField: .alt1,
                routeField: .alt1Route,
                isSet: vm.record.plan.alternate1 != nil || vm.record.alternate1Route != nil,
                vm: vm
            )

            alternateFieldGroup(
                title: "Alternate 2",
                slot: .alternate2,
                destField: .alt2,
                routeField: .alt2Route,
                isSet: vm.record.plan.alternate2 != nil || vm.record.alternate2Route != nil,
                vm: vm
            )

            if vm.requiresAltnField18 {
                validatedTextField("ALTN/ Alternate Detail", field: .altnField18, uppercase: true, ascii: true, vm: vm)
            }
        }
    }

    @ViewBuilder
    private func supplementarySection(vm: FlightPlanFormState) -> some View {
        let fuelIssue = vm.issues.first { $0.field == .fuelEndurance }
        let reserveCaption = fuelReserveStatusCaption(vm: vm, fuelIssue: fuelIssue)

        Section("Supplementary Info (Item 19 / H-04 / G-01)") {
            VStack(alignment: .leading, spacing: 3) {
                validatedTextField("Fuel Endurance (HHMM)", field: .fuelEndurance, uppercase: true, ascii: true, vm: vm)
                if let reserveCaption {
                    Text(reserveCaption.text)
                        .font(.caption2)
                        .foregroundStyle(reserveCaption.color)
                }
            }
            validatedTextField("Persons on Board (POB)", field: .personsOnBoard, uppercase: true, ascii: true, vm: vm)
            validatedTextField("Aircraft Color & Marking (H-04)", field: .aircraftColor, uppercase: true, ascii: true, vm: vm)
            validatedTextField("Supplemental Remarks (Flight Service Only)", field: .supplementalRemarks, uppercase: false, ascii: true, vm: vm)
            Text(vm.supplementalRmkHint).font(.caption2).foregroundStyle(.secondary)
        }
    }

    @ViewBuilder
    private func vfrActivationSection(vm: FlightPlanFormState) -> some View {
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

    @ViewBuilder
    private func lifecycleActionsSection(vm: FlightPlanFormState) -> some View {
        Section("Lifecycle Actions") {
            let hasValidationErrors = vm.issues.contains { $0.severity == .error }
            ForEach(vm.capabilities) { cap in
                let isBrief = cap.action == "brief"
                let isBusy = isSubmitting || (isBrief && controller.isFetchingBriefing)
                let promptSignInOnTap = !cap.enabled
                    && vm.authBlockedReason != nil
                    && cap.disabledReason == vm.authBlockedReason
                    && (!hasValidationErrors || isBrief)
                VStack(alignment: .leading, spacing: 2) {
                    Button {
                        if promptSignInOnTap {
                            isAccountSheetPresented = true
                        } else {
                            handleCapabilityTap(cap.action)
                        }
                    } label: {
                        HStack {
                            Text(promptSignInOnTap ? "\(cap.label) (Sign In Required)" : cap.label)
                            Spacer()
                            if isBrief && controller.isFetchingBriefing {
                                ProgressView()
                                    .controlSize(.small)
                            } else if promptSignInOnTap {
                                Image(systemName: "person.badge.key")
                                    .foregroundStyle(.secondary)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .disabled((!cap.enabled && !promptSignInOnTap) || isBusy)
                    if let reason = cap.disabledReason, !cap.enabled {
                        Text(reason).font(.caption2).foregroundStyle(.secondary)
                    }
                }
            }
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
                        flushAllDirtyValidDrafts()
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
                        flushAllDirtyValidDrafts()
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
            validatedTextField("Standby Departure (ICAO)", field: .standbyDeparture, uppercase: true, ascii: true, vm: vm)
            validatedTextField("Standby Destination (ICAO)", field: .standbyDestination, uppercase: true, ascii: true, vm: vm)
            validatedTextField("Standby Speed (e.g. N0115)", field: .standbySpeed, uppercase: true, ascii: true, vm: vm)
            validatedTextField("Standby Level (e.g. A065 / F240)", field: .standbyLevel, uppercase: true, ascii: true, vm: vm)
            validatedTextField("Standby Route (e.g. DCT or JFK180020 V3)", field: .standbyRoute, uppercase: true, ascii: true, vm: vm)
            validatedTextField("Standby Total EET (HHMM)", field: .standbyTotalEet, uppercase: true, ascii: true, vm: vm)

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
        destField: DraftField,
        routeField: DraftField,
        isSet: Bool,
        vm: FlightPlanFormState
    ) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                validatedTextField("\(title) (Optional)", field: destField, uppercase: true, ascii: true, vm: vm)
                if isSet {
                    Button {
                        flushAllDirtyValidDrafts()
                        controller.divertToAlternate(slot)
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
                validatedTextField(
                    "\(title) Route (e.g. DCT or V3 MXE)",
                    field: routeField,
                    uppercase: true,
                    ascii: true,
                    font: .caption.monospaced(),
                    vm: vm
                )
            }
        }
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
                .onChange(of: useZuluTime) { _, isZulu in
                    var overrideTz: TimeZone?
                    if !isZulu {
                        let depCode = (drafts[.departure] ?? vm.record.plan.departure?.icaoString ?? "")
                            .trimmingCharacters(in: .whitespacesAndNewlines)
                        if !depCode.isEmpty,
                           let tzId = controller.estimatedDepartureTimezoneIdentifier(forAirport: depCode),
                           let tz = TimeZone(identifier: tzId) {
                            departureTzIdentifier = tzId
                            overrideTz = tz
                        }
                    }
                    applyDepartureDate(currentDepDate, timeZoneOverride: overrideTz)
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
                .onChange(of: departureTzIdentifier) { _, newId in
                    applyDepartureDate(currentDepDate, timeZoneOverride: TimeZone(identifier: newId))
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
                        ("+15m", 15),
                        ("+30m", 30),
                        ("+1h", 60),
                        ("+2h", 120),
                        ("+1d", 24 * 60),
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

    // MARK: - Draft Buffer TextField Infrastructure

    @ViewBuilder
    private func validatedTextField(
        _ prompt: String,
        field: DraftField,
        uppercase: Bool,
        ascii: Bool,
        font: Font? = nil,
        vm: FlightPlanFormState
    ) -> some View {
        let draftText = drafts[field] ?? modelValue(for: field, in: vm.record)
        let validationMsg = validationError(for: field, text: draftText, vm: vm)
        VStack(alignment: .leading, spacing: 2) {
            TextField(prompt, text: draftBinding(for: field, uppercase: uppercase))
                .focused($focusedField, equals: field)
                .onSubmit {
                    draftDebounceTask?.cancel()
                    draftDebounceTask = nil
                    commitDraft(field)
                }
                .textInputAutocapitalization(uppercase ? .characters : .never)
                .keyboardType(ascii ? .asciiCapable : .default)
                .autocorrectionDisabled(true)
                .font(font)
            if let validationMsg {
                Text(validationMsg)
                    .font(.caption2)
                    .foregroundStyle(.orange)
            }
        }
    }

    private func draftBinding(for field: DraftField, uppercase: Bool) -> Binding<String> {
        Binding(
            get: {
                if let existing = drafts[field] { return existing }
                guard let record = vm?.record else { return "" }
                return modelValue(for: field, in: record)
            },
            set: { next in
                let formatted = uppercase ? next.uppercased() : next
                drafts[field] = formatted
                scheduleDebouncedValidCommit(for: field)
            }
        )
    }

    private func scheduleDebouncedValidCommit(for field: DraftField) {
        draftDebounceTask?.cancel()
        draftDebounceTask = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(550))
            guard !Task.isCancelled else { return }
            commitDraft(field)
        }
    }

    private func commitDraft(_ field: DraftField) {
        guard let vm else { return }
        guard let raw = drafts[field] else { return }
        guard validationError(for: field, text: raw, vm: vm) == nil else { return }
        let currentModel = modelValue(for: field, in: vm.record)
        let normalizedRaw = normalizedComparable(raw, for: field)
        let normalizedModel = normalizedComparable(currentModel, for: field)
        guard normalizedRaw != normalizedModel else { return }
        dispatch(action(for: field, value: raw, record: vm.record))
    }

    private func flushAllDirtyValidDrafts() {
        draftDebounceTask?.cancel()
        draftDebounceTask = nil
        for field in DraftField.allCases {
            commitDraft(field)
        }
    }

    private func seedDrafts(from record: FlightPlanRecord, forceAll: Bool) {
        if forceAll {
            draftDebounceTask?.cancel()
            draftDebounceTask = nil
            focusedField = nil
        }
        for field in DraftField.allCases {
            if !forceAll && field == focusedField {
                continue
            }
            drafts[field] = modelValue(for: field, in: record)
        }
        lastSyncedRecordId = record.id
    }

    private func modelValue(for field: DraftField, in record: FlightPlanRecord) -> String {
        switch field {
        case .aircraftId: return record.plan.aircraftId.item7Code
        case .typField18: return record.plan.field18.typ ?? ""
        case .regField18: return record.plan.field18.reg ?? ""
        case .depField18: return record.plan.field18.dep ?? ""
        case .destField18: return record.plan.field18.dest ?? ""
        case .altnField18: return record.plan.field18.altn ?? ""
        case .departure: return record.plan.departure?.icaoString ?? ""
        case .destination: return record.plan.destination?.icaoString ?? ""
        case .speed: return record.plan.cruisingSpeed.icaoString
        case .level: return record.plan.cruisingLevel.icaoString
        case .route: return record.plan.routeRaw
        case .totalEet: return record.plan.totalEet?.hhmmString ?? ""
        case .alt1: return record.plan.alternate1?.icaoString ?? ""
        case .alt1Route: return record.alternate1Route?.routeRaw ?? ""
        case .alt2: return record.plan.alternate2?.icaoString ?? ""
        case .alt2Route: return record.alternate2Route?.routeRaw ?? ""
        case .fuelEndurance: return record.plan.supplementary.fuelEndurance?.hhmmString ?? ""
        case .personsOnBoard: return record.plan.supplementary.personsOnBoard
        case .aircraftColor: return record.plan.supplementary.colorAndMarkings
        case .supplementalRemarks: return record.plan.supplementary.supplementalRemarks ?? ""
        case .standbyDeparture: return record.standby?.plan.departure?.icaoString ?? ""
        case .standbyDestination: return record.standby?.plan.destination?.icaoString ?? ""
        case .standbySpeed: return record.standby?.plan.cruisingSpeed.icaoString ?? ""
        case .standbyLevel: return record.standby?.plan.cruisingLevel.icaoString ?? ""
        case .standbyRoute: return record.standby?.plan.routeRaw ?? ""
        case .standbyTotalEet: return record.standby?.plan.totalEet?.hhmmString ?? ""
        }
    }

    private func normalizedComparable(_ raw: String, for field: DraftField) -> String {
        switch field {
        case .typField18, .supplementalRemarks:
            return raw.trimmingCharacters(in: .whitespacesAndNewlines)
        default:
            return raw.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        }
    }

    private func action(for field: DraftField, value: String, record: FlightPlanRecord) -> FlightPlanFormAction {
        switch field {
        case .aircraftId:
            if record.plan.aircraftId.isCallsign {
                return .setAircraftId(.callsign(callsign: value, registration: record.plan.field18.reg))
            }
            let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
            if !trimmed.isEmpty {
                savedRegistrationForToggle = trimmed
            }
            return .setAircraftId(.registration(value))
        case .typField18: return .setField18Subfield(tag: "TYP/", value: value)
        case .regField18: return .setField18Subfield(tag: "REG/", value: value)
        case .depField18: return .setField18Subfield(tag: "DEP/", value: value)
        case .destField18: return .setField18Subfield(tag: "DEST/", value: value)
        case .altnField18: return .setField18Subfield(tag: "ALTN/", value: value)
        case .departure: return .setDeparture(value)
        case .destination: return .setDestination(value)
        case .speed: return .setCruisingSpeed(value)
        case .level: return .setCruisingLevel(value)
        case .route: return .setRoute(value)
        case .totalEet: return .setTotalEet(value)
        case .alt1: return .setAlternate1(value)
        case .alt1Route: return .setAlternate1Route(value)
        case .alt2: return .setAlternate2(value)
        case .alt2Route: return .setAlternate2Route(value)
        case .fuelEndurance: return .setFuelEndurance(value)
        case .personsOnBoard: return .setPersonsOnBoard(value)
        case .aircraftColor: return .setAircraftColor(value)
        case .supplementalRemarks: return .setSupplementalRemarks(value)
        case .standbyDeparture: return .setStandbyDeparture(value)
        case .standbyDestination: return .setStandbyDestination(value)
        case .standbySpeed: return .setStandbyCruisingSpeed(value)
        case .standbyLevel: return .setStandbyCruisingLevel(value)
        case .standbyRoute: return .setStandbyRoute(value)
        case .standbyTotalEet: return .setStandbyTotalEet(value)
        }
    }

    private func validationError(for field: DraftField, text: String, vm: FlightPlanFormState) -> String? {
        let s = text.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        switch field {
        case .departure, .standbyDeparture:
            if s.isEmpty || Self.isValidAerodromeCode(s, allowAfil: true) { return nil }
            return "Expected 3–5 char ICAO/fix code, ZZZZ, or AFIL."
        case .destination, .standbyDestination, .alt1, .alt2:
            if s.isEmpty || Self.isValidAerodromeCode(s, allowAfil: false) { return nil }
            return "Expected 3–5 char ICAO/fix code or ZZZZ."
        case .speed, .standbySpeed:
            if Self.isValidIcaoSpeed(s) { return nil }
            return "Expected N/K + 4 digits (e.g. N0115) or M + 3 digits (e.g. M084)."
        case .level, .standbyLevel:
            if Self.isValidIcaoLevel(s, allowVfrNnn: vm.allowVfrNnnLevel) { return nil }
            return vm.allowVfrNnnLevel
                ? "Expected Annn, Fnnn, Mnnnn, Snnnn, VFR, or VFR/nnn."
                : "Expected Annn, Fnnn, Mnnnn, Snnnn, or VFR."
        case .totalEet, .standbyTotalEet, .fuelEndurance:
            if s.isEmpty || Self.isValidHhmm(s) { return nil }
            return "Expected 4-digit HHMM (minutes 00–59, e.g. 0115)."
        case .personsOnBoard:
            if s.isEmpty || s == "TBN" { return nil }
            if s.allSatisfy(\.isNumber), let n = Int(s), n > 0 { return nil }
            return "Enter a positive count or TBN."
        default:
            return nil
        }
    }

    private static func isValidAerodromeCode(_ s: String, allowAfil: Bool) -> Bool {
        if s == "ZZZZ" { return true }
        if allowAfil && s == "AFIL" { return true }
        if s.count >= 2 && s.count <= 5 && s.utf8.allSatisfy({ ($0 >= 65 && $0 <= 90) || ($0 >= 48 && $0 <= 57) }) {
            return true
        }
        // 11-char lat/lon coordinate or aerodrome FRD (e.g. JFK180020)
        if s.count == 11 && (s.contains("N") || s.contains("S")) && (s.contains("E") || s.contains("W")) {
            return true
        }
        if s.count >= 9 && s.count <= 10 && s.utf8.allSatisfy({ ($0 >= 65 && $0 <= 90) || ($0 >= 48 && $0 <= 57) }) {
            return true
        }
        return false
    }

    private static func isValidIcaoSpeed(_ s: String) -> Bool {
        if s.hasPrefix("M") {
            let rest = s.dropFirst()
            return rest.count == 3 && rest.allSatisfy(\.isNumber)
        }
        if s.hasPrefix("K") || s.hasPrefix("N") {
            let rest = s.dropFirst()
            guard rest.count == 4 && rest.allSatisfy(\.isNumber), let v = Int(rest) else { return false }
            return v > 0 && v <= 3700
        }
        if s.count == 4 && s.allSatisfy(\.isNumber), let v = Int(s) {
            return v > 0 && v <= 3700
        }
        return false
    }

    private static func isValidIcaoLevel(_ s: String, allowVfrNnn: Bool) -> Bool {
        if s == "VFR" { return true }
        if allowVfrNnn && s.hasPrefix("VFR/") {
            let rest = s.dropFirst(4)
            return rest.count == 3 && rest.allSatisfy(\.isNumber)
        }
        if s.hasPrefix("A") || s.hasPrefix("F") {
            let rest = s.dropFirst()
            return rest.count == 3 && rest.allSatisfy(\.isNumber)
        }
        if s.hasPrefix("M") || s.hasPrefix("S") {
            let rest = s.dropFirst()
            return rest.count == 4 && rest.allSatisfy(\.isNumber)
        }
        if s.count == 3 && s.allSatisfy(\.isNumber), let v = Int(s) {
            return v >= 1 && v <= 999
        }
        return false
    }

    private static func isValidHhmm(_ s: String) -> Bool {
        guard s.count == 4 && s.allSatisfy(\.isNumber) else { return false }
        guard let mins = Int(s.suffix(2)) else { return false }
        return mins <= 59
    }

    // MARK: - EET & Fuel Helpers

    private func suggestedEetMinutes() -> Int? {
        if let compiled = controller.compiledRoute(for: .active)?.estimatedEteMinutes, compiled > 0 {
            return compiled
        }
        let distNm = controller.totalFlightPlanDistanceNm
        let ktas = max(controller.plannedCruiseKtas, 1.0)
        guard distNm > 0.1 else { return nil }
        return max(Int((distNm / ktas * 60.0).rounded()), 1)
    }

    private func fuelReserveStatusCaption(
        vm: FlightPlanFormState,
        fuelIssue: ValidationIssue?
    ) -> (text: String, color: Color)? {
        if let fuelIssue {
            return (fuelIssue.message, fuelIssue.severity == .error ? .red : .orange)
        }
        guard let fuelMin = vm.record.plan.supplementary.fuelEndurance.map({ Int($0.totalMinutes) }),
              let eetMin = vm.record.plan.totalEet.map({ Int($0.totalMinutes) }) else {
            return nil
        }
        let minReserve = vm.record.plan.flightRules == .ifr ? 45 : 30
        let reserve = fuelMin - eetMin
        let label = vm.record.plan.flightRules == .ifr ? "IFR 00:45" : "VFR 00:30"
        if reserve >= minReserve {
            return ("Reserve: +\(Self.formatMinutesColon(reserve)) (\(label) min met)", .green)
        }
        return ("Reserve: \(reserve >= 0 ? "+" : "-")\(Self.formatMinutesColon(abs(reserve))) (below \(label) min)", .orange)
    }

    private static func formatMinutesHhmm(_ mins: Int) -> String {
        let clamped = max(mins, 0)
        return String(format: "%02d%02d", min(clamped / 60, 99), clamped % 60)
    }

    private static func formatMinutesColon(_ mins: Int) -> String {
        let clamped = max(mins, 0)
        return String(format: "%02d:%02d", clamped / 60, clamped % 60)
    }

    // MARK: - Schedule & Timezone

    private var selectedTimeZone: TimeZone {
        if useZuluTime {
            return TimeZone(secondsFromGMT: 0) ?? .gmt
        }
        return TimeZone(identifier: departureTzIdentifier) ?? .current
    }

    private func applyDepartureDate(_ date: Date, timeZoneOverride: TimeZone? = nil) {
        let tz = timeZoneOverride ?? selectedTimeZone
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

    // MARK: - Lifecycle & Confirmations

    private func handleCapabilityTap(_ capAction: String) {
        flushAllDirtyValidDrafts()
        switch capAction {
        case "file":
            pendingConfirmation = .file
        case "cancel":
            pendingConfirmation = .cancel
        case "close":
            autoPrefillArrivalCloseLocationIfNeeded()
            pendingConfirmation = .close
        default:
            executeCapability(capAction)
        }
    }

    private func autoPrefillArrivalCloseLocationIfNeeded() {
        guard let vm else { return }
        guard case let .filed(meta) = vm.record.filing, meta.status == .overdue else { return }
        guard arrivalCloseLocation.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        if let own = controller.latestFrame?.ownship,
           let lat = own.latitudeDeg,
           let lon = own.longitudeDeg,
           let nearest = controller.nearestAirportIdent(nearLatitudeDeg: lat, longitudeDeg: lon) {
            arrivalCloseLocation = nearest
        }
    }

    private func confirmationTitle(for confirmation: PendingLifecycleConfirmation?) -> String {
        switch confirmation {
        case .file: return "File Flight Plan?"
        case .cancel: return "Cancel Flight Plan?"
        case .close: return "Close Flight Plan?"
        case nil: return ""
        }
    }

    private func confirmationButtonLabel(for confirmation: PendingLifecycleConfirmation) -> String {
        switch confirmation {
        case .file: return "File Flight Plan"
        case .cancel: return "Cancel Flight Plan"
        case .close: return "Close Flight Plan"
        }
    }

    private func confirmationMessage(for confirmation: PendingLifecycleConfirmation) -> String {
        guard let vm else { return "" }
        let p = vm.record.plan
        switch confirmation {
        case .file:
            let dep = p.departure?.icaoString ?? "—"
            let dest = p.destination?.icaoString ?? "—"
            let etd = vm.zuluDeparturePreview ?? "—"
            let eet = p.totalEet?.hhmmString ?? "—"
            let fuel = p.supplementary.fuelEndurance?.hhmmString ?? "—"
            let pob = p.supplementary.personsOnBoard.isEmpty ? "—" : p.supplementary.personsOnBoard
            let typeStr = p.flightType?.rawValue ?? "—"
            return [
                "Item 7: \(p.aircraftId.item7Code) · Item 8: \(p.flightRules.rawValue)/\(typeStr)",
                "Item 13: \(dep) @ \(etd)",
                "Item 15: \(p.cruisingSpeed.icaoString) \(p.cruisingLevel.icaoString) \(p.routeRaw)",
                "Item 16: \(dest) · EET \(eet)",
                "Item 19: Fuel \(fuel) · POB \(pob)",
                "Note: IFR/VFR flight rules are locked after filing."
            ].joined(separator: "\n")
        case .cancel:
            let dep = p.departure?.icaoString ?? "—"
            let dest = p.destination?.icaoString ?? "—"
            return "Cancel \(p.flightRules.rawValue) flight plan \(p.aircraftId.item7Code) (\(dep) → \(dest)) with Flight Service?"
        case .close:
            let loc = arrivalCloseLocation.trimmingCharacters(in: .whitespacesAndNewlines)
            if !loc.isEmpty {
                return "Close flight plan and stand down Search & Rescue? Arrival location: \(loc)."
            }
            return "Close flight plan and stand down Search & Rescue?"
        }
    }

    private func executeCapability(_ capAction: String) {
        guard let rec = vm?.record else { return }
        if capAction == "brief" {
            Task { @MainActor in
                let bundle = await controller.requestCurrentRouteBriefing()
                if let bundle {
                    let count = bundle.attentionItems.count
                    setNotice("Briefing loaded (\(count) attention item\(count == 1 ? "" : "s")).")
                    onBriefingLoaded?(bundle)
                } else {
                    errorMessage = controller.briefingErrorMessage ?? "Briefing request failed."
                }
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
                seedDrafts(from: updated, forceAll: false)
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

    // MARK: - Form Init / Sync / Dispatch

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

    private func initializeFormState(from record: FlightPlanRecord) {
        let switchedPlan = lastSyncedRecordId != record.id
        let now = Int64(Date().timeIntervalSince1970)
        let initialized = try? FplBridge.planFormInit(
            record: record,
            authGate: controller.authSessionGate,
            nowUnix: now
        )
        vm = initialized
        let activeRec = initialized?.record ?? record
        seedDrafts(from: activeRec, forceAll: switchedPlan)
        onRecordChanged?(activeRec)
        syncScheduleUiState(from: activeRec)
        autoPrefillArrivalCloseLocationIfNeeded()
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
            seedDrafts(from: updated, forceAll: false)
            onRecordChanged?(updated)
            syncScheduleUiState(from: updated)
            autoPrefillArrivalCloseLocationIfNeeded()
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
            seedDrafts(from: rec, forceAll: false)
            onRecordChanged?(rec)
        }
    }

    private func dispatch(_ action: FlightPlanFormAction) {
        if isEditingAuthoritative {
            if let reduced = controller.applyFormAction(action) {
                vm = reduced
                seedDrafts(from: reduced.record, forceAll: false)
                onRecordChanged?(reduced.record)
                errorMessage = nil
                return
            }
        }
        guard let current = vm else { return }
        do {
            let reduced = try FplBridge.planFormReduce(current, action: action)
            vm = reduced
            seedDrafts(from: reduced.record, forceAll: false)
            onRecordChanged?(reduced.record)
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    // MARK: - Formatting & Timezone Presets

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
