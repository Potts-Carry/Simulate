#if os(macOS)
import Foundation

// Host-test workaround, not product code.
//
// The macOS 27.3 SDK declares `Date.<=` and `Date.>=` as `@backDeployed(before: macOS 27.2)`,
// so a binary built with it calls the copies in the OS Foundation whenever the host reports
// macOS 27.2 or later. Some macOS 27.2 beta builds (for example 26B5086k) report 27.2 and do
// not export those two symbols; the weak reference is then null and any `Date <=` / `Date >=`
// in the test bundle crashes with SIGSEGV at address 0.
//
// Defining the two symbols in the test bundle resolves them at link time for the bundle and
// for the `FlightDeckKit` objects linked into it. The semantics match Foundation's. The app
// targets never include this file. Delete it once no supported host is missing the symbols.

@_silgen_name("$s10Foundation4DateV2leoiySbAC_ACtFZ")
public func foundationDateLessThanOrEqualHostShim(_ lhs: Date, _ rhs: Date) -> Bool {
    !(lhs > rhs)
}

@_silgen_name("$s10Foundation4DateV2geoiySbAC_ACtFZ")
public func foundationDateGreaterThanOrEqualHostShim(_ lhs: Date, _ rhs: Date) -> Bool {
    !(lhs < rhs)
}
#endif
