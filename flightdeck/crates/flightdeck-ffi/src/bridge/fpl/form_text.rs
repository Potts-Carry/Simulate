//! C-ABI entry points for the texts of the filing form.

use core::ffi::c_char;

use icao_fpl::{
    FormTextKind, form_text_unit, read_form_text, show_form_text, spell_out_colors, type_colors,
};
use serde::{Deserialize, Serialize};

use super::super::FlightDeckByteBuffer;
use super::{json_ok, read_json};

#[derive(Deserialize)]
struct FormText {
    text: String,
    kind: FormTextKind,
}

/// Reads what a pilot wrote on the filing form: `{ "text", "kind" }` in, and `{ "value" }` to store
/// or `{ "problem" }` to show out.
///
/// # Safety
///
/// `form_text_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_read_form_text_json(
    form_text_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<FormText>(form_text_json, "form_text_json") } {
        Ok(form) => json_ok(&read_form_text(&form.text, form.kind)),
        Err(reply) => reply,
    }
}

/// Shows a stored value on the filing form: `{ "text", "kind" }` in, `{ "text", "editable",
/// "unit" }` out.
///
/// # Safety
///
/// `form_text_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_show_form_text_json(
    form_text_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<FormText>(form_text_json, "form_text_json") } {
        Ok(form) => json_ok(&show_form_text(&form.text, form.kind)),
        Err(reply) => reply,
    }
}

/// Unit to show after the text in a field, whether it is stored or being typed, as a JSON string.
/// `null` when the text names its own.
///
/// # Safety
///
/// `form_text_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_form_text_unit_json(
    form_text_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<FormText>(form_text_json, "form_text_json") } {
        Ok(form) => json_ok(&form_text_unit(&form.text, form.kind)),
        Err(reply) => reply,
    }
}

#[derive(Serialize)]
struct TypedColors {
    text: String,
    meaning: Option<String>,
}

/// Reads the colors of an aircraft while they are typed: a JSON string in, and `{ "text",
/// "meaning" }` out. `text` has only what a flight plan can carry; `meaning` says it in words and
/// is `null` when there is nothing to say.
///
/// # Safety
///
/// `colors_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_type_colors_json(
    colors_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<String>(colors_json, "colors_json") } {
        Ok(typed) => {
            let text = type_colors(&typed);
            let meaning = spell_out_colors(&text);
            json_ok(&TypedColors { text, meaning })
        }
        Err(reply) => reply,
    }
}
