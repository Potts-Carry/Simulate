//! A pack instrument as a [`DialSource`]: the pack states the case, units,
//! scale, markings, Kollsman range and, in its optional `dial` block, the
//! printed face; Indicate's built-in gauge of the same kind supplies the
//! rest.

use indicate_instrument_analog::{
    AnalogDialSpec, DialChannel, DialInput, DialUnit, FailurePose, MarkArc, Paint, PointerShape,
    PointerStyle, Radial, ScalePoint, TickSet,
};
use syspack::{
    DialFaceSpec, DialUnitSpec, FailureSpec, InstrumentKindSpec, InstrumentSpec, KollsmanSpec,
    MarkingSpec, PointerShapeSpec, SourceBinding,
};

use super::DialError;
use super::house::{self, FACE_SHARE_OF_CASE};
use super::source::{DialSource, LawSource, LegendSource, PointerSource};

/// One turn of each altimeter hand, feet: hundreds, thousands, ten thousands.
const ALTIMETER_TURNS: [f32; 3] = [1_000.0, 10_000.0, 100_000.0];

fn unit(unit: DialUnitSpec) -> DialUnit {
    match unit {
        DialUnitSpec::Knots => DialUnit::Knots,
        DialUnitSpec::MilesPerHour => DialUnit::MilesPerHour,
        DialUnitSpec::KilometresPerHour => DialUnit::KilometresPerHour,
        DialUnitSpec::Feet => DialUnit::Feet,
        DialUnitSpec::Metres => DialUnit::Metres,
        DialUnitSpec::FeetPerMinute => DialUnit::FeetPerMinute,
        DialUnitSpec::MetresPerSecond => DialUnit::MetresPerSecond,
        DialUnitSpec::InchesOfMercury => DialUnit::InchesOfMercury,
        DialUnitSpec::Hectopascals => DialUnit::Hectopascals,
        DialUnitSpec::Kilopascals => DialUnit::Kilopascals,
        DialUnitSpec::PoundsPerSquareInch => DialUnit::PoundsPerSquareInch,
        DialUnitSpec::RevolutionsPerMinute => DialUnit::RevolutionsPerMinute,
    }
}

/// The state lane `spec` reads and its engraved unit.
fn primary(spec: &InstrumentSpec) -> Result<DialChannel, DialError> {
    let unsupported = || DialError::UnsupportedSource {
        instrument: spec.id.clone(),
        source_name: spec.source.clone(),
    };
    let engine = || match SourceBinding::parse(&spec.source) {
        Some(SourceBinding::Engine { index, quantity }) => Some((index, quantity)),
        _ => None,
    };
    let (input, units) = match &spec.kind {
        InstrumentKindSpec::Airspeed { units, .. } => (DialInput::IndicatedAirspeed, *units),
        InstrumentKindSpec::Altimeter { units, .. } => (DialInput::BaroAltitude, *units),
        InstrumentKindSpec::VerticalSpeed { units, .. } => {
            (DialInput::IndicatedVerticalSpeed, *units)
        }
        InstrumentKindSpec::PressureGauge { units, .. } => match engine() {
            Some((engine, q)) if q == "manifold_pressure" => (
                DialInput::ManifoldPressure {
                    engine: u16::from(engine),
                },
                *units,
            ),
            _ => return Err(unsupported()),
        },
        InstrumentKindSpec::Tachometer { units, .. } => match engine() {
            Some((engine, q)) if q == "rpm" => (
                DialInput::EngineRpm {
                    engine: u16::from(engine),
                },
                *units,
            ),
            _ => return Err(unsupported()),
        },
    };
    Ok(DialChannel {
        input,
        unit: unit(units),
    })
}

/// The pack's scale, or none for an altimeter, whose hands turn.
fn scale_points(kind: &InstrumentKindSpec) -> Vec<ScalePoint> {
    let scale = match kind {
        InstrumentKindSpec::Airspeed { scale, .. }
        | InstrumentKindSpec::VerticalSpeed { scale, .. }
        | InstrumentKindSpec::PressureGauge { scale, .. }
        | InstrumentKindSpec::Tachometer { scale, .. } => scale.as_slice(),
        InstrumentKindSpec::Altimeter { .. } => &[],
    };
    scale
        .iter()
        .map(|p| ScalePoint {
            value: p.value as f32,
            angle_deg: p.angle_deg as f32,
        })
        .collect()
}

/// The graduated span of the face, dial units.
fn span(points: &[ScalePoint]) -> [f32; 2] {
    match (points.first(), points.last()) {
        (Some(first), Some(last)) => [first.value, last.value],
        _ => [0.0, ALTIMETER_TURNS[0]],
    }
}

fn markings(
    spec: &InstrumentSpec,
    template: &AnalogDialSpec<'static>,
) -> (Vec<MarkArc>, Vec<Radial>) {
    let [inner, outer] = house::arc_band(template);
    let [r_inner, r_outer, width] = house::radial_geometry(template);
    let mut arcs = Vec::new();
    let mut radials = Vec::new();
    for marking in &spec.markings {
        match *marking {
            MarkingSpec::Arc { from, to, colour } => arcs.push(MarkArc {
                from: from as f32,
                to: to as f32,
                colour: house::mark_colour(colour),
                inner,
                outer,
            }),
            MarkingSpec::Radial { at, colour } => radials.push(Radial {
                at: at as f32,
                colour: house::mark_colour(colour),
                inner: r_inner,
                outer: r_outer,
                width,
            }),
        }
    }
    (arcs, radials)
}

/// The face's graduations: the pack's, or the template's within the span.
fn ticks(
    face: Option<&DialFaceSpec>,
    template: &AnalogDialSpec<'static>,
    [lo, hi]: [f32; 2],
) -> Vec<TickSet> {
    let (minor, major) = house::tick_geometry(template);
    match face.filter(|face| !face.graduations.is_empty()) {
        Some(face) => face
            .graduations
            .iter()
            .map(|g| TickSet {
                from: g.from as f32,
                to: g.to as f32,
                every: g.every as f32,
                ..if g.major { major } else { minor }
            })
            .collect(),
        None => house::ring(template)
            .map_or(&[][..], |ring| ring.ticks)
            .iter()
            .filter_map(|t| {
                let (from, to) = (t.from.max(lo), t.to.min(hi));
                (from <= to).then_some(TickSet { from, to, ..*t })
            })
            .collect(),
    }
}

fn numerals(
    face: Option<&DialFaceSpec>,
    template: &AnalogDialSpec<'static>,
    [lo, hi]: [f32; 2],
) -> Vec<(f32, String)> {
    match face.filter(|face| !face.numerals.is_empty()) {
        Some(face) => face
            .numerals
            .iter()
            .map(|n| (n.value as f32, n.text.clone()))
            .collect(),
        None => house::ring(template)
            .map_or(&[][..], |ring| ring.numerals)
            .iter()
            .filter(|n| (lo..=hi).contains(&n.value))
            .map(|n| (n.value, n.text.to_owned()))
            .collect(),
    }
}

fn legends(face: Option<&DialFaceSpec>, template: &AnalogDialSpec<'static>) -> Vec<LegendSource> {
    let paint = template.legends.first().map_or(template.face, |l| l.paint);
    match face.filter(|face| !face.legends.is_empty()) {
        Some(face) => face
            .legends
            .iter()
            .map(|l| LegendSource {
                text: l.text.clone(),
                at: l.at.map(|v| v as f32),
                size: l.size as f32,
                paint,
            })
            .collect(),
        None => template
            .legends
            .iter()
            .map(|l| LegendSource {
                text: l.text.to_owned(),
                at: l.at,
                size: l.size,
                paint: l.paint,
            })
            .collect(),
    }
}

fn shape(shape: PointerShapeSpec) -> PointerShape {
    match shape {
        PointerShapeSpec::Lance => PointerShape::Lance,
        PointerShapeSpec::Sword => PointerShape::Sword,
        PointerShapeSpec::Baton => PointerShape::Baton,
        PointerShapeSpec::Triangle => PointerShape::Triangle,
    }
}

/// Paint without its glow, for a face the pack says is not luminous.
fn unlit(paint: Paint, luminous: Option<bool>) -> Paint {
    if luminous == Some(false) {
        Paint::plain(paint.day)
    } else {
        paint
    }
}

/// The pointers in the template's order, lowest on the face first, as
/// Indicate stacks them. The pack names hands the other way round, the long
/// hand first, so the highest pointer is the pack's first.
fn pointers(
    kind: &InstrumentKindSpec,
    face: Option<&DialFaceSpec>,
    template: &AnalogDialSpec<'static>,
) -> Vec<PointerSource> {
    let altimeter = matches!(kind, InstrumentKindSpec::Altimeter { .. });
    let count = template.pointers.len();
    template
        .pointers
        .iter()
        .enumerate()
        .map(|(index, base)| {
            let hand = count.saturating_sub(index + 1);
            let style = face
                .and_then(|face| face.pointers.get(hand))
                .map_or(base.style, |p| PointerStyle {
                    shape: shape(p.shape),
                    length: p.length as f32,
                    width: p.width as f32,
                    tail: p.tail as f32,
                    ..base.style
                });
            let on_failure = match face.and_then(|face| face.on_failure) {
                Some(FailureSpec::Park { angle_deg }) => FailurePose::Park {
                    angle_deg: angle_deg as f32,
                },
                Some(FailureSpec::Hide) => FailurePose::Hide,
                None => base.on_failure,
            };
            let law = match ALTIMETER_TURNS.get(hand) {
                Some(&per_turn) if altimeter => LawSource::Turns { per_turn },
                _ => LawSource::Scale,
            };
            PointerSource {
                law,
                style: PointerStyle {
                    paint: unlit(style.paint, face.and_then(|f| f.luminous)),
                    ..style
                },
                stack_height_mm: base.stack_height_mm,
                on_failure,
            }
        })
        .collect()
}

/// The Kollsman drum, from the template's window and the pack's range.
fn window(
    kollsman: &KollsmanSpec,
    template: &AnalogDialSpec<'static>,
) -> Option<indicate_instrument_analog::WindowSpec<'static>> {
    let base = template.windows.first().copied()?;
    let (value_scale, separator) = match kollsman.units {
        DialUnitSpec::Hectopascals => (1.0, None),
        _ => (100.0, Some((2, "."))),
    };
    Some(indicate_instrument_analog::WindowSpec {
        range: [kollsman.min as f32, kollsman.max as f32],
        value_scale,
        separator,
        ..base
    })
}

impl DialSource {
    /// The dial `spec` describes, checked as Indicate checks it.
    pub fn from_instrument(spec: &InstrumentSpec) -> Result<Self, DialError> {
        let template = house::template(&spec.kind);
        let face = spec.dial.as_ref();
        let case_m = spec.bezel.diameter_m();
        let face_m = face
            .and_then(|face| face.face_diameter_m)
            .unwrap_or(case_m * FACE_SHARE_OF_CASE);
        let points = scale_points(&spec.kind);
        let span = span(&points);
        let (arcs, radials) = markings(spec, template);
        let ring = house::ring(template);
        let luminous = face.and_then(|face| face.luminous);
        let (secondary, input_range, window, ring_law) = match &spec.kind {
            InstrumentKindSpec::Altimeter {
                kollsman, range, ..
            } => (
                Some(DialChannel {
                    input: DialInput::BaroSetting,
                    unit: unit(kollsman.units),
                }),
                Some(range.map(|v| v as f32)),
                window(kollsman, template),
                LawSource::Turns {
                    per_turn: ALTIMETER_TURNS[0],
                },
            ),
            _ => (None, None, None, LawSource::Scale),
        };
        let source = Self {
            case_diameter_mm: (case_m * 1_000.0) as f32,
            face_radius_mm: (face_m * 500.0) as f32,
            face: template.face,
            bezel: template.bezel,
            primary: primary(spec)?,
            secondary,
            input_range,
            reference_deg: face
                .and_then(|face| face.reference_deg)
                .map_or_else(|| house::reference_deg(template), |deg| deg as f32),
            ticks: ticks(face, template, span),
            numerals: numerals(face, template, span),
            points,
            ring_law,
            numeral_radius: ring.map_or(0.66, |r| r.numeral_radius),
            numeral_size: ring.map_or(0.14, |r| r.numeral_size),
            arcs,
            radials,
            marking: unlit(ring.map_or(template.face, |r| r.paint), luminous),
            legends: legends(face, template),
            pointers: pointers(&spec.kind, face, template),
            window,
            off_flag: template.off_flag,
        };
        source.check().map_err(|source| DialError::Spec {
            instrument: spec.id.clone(),
            source,
        })?;
        Ok(source)
    }
}
