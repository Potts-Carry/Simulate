use crate::{Report, Verdict};
impl Report {
    /// Produce a portable Markdown copy including integrity and evidence ranges.
    #[must_use]
    pub fn markdown(&self) -> String {
        let mut out = format!(
            "# Flight report · {} of {} settled\n\n",
            self.settled,
            self.entries.len()
        );
        for (i, f) in self.flights.iter().enumerate() {
            out.push_str(&format!(
                "Flight {} · {} · {} rows {}\n\n",
                i + 1,
                if f.excluded {
                    "excluded"
                } else if f.cut {
                    "cut"
                } else {
                    "read"
                },
                f.rows,
                f.issues.join(", ")
            ));
            if f.cut {
                out.push_str(&f.used_through_ms.map_or_else(
                    || "No verified evidence\n\n".into(),
                    |ms| format!("Evidence used through {ms} ms\n\n"),
                ));
            }
            for gap in &f.gaps {
                out.push_str(&format!(
                    "- Gap {} ms to {} · {} · {} rows lost\n",
                    gap.from_ms,
                    gap.to_ms
                        .map_or_else(|| "open".into(), |t| format!("{t} ms")),
                    gap.reason,
                    gap.dropped
                ));
            }
        }
        for e in &self.entries {
            let t = &e.test;
            out.push_str(&format!(
                "\n## {} · {}\n\n{}\n\n{} · {} {}. {}\n\nFor review · {}\n\n",
                t.id, t.question, e.summary, t.location, t.needs, t.unit, t.rule, t.unlocks
            ));
            out.push_str(&format!("{}\n\n", t.how));
            if !e.progress.is_empty() && e.summary != e.progress {
                out.push_str(&format!("{}\n\n", e.progress));
            }
            match &e.verdict {
                Verdict::Settled { uncertainty, .. } => {
                    out.push_str(&format!("Settled (uncertainty {uncertainty})\n\n"));
                }
                Verdict::Contradicted { why } => out.push_str(&format!("{why}\n\n")),
                Verdict::NotEnoughData { have, need } => {
                    out.push_str(&format!("Have {have}, need {need}\n\n"));
                }
                Verdict::Seen | Verdict::NotSeen => {}
            }
            for fact in &e.observations {
                out.push_str(&format!("- {fact}\n"));
            }
            for r in &e.evidence {
                out.push_str(&format!(
                    "- Flight {} · {}–{} ms {}\n",
                    r.flight,
                    r.from_ms,
                    r.to_ms,
                    r.position_source.unwrap_or_default()
                ));
            }
        }
        out
    }
}
