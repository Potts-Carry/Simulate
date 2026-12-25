//! Fitting running text into a width given in characters: over several lines at word
//! boundaries, or on one line that shows where it was cut.

/// Marks text that goes on. The panel glyph pack has no single ellipsis character.
const CUT_MARK: &str = "...";

/// `text` over as many lines of at most `max_chars` characters as it needs, broken between
/// words. A word longer than a line is broken where the line ends.
#[must_use]
pub fn wrap_words(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let word: Vec<char> = word.chars().collect();
        // Every piece but a word's last fills a line, so no space gets into a broken word.
        for piece in word.chunks(max_chars) {
            let used = line.chars().count();
            if used > 0 && used.saturating_add(1).saturating_add(piece.len()) > max_chars {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.extend(piece);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// `text` on one line of at most `max_chars` characters, marked with an ellipsis when it is
/// longer than that.
#[must_use]
pub fn clip_words(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_owned()
    } else {
        mark_cut(text, max_chars)
    }
}

/// The beginning of `line` with an ellipsis after it, together at most `max_chars`
/// characters. Whole words go where there are several: half an identifier can read as
/// another one.
#[must_use]
pub fn mark_cut(line: &str, max_chars: usize) -> String {
    let room = max_chars.saturating_sub(CUT_MARK.len());
    let mut rest = line.chars();
    let kept: String = rest.by_ref().take(room).collect();
    let whole = match rest.next() {
        Some(next) if !next.is_whitespace() => kept
            .rsplit_once(char::is_whitespace)
            .map_or(kept.as_str(), |(words, _)| words),
        _ => kept.as_str(),
    };
    let marked = format!("{}{CUT_MARK}", whole.trim_end());
    marked.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests;
