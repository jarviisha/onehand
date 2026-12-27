//! Going from prompt to prompt: which one is being read, and being taken to
//! another.

use super::*;

impl Viewport {
    /// The prompts drawn, oldest first.
    pub fn prompts(&self) -> &[PromptPlace] {
        &self.prompts
    }

    /// Which prompt's turn is being read: that of the row held where it
    /// stands, else the last at the conversation's end, else that of the row
    /// the view starts in.
    pub fn prompt_read(&self) -> Option<usize> {
        let last = self.prompts.len().checked_sub(1)?;
        let (state, _) = self.list.as_ref()?;
        let held = self.hold.as_ref().filter(|hold| !hold.reading);
        let top = match held.and_then(|hold| self.run_of(hold.row)) {
            Some(held) => held,
            None if state.is_following_tail() => return Some(last),
            None => state.logical_scroll_top().item_ix,
        };
        if top >= self.plan.len() {
            return Some(last);
        }
        let above = self.plan[..=top].iter().rev();
        let mut read = above.filter_map(|run| self.prompt_at(*run.members.first()?));
        Some(read.next().unwrap_or(0))
    }

    fn prompt_at(&self, at: TranscriptItemId) -> Option<usize> {
        self.prompts.iter().position(|prompt| prompt.at == at)
    }

    /// Put `prompt` at the top of the panel, with empty room under the
    /// conversation where too little stands there, as for one just sent.
    pub fn jump_to(&mut self, prompt: TranscriptItemId) {
        if self.run_of(prompt).is_none() {
            return;
        }
        self.reading = None;
        self.lift = px(0.);
        self.hold = Some(Hold {
            row: prompt,
            at: None,
            pending: true,
            reading: false,
            room: None,
            chosen: true,
            filled: false,
        });
    }

    /// Go to the prompt before the place being read, or the one after it.
    /// Part way down a turn, the one before is that turn's own; past the last
    /// is the latest activity.
    pub fn step_prompt(&mut self, back: bool) {
        let Some(read) = self.prompt_read() else {
            return;
        };
        let to = match back {
            true if self.rests_on(self.prompts[read].at) => read.checked_sub(1),
            true => Some(read),
            false => Some(read + 1),
        };
        match to.map(|to| self.prompts.get(to).map(|prompt| prompt.at)) {
            Some(Some(prompt)) => self.jump_to(prompt),
            Some(None) => self.jump_to_latest(),
            // The first one already.
            None => {}
        }
    }

    /// Whether the view starts right at `prompt`.
    pub fn rests_on(&self, prompt: TranscriptItemId) -> bool {
        let held = |hold: &Hold| !hold.reading && hold.at.is_none() && hold.row == prompt;
        if self.hold.as_ref().is_some_and(held) {
            return true;
        }
        let Some((state, _)) = &self.list else {
            return false;
        };
        let top = state.logical_scroll_top();
        !state.is_following_tail()
            && Some(top.item_ix) == self.run_of(prompt)
            && top.offset_in_item <= AT_REST_SLACK
    }

    /// Whether a jump is yet to be measured, which takes one more frame.
    pub fn landing(&self) -> bool {
        let drawn = |(state, _): &(ListState, usize)| state.viewport_bounds().size.height > px(0.);
        self.list.as_ref().is_some_and(drawn)
            && self.hold.as_ref().is_some_and(|hold| {
                hold.chosen && hold.room.is_none() && !hold.pending && !hold.reading
            })
    }
}
