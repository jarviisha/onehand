//! What a list cut at its cap says of what it left out, and what a list a
//! filter narrows says of how much it shows.

//!
//! Made here, once, so every list's cap reads one way: a count in numerals
//! agreeing with its noun, *not shown* after it, and a hint after a
//! semicolon. GUI-free, since core writes such a line too.

/// What a list holds, in the singular and the plural.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noun {
    one: &'static str,
    many: &'static str,
}

impl Noun {
    /// The noun `one` for one thing, `many` for any other count.
    pub const fn new(one: &'static str, many: &'static str) -> Self {
        Self { one, many }
    }

    /// `count` of them, told apart by `which`: *100 earlier rows*, *1 new row*.
    pub fn count(self, count: usize, which: &str) -> String {
        format!("{count} {which} {}", self.of(count))
    }

    /// `count` of them: *1 file*, *12 files*.
    pub fn counted(self, count: usize) -> String {
        format!("{count} {}", self.of(count))
    }

    fn of(self, count: usize) -> &'static str {
        match count {
            1 => self.one,
            _ => self.many,
        }
    }
}

/// How many things a cap left out of a list, and where they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    left_out: usize,
    earlier: bool,
    above: bool,
    noun: Option<Noun>,
    hint: Option<String>,
}

impl Cut {
    /// `left_out` things past the list's end; the line stands under it.
    pub fn more(left_out: usize) -> Self {
        Self {
            left_out,
            earlier: false,
            above: false,
            noun: None,
            hint: None,
        }
    }

    /// `left_out` things older than the oldest shown.
    pub fn earlier(left_out: usize) -> Self {
        Self {
            earlier: true,
            ..Self::more(left_out)
        }
    }

    /// The line stands above the list, as it does over a history read
    /// newest last, whose cut is at its start.
    pub fn above(self) -> Self {
        Self {
            above: true,
            ..self
        }
    }

    /// What was left out, named.
    pub fn of(self, noun: Noun) -> Self {
        Self {
            noun: Some(noun),
            ..self
        }
    }

    /// What to do to reach them, said after the count.
    pub fn hint(self, words: impl Into<String>) -> Self {
        Self {
            hint: Some(words.into()),
            ..self
        }
    }

    /// How many were left out.
    pub fn left_out(&self) -> usize {
        self.left_out
    }

    /// Whether the line stands above the list rather than under it.
    pub fn stands_above(&self) -> bool {
        self.above
    }

    /// The line, or nothing when nothing was left out.
    pub fn words(&self) -> Option<String> {
        if self.left_out == 0 {
            return None;
        }
        let side = match self.earlier {
            true => "earlier",
            false => "more",
        };
        let mut said = format!("{} {side}", self.left_out);
        if let Some(noun) = self.noun {
            said.push(' ');
            said.push_str(noun.of(self.left_out));
        }
        said.push_str(" not shown");
        if let Some(hint) = &self.hint {
            said.push_str("; ");
            said.push_str(hint);
        }
        Some(said)
    }
}

/// What a list a filter or a search narrows says of how much it shows, or
/// nothing while it shows them all.
pub fn shown_of(shown: usize, total: usize) -> Option<String> {
    (shown < total).then(|| format!("Showing {shown} of {total}"))
}

#[cfg(test)]
mod tests {
    use super::{shown_of, Cut, Noun};

    #[test]
    fn cut_words_agree_with_their_count() {
        let step = Noun::new("step", "steps");
        let visit = Noun::new("visit", "visits");
        assert_eq!(Cut::more(0).words(), None);
        assert_eq!(Cut::more(3).words().unwrap(), "3 more not shown");
        assert_eq!(
            Cut::more(1).of(step).words().unwrap(),
            "1 more step not shown"
        );
        assert_eq!(
            Cut::more(2).of(step).words().unwrap(),
            "2 more steps not shown"
        );
        assert_eq!(
            Cut::earlier(4).of(visit).words().unwrap(),
            "4 earlier visits not shown"
        );
        assert_eq!(Cut::earlier(5).words().unwrap(), "5 earlier not shown");
        assert_eq!(
            Cut::more(2).hint("narrow the search").words().unwrap(),
            "2 more not shown; narrow the search"
        );
        assert_eq!(step.count(1, "new"), "1 new step");
        assert_eq!(step.count(100, "earlier"), "100 earlier steps");
        assert!(Cut::earlier(1).above().stands_above());
        assert!(!Cut::earlier(1).stands_above() && !Cut::more(1).stands_above());
        assert_eq!(Cut::more(7).left_out(), 7);
        assert_eq!(shown_of(50, 50), None);
        assert_eq!(shown_of(50, 120).unwrap(), "Showing 50 of 120");
    }
}
