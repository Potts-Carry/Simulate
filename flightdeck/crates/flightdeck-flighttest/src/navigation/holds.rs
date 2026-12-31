//! Independent comparisons. An unknown field never supplies a default for another.
use super::{Book, Navigation, difference};

#[derive(Default)]
pub(super) struct Holds {
    step: Option<String>,
    reply: Option<String>,
    multiple: bool,
}

fn question(key: &str) -> Option<&'static str> {
    match key {
        "hold-unknown" => Some("hold-unknown"),
        "hold-course" => Some("hold-course"),
        "hold-left" | "hold-turn" => Some("hold-turn"),
        "hold-nm" | "hold-distance" => Some("hold-distance"),
        "hold-altitude" => Some("hold-altitude"),
        _ => None,
    }
}
fn number(field: &str) -> Option<u32> {
    field
        .bytes()
        .all(|c| c.is_ascii_digit())
        .then(|| field.parse().ok())
        .flatten()
}
fn known(fields: &[&str]) -> bool {
    let [
        fix,
        "000",
        height,
        "000",
        "L" | "R",
        "000",
        course,
        length,
        "0" | "1",
    ] = fields
    else {
        return false;
    };
    !fix.is_empty()
        && fix.len() <= 6
        && fix
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && height.strip_prefix("AA").and_then(number).is_some()
        && course.len() == 4
        && number(course).is_some_and(|c| c <= 360)
        && number(length).is_some_and(|n| n > 0)
}
impl Holds {
    pub fn start(&mut self, key: &str, book: &mut Book) {
        if let Some(id) = question(key) {
            self.step = Some(key.to_owned());
            self.reply = None;
            self.multiple = false;
            book.answer(id, "Waiting for a panel reply.".into());
        }
    }
    pub fn observe(&mut self, ms: u64, msg: &str, primary: bool, book: &mut Book) {
        let mut replies = msg.split(":H:").skip(1).filter_map(|s| s.split(':').next());
        let mut first = None;
        let mut multiple = false;
        for raw in replies.by_ref() {
            if !known(&raw.split(',').collect::<Vec<_>>()) {
                let flight = book.range.map_or(0, |r| r.flight);
                if book.unknown_holds.insert(raw.to_owned()) {
                    let s = book.stat("hold-unknown");
                    s.have = s.have.wrapping_add(1);
                    s.values.push(format!("Flight {flight} · {ms} ms · {raw}"));
                }
            }
            multiple |= first.is_some();
            first.get_or_insert(raw);
        }
        if primary && let Some(id) = self.step.as_deref().and_then(question) {
            self.reply = first.map(str::to_owned);
            self.multiple = multiple;
            book.answer(
                id,
                if multiple {
                    "Several holds in the reply."
                } else if first.is_some() {
                    "Hold received."
                } else {
                    "No hold in the panel reply."
                }
                .into(),
            );
        }
    }
}
impl Navigation {
    pub(super) fn compare_hold(&mut self, ms: u64, key: &str, value: &str, book: &mut Book) {
        let Some(id) = question(key) else { return };
        if self.holds.step.as_deref() != Some(key) {
            return;
        }
        self.holds.step = None;
        let Some(raw) = self.holds.reply.take() else {
            pending(
                book,
                id,
                "No hold in the panel reply. Activate the hold and try again.",
            );
            return;
        };
        if id == "hold-unknown" {
            return;
        }
        if self.holds.multiple {
            pending(book, id, "Several holds in the reply. Try one at a time.");
            return;
        }
        let fields = raw.split(',').collect::<Vec<_>>();
        let typed = value.trim().parse::<f64>().ok().filter(|x| x.is_finite());
        if id == "hold-turn" {
            match fields.get(4) {
                Some(&"L") => answer(
                    book,
                    id,
                    true,
                    "Panel sent left turns. You selected left.".into(),
                ),
                Some(&"R") => answer(
                    book,
                    id,
                    false,
                    "Panel sent right turns. You selected left.".into(),
                ),
                _ => pending(book, id, "Turn direction unknown. Saved for review."),
            }
        }
        if matches!(id, "hold-course" | "hold-turn") {
            self.course(ms, &fields, typed, book);
            return;
        }
        let Some(x) = typed.filter(|v| *v > 0.) else {
            pending(book, id, "Enter a positive number and try again.");
            return;
        };
        if id == "hold-distance"
            && let Some(n) = fields.get(7).and_then(|s| number(s))
            && let Some(unit @ ("0" | "1")) = fields.get(8).copied()
        {
            let units = if unit == "1" { "NM" } else { "minutes" };
            let ok = unit == "1" && (f64::from(n) - 10. * x).abs() < 0.1;
            answer(
                book,
                id,
                ok,
                format!(
                    "Panel sent {:.1} {units}. You entered {x} NM.",
                    f64::from(n) / 10.
                ),
            );
        } else if id == "hold-altitude"
            && let Some(ft) = fields
                .get(2)
                .and_then(|s| s.strip_prefix("AA"))
                .and_then(number)
        {
            answer(
                book,
                id,
                f64::from(ft) == x,
                format!("Panel sent {ft} ft. You entered {x} ft."),
            );
        } else {
            pending(book, id, "Unknown hold value. Saved for review.");
        }
    }
    fn course(&self, ms: u64, fields: &[&str], typed: Option<f64>, book: &mut Book) {
        let id = "hold-course";
        let Some(x) = typed.filter(|v| (0.0..=360.).contains(v)) else {
            pending(book, id, "Enter a course from 0 to 360 degrees.");
            return;
        };
        let raw = fields.get(6).copied().unwrap_or_default();
        let Some(angle) = number(raw).filter(|v| *v <= 360) else {
            pending(book, id, "Unknown course. Saved for review.");
            return;
        };
        let Some((_, var)) = self
            .variation
            .filter(|(t, v)| ms.abs_diff(*t) < 5000 && v.abs() >= 0.7)
            .filter(|_| self.latest.is_some_and(|f| ms.abs_diff(f.ms) <= 2000))
        else {
            pending(
                book,
                id,
                "Need a current position and at least 0.7° of local variation.",
            );
            return;
        };
        let magnetic = difference(x, angle.into());
        let true_error = difference(x + var, angle.into());
        let kind = match (magnetic < 0.5, true_error < 0.5) {
            (true, false) => "Magnetic",
            (false, true) => "True",
            (false, false) => "Neither",
            (true, true) => "Both fit",
        };
        let text = format!("Panel sent {angle}°. You entered {x}°. {kind}.");
        let detail = format!(
            "{text} Raw {raw}, east variation {var:.2}°, magnetic error {magnetic:.2}°, true error {true_error:.2}°"
        );
        if kind == "Both fit" {
            pending(book, id, &text);
            book.stat(id).notes.push(detail);
            return;
        }
        let fits = matches!(kind, "Magnetic" | "True");
        let consistent = !fits || book.course_reference.get_or_insert(kind) == &kind;
        let detail = if consistent {
            detail
        } else {
            format!("Conflicting course references. {detail}")
        };
        book.add(id, 1, fits && consistent, detail, "0.5°");
        book.answer(id, text);
    }
}
fn pending(book: &mut Book, id: &'static str, text: &str) {
    let s = book.stat(id);
    s.pending = Some(text.into());
    s.notes.push(text.into());
    book.retry(id, text.into());
}
fn answer(book: &mut Book, id: &'static str, ok: bool, text: String) {
    book.add(id, 1, ok, text.clone(), "panel readback");
    book.answer(id, text);
}
