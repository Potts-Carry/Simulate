import Foundation
import Testing
@testable import FlightDeckAuth

/// The request file the credential page AirDrops to the operator must match what
/// `flightdeck-issuer issue --request` parses (sokoly-cloud design-aerocred-client §7.1).
@Suite("Credential request file")
struct CredentialRequestTests {
    private static let jwk = #"{"crv":"P-256","kty":"EC","x":"AAAA","y":"BBBB"}"#

    @Test("File carries type, version 1, label and the device JWK as an object")
    func fileShape() throws {
        let data = try CredentialRequest(label: "potato iPad", holderJwkJson: Self.jwk).fileData()
        let obj = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        #expect(obj["type"] as? String == "flightdeck-credential-request")
        #expect(obj["version"] as? Int == 1)
        #expect(obj["label"] as? String == "potato iPad")
        let jwk = try #require(obj["holder_jwk"] as? [String: Any])
        #expect(jwk["kty"] as? String == "EC")
        #expect(obj.count == 4)
    }

    @Test("File name is a recognisable ASCII slug")
    func fileName() {
        #expect(CredentialRequest(label: "potato's iPad Pro", holderJwkJson: Self.jwk).fileName == "potato-s-iPad-Pro.fdreq")
        #expect(CredentialRequest(label: "飞行", holderJwkJson: Self.jwk).fileName == "flightdeck.fdreq")
    }

    @Test("A JWK that is not JSON is rejected")
    func badJwk() {
        #expect(throws: (any Error).self) {
            try CredentialRequest(label: "x", holderJwkJson: "not json").fileData()
        }
    }
}
