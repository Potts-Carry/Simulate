import SwiftUI
import FlightDeckKit

/// Thin SwiftUI editor strictly driven by Rust `VehicleEditorState` & `VehicleEditorAction` (A-02, A-03, A-06, B-03, H-04).
struct PadVehicleEditorSheet: View {
    @Bindable var controller: FlightDeckController
    var initialVehicle: UserVehicle?
    @Environment(\.dismiss) private var dismiss

    @State private var selectedId: String = ""
    @State private var vm: VehicleEditorState?
    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            Form {
                Section("Saved Aircraft") {
                    Picker("Aircraft", selection: $selectedId) {
                        ForEach(controller.userVehicles) { v in
                            Text("\(v.identity.registration) · \(v.identity.aircraftType.displayCode)\(v.isDefault ? " ★" : "")")
                                .tag(v.id)
                        }
                    }
                    .onChange(of: selectedId) { _, newId in
                        if let found = controller.userVehicles.first(where: { $0.id == newId }) {
                            vm = try? FplBridge.vehicleEditorInit(found)
                        }
                    }
                    HStack {
                        Button("New Aircraft") {
                            let fresh = UserVehicle(
                                id: UUID().uuidString,
                                ownerUserId: controller.activeUserId,
                                displayName: "New Aircraft",
                                isDefault: false,
                                identity: VehicleIdentity(registration: "N")
                            )
                            selectedId = fresh.id
                            vm = try? FplBridge.vehicleEditorInit(fresh)
                        }
                        Spacer()
                        if let v = vm?.vehicle, controller.userVehicles.contains(where: { $0.id == v.id && !$0.isDefault }) {
                            Button("Set Default") {
                                try? controller.setDefaultUserVehicle(id: v.id)
                                vm = try? FplBridge.vehicleEditorInit(controller.selectedUserVehicle)
                            }
                        }
                    }
                }

                if let vm {
                    Section("Airframe Identity (Items 7, 9, CODE/)") {
                        TextField("Display Name", text: textBinding({ vm.vehicle.displayName }) { .setDisplayName($0) })
                        TextField("Tail Registration (e.g. N172SP)", text: textBinding({ vm.vehicle.identity.registration }) { .setRegistration($0) })
                            .textInputAutocapitalization(.characters)
                        TextField("Callsign (Optional — auto-sets REG/)", text: textBinding({ vm.vehicle.identity.defaultCallsign ?? "" }) { .setDefaultCallsign($0) })
                            .textInputAutocapitalization(.characters)
                        TextField("ICAO Type (e.g. C172 or ZZZZ)", text: Binding(
                            get: { vm.vehicle.identity.aircraftType.displayCode },
                            set: { code in
                                dispatch(.setAircraftType(code: code, typDescription: vm.vehicle.identity.aircraftType.typDescription, autoWake: true))
                            }
                        ))
                        .textInputAutocapitalization(.characters)

                        if vm.requiresTypDescription {
                            TextField("TYP/ Non-standard Aircraft Description", text: Binding(
                                get: { vm.vehicle.identity.aircraftType.typDescription ?? "" },
                                set: { desc in
                                    dispatch(.setAircraftType(code: "ZZZZ", typDescription: desc, autoWake: false))
                                }
                            ))
                        }

                        Picker("Wake Turbulence (Item 9)", selection: Binding(
                            get: { vm.vehicle.identity.wakeTurbulence },
                            set: { dispatch(.setWakeTurbulence($0)) }
                        )) {
                            ForEach(WakeTurbulenceCategory.allCases, id: \.self) { w in
                                Text(w.rawValue).tag(w)
                            }
                        }
                        TextField("ICAO 24-bit Hex (CODE/)", text: textBinding({ vm.vehicle.identity.icao24Hex ?? "" }) { .setIcao24Hex($0) })
                            .textInputAutocapitalization(.characters)
                    }

                    Section("Field 10a Com/Nav & MEL (\(vm.encoded10aPreview))") {
                        ForEach([ComNavCode.S, .G, .D, .O, .L, .B, .R, .Z, .Y, .W, .H, .I, .N], id: \.self) { code in
                            let entry = vm.vehicle.avionics.comNav.entries.first { $0.code == code }
                            HStack {
                                Text(code.rawValue)
                                    .font(.body.monospaced().bold())
                                Spacer()
                                Toggle("Installed", isOn: Binding(
                                    get: { entry != nil },
                                    set: { on in dispatch(.setComNavCode(code: code, installed: on, serviceable: entry?.serviceable ?? true)) }
                                ))
                                .labelsHidden()
                                if let entry {
                                    Toggle(entry.serviceable ? "OK" : "INOP", isOn: Binding(
                                        get: { entry.serviceable },
                                        set: { srv in dispatch(.setComNavCode(code: code, installed: true, serviceable: srv)) }
                                    ))
                                    .toggleStyle(.button)
                                    .tint(entry.serviceable ? .green : .orange)
                                }
                            }
                        }
                    }

                    Section("Field 10b Surveillance & MEL (\(vm.encoded10bPreview))") {
                        Picker("Transponder", selection: Binding(
                            get: { vm.vehicle.avionics.surveillance.transponder?.code },
                            set: { code in
                                dispatch(.setTransponder(code.map { EquipmentToggle(code: $0, serviceable: true) }))
                            }
                        )) {
                            Text("None").tag(TransponderCode?.none)
                            ForEach(TransponderCode.allCases, id: \.self) { c in
                                Text(c.rawValue).tag(TransponderCode?.some(c))
                            }
                        }
                        if let xpdr = vm.vehicle.avionics.surveillance.transponder {
                            Toggle("Transponder Serviceable", isOn: Binding(
                                get: { xpdr.serviceable },
                                set: { srv in dispatch(.setTransponder(EquipmentToggle(code: xpdr.code, serviceable: srv))) }
                            ))
                        }
                        Picker("1090ES ADS-B", selection: Binding(
                            get: { vm.vehicle.avionics.surveillance.adsb1090?.code },
                            set: { code in
                                dispatch(.setAdsb1090(code.map { EquipmentToggle(code: $0, serviceable: true) }))
                            }
                        )) {
                            Text("None").tag(Adsb1090Code?.none)
                            ForEach(Adsb1090Code.allCases, id: \.self) { c in
                                Text(c.rawValue).tag(Adsb1090Code?.some(c))
                            }
                        }
                        Picker("UAT ADS-B", selection: Binding(
                            get: { vm.vehicle.avionics.surveillance.adsbUat?.code },
                            set: { code in
                                dispatch(.setAdsbUat(code.map { EquipmentToggle(code: $0, serviceable: true) }))
                            }
                        )) {
                            Text("None").tag(AdsbUatCode?.none)
                            ForEach(AdsbUatCode.allCases, id: \.self) { c in
                                Text(c.rawValue).tag(AdsbUatCode?.some(c))
                            }
                        }
                    }

                    Section("Appearance & Survival Equipment (Item 19 / H-04)") {
                        TextField("Aircraft Color & Markings (Required, e.g. WHITE:BLUE)", text: textBinding({ vm.vehicle.sar.colorAndMarkings }) { .setColorAndMarkings($0) })
                            .textInputAutocapitalization(.characters)
                        Toggle("ELT / ELBA Emergency Beacon", isOn: Binding(
                            get: { vm.vehicle.sar.emergencyRadios.elba },
                            set: { v in
                                let r = vm.vehicle.sar.emergencyRadios
                                dispatch(.setEmergencyRadios(vhf: r.vhf, uhf: r.uhf, elba: v))
                            }
                        ))
                    }

                    if !vm.issues.isEmpty {
                        Section("Validation") {
                            ForEach(vm.issues) { issue in
                                Label(issue.message, systemImage: "exclamationmark.triangle.fill")
                                    .font(.caption)
                                    .foregroundStyle(.orange)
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
            .navigationTitle("Aircraft & Avionics")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        guard let v = vm?.vehicle else { return }
                        do {
                            try controller.upsertUserVehicle(v)
                            dismiss()
                        } catch {
                            errorMessage = error.localizedDescription
                        }
                    }
                    .disabled(vm?.canSave != true)
                }
            }
            .onAppear {
                let target = initialVehicle ?? controller.selectedUserVehicle
                selectedId = target.id
                vm = try? FplBridge.vehicleEditorInit(target)
            }
        }
    }

    private func textBinding(_ get: @escaping () -> String, _ action: @escaping (String) -> VehicleEditorAction) -> Binding<String> {
        Binding(get: get, set: { dispatch(action($0)) })
    }

    private func dispatch(_ action: VehicleEditorAction) {
        guard let current = vm else { return }
        do {
            vm = try FplBridge.vehicleEditorReduce(current, action: action)
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }
}
