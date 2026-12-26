//! Splits pasted text into words, whichever way a facility or a flight strip joins them.

/// Stands for the part of the filed route between its neighbours.
pub(super) const FILED_BETWEEN: &str = "./.";

/// One word in upper case, without the punctuation around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Word {
    pub(super) text: String,
    /// The sentence or the line stops here, so the next word starts something new.
    pub(super) ends_sentence: bool,
}

/// The words of `text`. Plus and minus signs that mark an amended portion are left out, and dotted
/// text such as `KEWR.SBJ.V3.MXE..KDOV` comes apart at its dots.
pub(super) fn words(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    for line in text.lines() {
        for piece in line.split_whitespace() {
            split_punctuation(&piece.to_uppercase(), &mut words);
        }
        end_sentence(&mut words);
    }
    join_airways(words)
}

/// Makes `VICTOR 29` and `Q 75` the one word that Item 15 has for the airway. FAA JO 7110.65 2-5-1
/// has them said this way.
fn join_airways(words: Vec<Word>) -> Vec<Word> {
    let mut joined: Vec<Word> = Vec::with_capacity(words.len());
    for word in words {
        let is_number =
            (1..=3).contains(&word.text.len()) && word.text.bytes().all(|b| b.is_ascii_digit());
        let letter = joined
            .last()
            .filter(|last| is_number && !last.ends_sentence)
            .and_then(|last| match last.text.as_str() {
                "VICTOR" | "V" => Some('V'),
                "TANGO" | "T" => Some('T'),
                "J" => Some('J'),
                "Q" => Some('Q'),
                _ => None,
            });
        if let Some(letter) = letter {
            joined.pop();
            joined.push(Word {
                text: format!("{letter}{}", word.text),
                ..word
            });
        } else {
            joined.push(word);
        }
    }
    joined
}

fn split_punctuation(piece: &str, words: &mut Vec<Word>) {
    let mut start = 0;
    for (at, mark) in piece.char_indices() {
        let is_inside_a_number = mark == ','
            && ends_in_digit(piece.get(start..at))
            && piece
                .get(at.saturating_add(1)..)
                .is_some_and(|after| after.starts_with(|c: char| c.is_ascii_digit()));
        if matches!(mark, ',' | ';' | '(' | ')' | '[' | ']' | '"') && !is_inside_a_number {
            split_dots(piece.get(start..at).unwrap_or_default(), words);
            end_sentence(words);
            start = at.saturating_add(mark.len_utf8());
        }
    }
    split_dots(piece.get(start..).unwrap_or_default(), words);
}

fn ends_in_digit(text: Option<&str>) -> bool {
    text.is_some_and(|before| before.ends_with(|c: char| c.is_ascii_digit()))
}

fn split_dots(piece: &str, words: &mut Vec<Word>) {
    for (order, part) in piece.split(FILED_BETWEEN).enumerate() {
        if order > 0 {
            push(FILED_BETWEEN, words);
        }
        let bare = part.trim_matches(['.', ':', '+', '-', '–', '—']);
        let dotted: Vec<&str> = bare.split('.').filter(|word| !word.is_empty()).collect();
        if dotted.iter().all(|word| has_letter(word)) {
            for word in dotted {
                push(word.trim_matches(['+', '-']), words);
            }
        } else {
            // The sign and the point belong to a number.
            push(part.trim_matches(['.', ':']), words);
        }
        if part.ends_with(['.', ':']) {
            end_sentence(words);
        }
    }
}

pub(super) fn has_letter(word: &str) -> bool {
    word.contains(|c: char| c.is_ascii_alphabetic())
}

fn push(text: &str, words: &mut Vec<Word>) {
    if !text.is_empty() {
        words.push(Word {
            text: text.to_owned(),
            ends_sentence: false,
        });
    }
}

fn end_sentence(words: &mut [Word]) {
    if let Some(last) = words.last_mut() {
        last.ends_sentence = true;
    }
}
