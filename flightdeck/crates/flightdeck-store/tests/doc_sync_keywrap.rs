//! Unit tests for Passkey PRF KEK-wrap / unwrap primitives (`flightdeck_store::e2ee`).

use flightdeck_store::e2ee::{
    E2eeKeyMaterial, PRF_KDF_VERSION, derive_prf_salt, global_prf_eval_salt, unwrap_smk_with_prf,
    wrap_smk_with_prf_and_nonce,
};
use flightdeck_store::{StoreError, decode_base64, encode_base64};

#[test]
fn prf_salt_helpers_are_deterministic_and_isolated() {
    let g1 = global_prf_eval_salt();
    let g2 = global_prf_eval_salt();
    assert_eq!(g1, g2);

    let u1 = derive_prf_salt("pilot-a");
    let u2 = derive_prf_salt("pilot-b");
    assert_eq!(u1, derive_prf_salt("pilot-a"));
    assert_ne!(u1, u2);
    assert_ne!(u1, g1);
}

#[test]
fn prf_keywrap_roundtrip_and_strict_aad_verification() {
    let smk = [0xA7_u8; 32];
    let prf_secret = [0x5C_u8; 32];
    let wrong_secret = [0x5D_u8; 32];
    let salt = global_prf_eval_salt();
    let nonce = [0x11_u8; 24];
    let user_id = "sub-pilot-alpha";
    let cred_id = "cred_abc-123_XYZ";

    let wrapped = wrap_smk_with_prf_and_nonce(&smk, &prf_secret, &salt, user_id, cred_id, nonce);
    assert!(wrapped.is_ok());
    let Ok(wrapped) = wrapped else { return };
    assert_eq!(wrapped.kdf_version, PRF_KDF_VERSION);
    assert_eq!(wrapped.prf_salt_b64, encode_base64(&salt));
    assert_eq!(wrapped.key_id, E2eeKeyMaterial::from_smk(smk).key_id_hex());

    let unwrapped = unwrap_smk_with_prf(
        &wrapped.wrapped_smk_b64,
        &prf_secret,
        user_id,
        cred_id,
        &wrapped.key_id,
    );
    assert_eq!(unwrapped, Ok(smk));

    assert!(matches!(
        unwrap_smk_with_prf(
            &wrapped.wrapped_smk_b64,
            &wrong_secret,
            user_id,
            cred_id,
            &wrapped.key_id
        ),
        Err(StoreError::Crypto(_))
    ));
    assert!(matches!(
        unwrap_smk_with_prf(
            &wrapped.wrapped_smk_b64,
            &prf_secret,
            "sub-pilot-beta",
            cred_id,
            &wrapped.key_id
        ),
        Err(StoreError::Crypto(_))
    ));
    assert!(matches!(
        unwrap_smk_with_prf(
            &wrapped.wrapped_smk_b64,
            &prf_secret,
            user_id,
            "other-cred",
            &wrapped.key_id
        ),
        Err(StoreError::Crypto(_))
    ));
    assert!(matches!(
        unwrap_smk_with_prf(
            &wrapped.wrapped_smk_b64,
            &prf_secret,
            user_id,
            cred_id,
            "0000000000000000"
        ),
        Err(StoreError::Crypto(_))
    ));

    let raw = decode_base64(&wrapped.wrapped_smk_b64);
    assert!(raw.is_ok());
    let Ok(mut raw) = raw else { return };
    if let Some(last) = raw.last_mut() {
        *last ^= 0x01;
    }
    let tampered = encode_base64(&raw);
    assert!(matches!(
        unwrap_smk_with_prf(&tampered, &prf_secret, user_id, cred_id, &wrapped.key_id),
        Err(StoreError::Crypto(_))
    ));
}
