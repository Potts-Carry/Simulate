//! [`DialSource`]: a converted dial in owned storage, lent to Indicate as an
//! [`AnalogDialSpec`] whenever something draws or poses it.

use indicate_instrument_analog::{
    AnalogDialSpec, Channel, DialChannel, DialPose, DialReading, FailurePose, Legend, Lighting,
    MAX_POINTERS, MarkArc, Numeral, OffFlag, Paint, PhysicalBuild, PointerBuild, PointerSpec,
    PointerStyle, Radial, ScaleLaw, ScalePoint, ScaleRing, SpecError, TickSet, WindowSpec,
    physical_build,
};
use indicate_instrument_descriptor::{DesignFrame, PanelDrawError};
use indicate_instrument_scene::{Rgba8, SceneWriter};
use indicate_instrument_state::{EngineSamples, PanelData};

/// How a pointer's angle follows its value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum LawSource {
    /// The pack's scale points about the face's reference mark.
    Scale,
    /// One turn per `per_turn` dial units from the reference mark.
    Turns {
        /// Dial units per revolution.
        per_turn: f32,
    },
}

/// One moving pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PointerSource {
    pub(super) law: LawSource,
    pub(super) style: PointerStyle,
    pub(super) stack_height_mm: f32,
    pub(super) on_failure: FailurePose,
}

/// A printed legend.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LegendSource {
    pub(super) text: String,
    pub(super) at: [f32; 2],
    pub(super) size: f32,
    pub(super) paint: Paint,
}

/// Which paint a face is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FacePaint {
    /// Every paint as printed.
    Printed,
    /// Luminous paint in white and everything else black, drawn under
    /// Indicate's night lighting: where the face glows.
    GlowMask,
}

impl FacePaint {
    fn paint(self, paint: Paint) -> Paint {
        match (self, paint.luminous) {
            (Self::Printed, _) => paint,
            (Self::GlowMask, Some(_)) => Paint::luminous(paint.day, Rgba8::rgb(255, 255, 255)),
            (Self::GlowMask, None) => Paint::luminous(paint.day, Rgba8::rgb(0, 0, 0)),
        }
    }

    fn colour(self, colour: Rgba8) -> Rgba8 {
        match self {
            Self::Printed => colour,
            Self::GlowMask => Rgba8::rgb(0, 0, 0),
        }
    }
}

/// One instrument of a pack as an Indicate dial, holding everything the
/// borrowed [`AnalogDialSpec`] lends.
#[derive(Debug, Clone, PartialEq)]
pub struct DialSource {
    pub(super) case_diameter_mm: f32,
    pub(super) face_radius_mm: f32,
    pub(super) face: Paint,
    pub(super) bezel: Rgba8,
    pub(super) primary: DialChannel,
    pub(super) secondary: Option<DialChannel>,
    pub(super) input_range: Option<[f32; 2]>,
    pub(super) reference_deg: f32,
    pub(super) points: Vec<ScalePoint>,
    pub(super) ring_law: LawSource,
    pub(super) ticks: Vec<TickSet>,
    pub(super) numerals: Vec<(f32, String)>,
    pub(super) numeral_radius: f32,
    pub(super) numeral_size: f32,
    pub(super) arcs: Vec<MarkArc>,
    pub(super) radials: Vec<Radial>,
    pub(super) marking: Paint,
    pub(super) legends: Vec<LegendSource>,
    pub(super) pointers: Vec<PointerSource>,
    pub(super) window: Option<WindowSpec<'static>>,
    pub(super) off_flag: Option<OffFlag<'static>>,
}

/// A pointer that fills unused array slots; nothing reads it.
const FILLER: PointerSpec<'static> = PointerSpec {
    channel: Channel::Primary,
    law: ScaleLaw::Turns {
        reference_deg: 0.0,
        value_per_turn: 1.0,
    },
    pivot: [0.0, 0.0],
    style: PointerStyle {
        shape: indicate_instrument_analog::PointerShape::Lance,
        length: 1.0,
        width: 0.1,
        tail: 0.0,
        hub_radius: 0.0,
        paint: Paint::plain(Rgba8::rgb(0, 0, 0)),
    },
    stack_height_mm: 0.0,
    on_failure: FailurePose::Hide,
};

impl DialSource {
    fn law(&self, law: LawSource) -> ScaleLaw<'_> {
        match law {
            LawSource::Scale => ScaleLaw::Piecewise {
                reference_deg: self.reference_deg,
                points: &self.points,
            },
            LawSource::Turns { per_turn } => ScaleLaw::Turns {
                reference_deg: self.reference_deg,
                value_per_turn: per_turn,
            },
        }
    }

    fn pointer(&self, pointer: &PointerSource, mode: FacePaint) -> PointerSpec<'_> {
        PointerSpec {
            channel: Channel::Primary,
            law: self.law(pointer.law),
            pivot: [0.0, 0.0],
            style: PointerStyle {
                paint: mode.paint(pointer.style.paint),
                ..pointer.style
            },
            stack_height_mm: pointer.stack_height_mm,
            on_failure: pointer.on_failure,
        }
    }

    /// The dial with only its channels and moving parts: all that reading
    /// and posing look at, built without allocating.
    fn with_moving_parts<R>(&self, f: impl FnOnce(&AnalogDialSpec<'_>) -> R) -> R {
        let mut pointers = [FILLER; MAX_POINTERS];
        for (slot, pointer) in pointers.iter_mut().zip(&self.pointers) {
            *slot = self.pointer(pointer, FacePaint::Printed);
        }
        let count = self.pointers.len().min(MAX_POINTERS);
        f(&AnalogDialSpec {
            rings: &[],
            legends: &[],
            pointers: pointers.get(..count).unwrap_or(&[]),
            windows: self.window.as_slice(),
            ..self.frame(FacePaint::Printed)
        })
    }

    /// Everything but the borrowed slices.
    fn frame(&self, mode: FacePaint) -> AnalogDialSpec<'static> {
        AnalogDialSpec {
            case_diameter_mm: self.case_diameter_mm,
            face_radius_mm: self.face_radius_mm,
            face: mode.paint(self.face),
            bezel: mode.colour(self.bezel),
            primary: self.primary,
            secondary: self.secondary,
            input_range: self.input_range,
            rings: &[],
            legends: &[],
            pointers: &[],
            windows: &[],
            off_flag: self.off_flag,
        }
    }

    /// Lends the whole dial, painted as `mode` says, to `f`.
    pub(super) fn with_spec<R>(
        &self,
        mode: FacePaint,
        f: impl FnOnce(&AnalogDialSpec<'_>) -> R,
    ) -> R {
        let numerals: Vec<Numeral<'_>> = self
            .numerals
            .iter()
            .map(|(value, text)| Numeral {
                value: *value,
                text,
            })
            .collect();
        let rings = [ScaleRing {
            center: [0.0, 0.0],
            radius: 1.0,
            law: self.law(self.ring_law),
            ticks: &self.ticks,
            numerals: &numerals,
            numeral_radius: self.numeral_radius,
            numeral_size: self.numeral_size,
            arcs: &self.arcs,
            radials: &self.radials,
            paint: mode.paint(self.marking),
        }];
        let legends: Vec<Legend<'_>> = self
            .legends
            .iter()
            .map(|legend| Legend {
                text: &legend.text,
                at: legend.at,
                size: legend.size,
                paint: mode.paint(legend.paint),
            })
            .collect();
        let pointers: Vec<PointerSpec<'_>> = self
            .pointers
            .iter()
            .map(|p| self.pointer(p, mode))
            .collect();
        let windows: Vec<WindowSpec<'static>> = self
            .window
            .iter()
            .map(|window| WindowSpec {
                paint: mode.paint(window.paint),
                drum: mode.colour(window.drum),
                ..*window
            })
            .collect();
        f(&AnalogDialSpec {
            rings: &rings,
            legends: &legends,
            pointers: &pointers,
            windows: &windows,
            ..self.frame(mode)
        })
    }

    /// Draws the whole dial at `pose` into `scene`, centred in `frame`: the
    /// flat instrument a 2D panel shows, from the same description the 3D
    /// gauge is built from.
    pub fn draw_dial(
        &self,
        pose: &DialPose,
        lighting: Lighting,
        frame: DesignFrame,
        scene: &mut SceneWriter<'_>,
    ) -> Result<(), PanelDrawError> {
        self.with_spec(FacePaint::Printed, |spec| {
            indicate_instrument_analog::draw_dial(spec, pose, lighting, frame, scene)
        })
    }

    /// Checks the dial as Indicate would before drawing it.
    pub fn check(&self) -> Result<(), SpecError> {
        self.with_spec(FacePaint::Printed, |spec| spec.check())
    }

    /// The dial's two values in dial units, read from resolved state and
    /// the engine samples beside it.
    #[must_use]
    pub fn reading(&self, data: &PanelData, engines: &EngineSamples<'_>) -> DialReading {
        self.with_moving_parts(|spec| indicate_instrument_analog::reading(spec, data, engines))
    }

    /// Every pointer angle, drum wheel and the failure flag for `reading`.
    #[must_use]
    pub fn pose(&self, reading: &DialReading) -> DialPose {
        self.with_moving_parts(|spec| indicate_instrument_analog::pose(spec, reading))
    }

    /// What a 3D backend builds the gauge from, in millimetres. Its laws
    /// borrow nothing beyond this source.
    pub fn physical_build(&self) -> Result<PhysicalBuild<'_>, SpecError> {
        let build = self.with_spec(FacePaint::Printed, |spec| {
            physical_build(spec).map(|build| {
                // Everything but the laws is plain data; the laws are re-lent
                // from `self` below, since the spec's borrows end here.
                let pointers = build.pointers.map(|slot| {
                    slot.map(|p| {
                        (
                            p.outline_mm,
                            p.pivot_mm,
                            p.hub_radius_mm,
                            p.stack_height_mm,
                            p.paint,
                            p.channel,
                        )
                    })
                });
                (
                    build.case_diameter_mm,
                    build.face_radius_mm,
                    build.face_layers,
                    pointers,
                    build.windows,
                )
            })
        })?;
        let (case_diameter_mm, face_radius_mm, face_layers, pointers, windows) = build;
        let mut out = [None; MAX_POINTERS];
        for ((slot, built), source) in out.iter_mut().zip(pointers).zip(&self.pointers) {
            *slot = built.map(
                |(outline_mm, pivot_mm, hub_radius_mm, stack_height_mm, paint, channel)| {
                    PointerBuild {
                        outline_mm,
                        pivot_mm,
                        hub_radius_mm,
                        stack_height_mm,
                        paint,
                        channel,
                        law: self.law(source.law),
                    }
                },
            );
        }
        Ok(PhysicalBuild {
            case_diameter_mm,
            face_radius_mm,
            face_layers,
            pointers: out,
            windows,
        })
    }

    /// Outside diameter of the case, millimetres.
    #[must_use]
    pub const fn case_diameter_mm(&self) -> f32 {
        self.case_diameter_mm
    }

    /// Radius of the visible face, millimetres.
    #[must_use]
    pub const fn face_radius_mm(&self) -> f32 {
        self.face_radius_mm
    }

    /// The glow of the dial's luminous paint, if any of it is.
    #[must_use]
    pub fn glow(&self) -> Option<Rgba8> {
        self.marking
            .luminous
            .or_else(|| self.pointers.iter().find_map(|p| p.style.paint.luminous))
    }
}
