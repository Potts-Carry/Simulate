import FlightDeckKit
import SwiftUI

/// Files a flight plan with Flight Service and follows it until it is closed.
///
/// Every value, rule and problem comes from Rust as a `FlightPlanFormState`. Edits go to the
/// active plan, or to `recordOverride` when that is another saved plan.
struct PadIcaoFlightPlanFormContent: View {
    let controller: FlightDeckController
    var onNotice: ((String?) -> Void)?
    var onRecordChanged: ((FlightPlanRecord) -> Void)?
    var onBriefingLoaded: ((LeidosBriefingBundle) -> Void)?
    var onRegisterDraftFlusher: ((@escaping () -> FlightPlanRecord?) -> Void)?

    @State private var model: PadFilingModel
    @State private var clearance: PadClearanceModel
    @FocusState private var focus: PadFilingField?
    @Environment(\.clearanceDeliveryProvider) private var clearanceProvider

    init(
        controller: FlightDeckController,
        recordOverride: FlightPlanRecord? = nil,
        onNotice: ((String?) -> Void)? = nil,
        onRecordChanged: ((FlightPlanRecord) -> Void)? = nil,
        onBriefingLoaded: ((LeidosBriefingBundle) -> Void)? = nil,
        onRegisterDraftFlusher: ((@escaping () -> FlightPlanRecord?) -> Void)? = nil
    ) {
        self.controller = controller
        self.onNotice = onNotice
        self.onRecordChanged = onRecordChanged
        self.onBriefingLoaded = onBriefingLoaded
        self.onRegisterDraftFlusher = onRegisterDraftFlusher
        _model = State(initialValue: PadFilingModel(controller: controller, recordOverride: recordOverride))
        _clearance = State(initialValue: PadClearanceModel(controller: controller))
    }

    var body: some View {
        ScrollViewReader { scroller in
            ScrollView {
                VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                    if let state = model.state {
                        PadFilingSections(model: model, clearance: clearance, state: state, focus: $focus)
                    } else {
                        placeholder
                    }
                }
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.vertical, PadStyle.Space.medium)
            }
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: model.arrival) { _, arrival in
                guard let arrival else { return }
                withAnimation(.snappy) { scroller.scrollTo(arrival.place, anchor: .center) }
                focus = arrival.place.field
            }
        }
        .onChange(of: focus) { old, new in model.moveFocus(from: old, to: new) }
        .onChange(of: controller.authoritativePlanRecord) { _, record in model.follow(record) }
        .onChange(of: model.record) { _, record in clearance.follow(record) }
        .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in model.reload() }
        .onAppear(perform: start)
        .onDisappear {
            model.finishAll()
            clearance.stop()
        }
        .task { await model.syncIfFiled() }
        .task { await keepTime() }
        .modifier(PadFilingDialogs(model: model))
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                Button("Done") { focus = nil }
            }
        }
    }

    @ViewBuilder
    private var placeholder: some View {
        PadSection {
            if let failure = model.failure {
                PadPlaceholder(kind: .failed, title: "No flight plan to show", message: failure)
            } else {
                PadPlaceholder(
                    kind: .empty, title: "No flight plan yet",
                    message: "It comes with the route you enter on the Route page. You can also start with an empty form."
                )
            }
            PadDivider()
            PadActionRow(title: "Start with an empty form", action: model.startPlan)
        }
    }

    private func start() {
        model.onNotice = onNotice
        model.onRecordChanged = onRecordChanged
        model.onBriefingLoaded = onBriefingLoaded
        model.load()
        if controller.activeFplEditingSlot == .standby, model.record?.standby != nil {
            model.openGroups.insert(.standby)
        }
        clearance.start(with: model.record, provider: clearanceProvider)
        onRegisterDraftFlusher? {
            model.finishAll()
            return model.record
        }
    }

    /// Request windows open, clearances lapse and plans become overdue while the form is shown.
    private func keepTime() async {
        while (try? await Task.sleep(for: .seconds(60))) != nil {
            model.tick()
            clearance.tick()
        }
    }
}
