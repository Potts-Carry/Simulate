/// A row that has just come into view. The count tells two visits of the same row apart.
struct PadFilingArrival: Equatable {
    let place: PadFilingPlace
    let count: Int
}
