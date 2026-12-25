//! What the name of an approach says: the aid it is flown on, and where it ends.
//!
//! Navigation data writes the name as a code (`"I04L"`, `"R22-X"`, `"VDM-A"`), a chart writes it as
//! a title (`"ILS OR LOC RWY 04L"`). Both read into the same [`ApproachName`], so that they can be
//! compared.

/// Aid an approach is flown on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ApproachAid {
    Ils,
    Localizer,
    BackCourse,
    RnavGps,
    RnavRnp,
    Gps,
    Vor,
    VorDme,
    Ndb,
    NdbDme,
    Lda,
    Sdf,
}

impl ApproachAid {
    const fn from_letter(letter: char) -> Option<Self> {
        Some(match letter {
            'I' => Self::Ils,
            'L' => Self::Localizer,
            'B' => Self::BackCourse,
            'R' => Self::RnavGps,
            'H' => Self::RnavRnp,
            'P' => Self::Gps,
            'V' | 'S' => Self::Vor,
            'D' => Self::VorDme,
            'N' => Self::Ndb,
            'Q' => Self::NdbDme,
            'X' => Self::Lda,
            'U' => Self::Sdf,
            _ => return None,
        })
    }

    /// The aid of an approach to circle, which is coded with three letters.
    fn from_circling_code(code: &str) -> Option<Self> {
        Some(match code {
            "ILS" => Self::Ils,
            "LOC" => Self::Localizer,
            "LBC" => Self::BackCourse,
            "RNV" => Self::RnavGps,
            "GPS" => Self::Gps,
            "VOR" => Self::Vor,
            "VDM" => Self::VorDme,
            "NDB" => Self::Ndb,
            "NDM" => Self::NdbDme,
            "LDA" => Self::Lda,
            "SDF" => Self::Sdf,
            _ => return None,
        })
    }

    fn from_chart_words(words: &str) -> Option<Self> {
        Some(match words {
            "ILS" | "ILS/DME" => Self::Ils,
            "LOC" | "LOC/DME" => Self::Localizer,
            "LOC BC" | "LOC/DME BC" => Self::BackCourse,
            "RNAV (GPS)" => Self::RnavGps,
            "RNAV (RNP)" => Self::RnavRnp,
            "GPS" => Self::Gps,
            "VOR" => Self::Vor,
            "VOR/DME" => Self::VorDme,
            "NDB" => Self::Ndb,
            "NDB/DME" => Self::NdbDme,
            "LDA" | "LDA/DME" => Self::Lda,
            "SDF" => Self::Sdf,
            _ => return None,
        })
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Ils => "ILS",
            Self::Localizer => "LOC",
            Self::BackCourse => "LOC BC",
            Self::RnavGps => "RNAV (GPS)",
            Self::RnavRnp => "RNAV (RNP)",
            Self::Gps => "GPS",
            Self::Vor => "VOR",
            Self::VorDme => "VOR/DME",
            Self::Ndb => "NDB",
            Self::NdbDme => "NDB/DME",
            Self::Lda => "LDA",
            Self::Sdf => "SDF",
        }
    }

    const fn badge(self) -> &'static str {
        match self {
            Self::RnavGps => "RNAV",
            Self::RnavRnp => "RNP",
            Self::NdbDme => "NDB",
            other => other.title(),
        }
    }

    /// The same aid without regard to what a chart and the data name differently: whether DME is
    /// part of the name, and which kind of RNAV it is.
    pub(super) const fn family(self) -> Self {
        match self {
            Self::VorDme => Self::Vor,
            Self::NdbDme => Self::Ndb,
            Self::RnavRnp => Self::RnavGps,
            other => other,
        }
    }
}

/// Where an approach ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ApproachEnd {
    /// At a runway. The letter tells approaches with the same aid to the same runway apart.
    Runway {
        designator: String,
        variant: Option<char>,
    },
    /// Over the airport, to circle to a runway.
    Circling(char),
    /// Along a course to a point in space, for helicopters.
    Course(String),
}

/// Name of an approach, taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ApproachName {
    pub(super) aid: ApproachAid,
    pub(super) end: ApproachEnd,
}

impl ApproachName {
    /// Reads the coded name of the navigation data.
    pub(super) fn from_code(code: &str) -> Option<Self> {
        if let Some((aid, letter)) = code.split_at_checked(3)
            && let Some(aid) = ApproachAid::from_circling_code(aid)
        {
            let letter = letter.strip_prefix('-').unwrap_or(letter);
            let end = ApproachEnd::Circling(only_letter(letter)?);
            return Some(Self { aid, end });
        }
        let mut letters = code.chars();
        let aid = ApproachAid::from_letter(letters.next()?)?;
        let rest = letters.as_str();
        if rest.len() == 3 && rest.bytes().all(|b| b.is_ascii_digit()) {
            let end = ApproachEnd::Course(rest.to_owned());
            return Some(Self { aid, end });
        }
        let (designator, rest) = split_runway(rest)?;
        let variant = if rest.is_empty() {
            None
        } else {
            Some(only_letter(rest.strip_prefix('-').unwrap_or(rest))?)
        };
        let end = ApproachEnd::Runway {
            designator,
            variant,
        };
        Some(Self { aid, end })
    }

    /// Reads the title of a chart, which may name several approaches (`"ILS Z OR LOC Z RWY 06"`,
    /// `"VOR RWY 13L/R"`), in the order of the title.
    pub(super) fn from_chart_title(title: &str) -> Vec<Self> {
        let title = title.trim().to_ascii_uppercase();
        if let Some(rest) = title.strip_prefix("COPTER ") {
            return from_course_title(rest).into_iter().collect();
        }
        // The high altitude charts of the military show other approaches than the data holds.
        if title.starts_with("HI-") {
            return Vec::new();
        }
        if let Some((aids, end)) = title.split_once(" RWY ") {
            let runways = runways_of_title(end.split_whitespace().next().unwrap_or_default());
            return aids_of_title(aids)
                .into_iter()
                .flat_map(|(aid, variant)| {
                    runways.iter().map(move |designator| Self {
                        aid,
                        end: ApproachEnd::Runway {
                            designator: designator.clone(),
                            variant,
                        },
                    })
                })
                .collect();
        }
        let Some((aids, letter)) = title.rsplit_once('-') else {
            return Vec::new();
        };
        let Some(letter) = letter.split_whitespace().next().and_then(only_letter) else {
            return Vec::new();
        };
        aids.split(" OR ")
            .filter_map(|words| ApproachAid::from_chart_words(words.trim()))
            .map(|aid| Self {
                aid,
                end: ApproachEnd::Circling(letter),
            })
            .collect()
    }

    /// The name as a chart titles it (`"RNAV (GPS) X RWY 22"`).
    pub(super) fn title(&self) -> String {
        self.worded(self.aid.title(), " RWY ")
    }

    /// The name in the least room (`"RNAV X 22"`).
    pub(super) fn badge(&self) -> String {
        self.worded(self.aid.badge(), " ")
    }

    fn worded(&self, aid: &str, before_runway: &str) -> String {
        match &self.end {
            ApproachEnd::Runway {
                designator,
                variant: Some(letter),
            } => format!("{aid} {letter}{before_runway}{designator}"),
            ApproachEnd::Runway {
                designator,
                variant: None,
            } => format!("{aid}{before_runway}{designator}"),
            ApproachEnd::Circling(letter) => format!("{aid}-{letter}"),
            ApproachEnd::Course(course) => format!("COPTER {aid} {course}"),
        }
    }

    /// The runway the approach ends at.
    pub(super) fn runway(&self) -> Option<&str> {
        match &self.end {
            ApproachEnd::Runway { designator, .. } => Some(designator),
            ApproachEnd::Circling(_) | ApproachEnd::Course(_) => None,
        }
    }
}

fn from_course_title(title: &str) -> Option<ApproachName> {
    let (aid, course) = title.trim().rsplit_once(' ')?;
    let is_course = course.len() == 3 && course.bytes().all(|b| b.is_ascii_digit());
    is_course.then_some(ApproachName {
        aid: ApproachAid::from_chart_words(aid.trim())?,
        end: ApproachEnd::Course(course.to_owned()),
    })
}

/// The aids before `RWY`, each with the letter of its variant. The letter next to `RWY` is that of
/// the whole title, so an aid that has none of its own takes it.
fn aids_of_title(aids: &str) -> Vec<(ApproachAid, Option<char>)> {
    let named: Vec<(&str, Option<char>)> = aids
        .split(" OR ")
        .map(|part| {
            let part = part.trim();
            part.rsplit_once(' ')
                .and_then(|(words, last)| Some((words.trim(), Some(only_letter(last)?))))
                .unwrap_or((part, None))
        })
        .collect();
    let of_title = named.last().and_then(|(_, variant)| *variant);
    named
        .into_iter()
        .filter_map(|(words, variant)| {
            Some((ApproachAid::from_chart_words(words)?, variant.or(of_title)))
        })
        .collect()
}

/// The runways of `"13L"`, `"13L/R"` or `"13L/13R"`.
fn runways_of_title(text: &str) -> Vec<String> {
    let mut number = String::new();
    let mut runways = Vec::new();
    for part in text.split('/') {
        let side = part.trim_start_matches(|c: char| c.is_ascii_digit());
        let digits = part.strip_suffix(side).unwrap_or_default();
        if !digits.is_empty() {
            number = format!("{digits:0>2}");
        }
        let is_side = side.is_empty() || only_letter(side).is_some_and(is_runway_side);
        if !number.is_empty() && is_side {
            runways.push(format!("{number}{side}"));
        }
    }
    runways
}

/// Splits the runway off the front of `text`.
fn split_runway(text: &str) -> Option<(String, &str)> {
    let digits = text.get(..2)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut rest = text.get(2..)?.chars();
    let after_digits = rest.as_str();
    match rest.next() {
        Some(side) if is_runway_side(side) => Some((format!("{digits}{side}"), rest.as_str())),
        _ => Some((digits.to_owned(), after_digits)),
    }
}

const fn is_runway_side(letter: char) -> bool {
    matches!(letter, 'L' | 'R' | 'C')
}

fn only_letter(text: &str) -> Option<char> {
    let mut letters = text.chars();
    let letter = letters.next().filter(char::is_ascii_uppercase)?;
    letters.next().is_none().then_some(letter)
}

#[cfg(test)]
mod tests;
