import Foundation
import flightdeck_ffiFFI

/// Shared plain-English report and structured fields produced by Rust `flightdeck-briefing`.
public struct DecodedAviationReport: Codable, Equatable, Sendable {
    public let decodedText: String
    public let fields: [BriefingDecodedField]

    public init(decodedText: String = "", fields: [BriefingDecodedField] = []) {
        self.decodedText = decodedText
        self.fields = fields
    }
}

/// General-purpose aviation text decoder shared across Briefing Tour, Airport Weather, and NOTAMs.
public enum AviationTextDecoder {
    private static let decoder = JSONDecoder()

    /// Decodes a raw aviation report (`"metar"`, `"taf"`, `"notam"`) using Rust `flightdeck-briefing`.
    public static func decode(
        kind: String,
        rawText: String,
        flightCategory: String? = nil
    ) -> DecodedAviationReport {
        let kindData = Data(kind.utf8)
        let textData = Data(rawText.utf8)
        let fcatData = Data((flightCategory ?? "").utf8)

        let outData: Data = withBytes(kindData) { kPtr, kLen in
            withBytes(textData) { tPtr, tLen in
                withBytes(fcatData) { fPtr, fLen in
                    takeBuffer(
                        flightdeck_decode_aviation_text_json(
                            kPtr,
                            kLen,
                            tPtr,
                            tLen,
                            fPtr,
                            fLen
                        )
                    )
                }
            }
        }
        return (try? decoder.decode(DecodedAviationReport.self, from: outData))
            ?? DecodedAviationReport(decodedText: rawText, fields: [])
    }

    /// Decodes a raw `METAR` / `SPECI` string via Rust.
    public static func decodeMetar(
        _ rawMetar: String,
        flightCategory: String? = nil
    ) -> DecodedAviationReport {
        decode(kind: "metar", rawText: rawMetar, flightCategory: flightCategory)
    }

    /// Decodes a raw `TAF` string period-by-period via Rust.
    public static func decodeTaf(_ rawTaf: String) -> DecodedAviationReport {
        decode(kind: "taf", rawText: rawTaf, flightCategory: nil)
    }

    /// Decodes a raw `NOTAM` / `TFR` / advisory string via Rust.
    public static func decodeNotam(_ rawNotam: String) -> DecodedAviationReport {
        decode(kind: "notam", rawText: rawNotam, flightCategory: nil)
    }

    private static func withBytes<R>(
        _ data: Data,
        _ body: (UnsafePointer<UInt8>?, Int) -> R
    ) -> R {
        if data.isEmpty {
            return body(nil, 0)
        }
        return data.withUnsafeBytes { raw in
            let ptr = raw.bindMemory(to: UInt8.self).baseAddress
            return body(ptr, data.count)
        }
    }

    private static func takeBuffer(_ buf: FlightDeckByteBuffer) -> Data {
        defer { flightdeck_byte_buffer_free(buf) }
        guard let ptr = buf.ptr, buf.len > 0 else { return Data() }
        return Data(bytes: ptr, count: buf.len)
    }
}
