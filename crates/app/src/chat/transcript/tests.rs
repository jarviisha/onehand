use super::metrics::{DETAIL_OPEN_H, HAIR_GAP, LINE_H, PART_GAP, STACK_GAP, THUMB_H, THUMB_W};
use super::parts::Object;
use super::parts::RowMark;
use super::strip::activity_identity;
use super::tool::{StepInk, is_error_line, step_end};
use super::*;
use crate::tokens::CONTROL_H;
use onehand_core::chat::activity;

/// Every named step, at the app's own rem size.
fn steps() -> Vec<(&'static str, f32)> {
    vec![
        ("HAIR_GAP", HAIR_GAP.0),
        ("TIGHT_GAP", TIGHT_GAP.0),
        ("STACK_GAP", STACK_GAP.0),
        ("PART_GAP", PART_GAP.0),
        ("BLOCK_GAP", BLOCK_GAP.0),
        ("TURN_GAP", TURN_GAP.0),
        ("TEXT", TEXT.0),
        ("TEXT_SM", TEXT_SM.0),
        ("CONTROL_H", CONTROL_H.0),
        ("LINE_H", LINE_H.0),
        ("THUMB_W", THUMB_W.0),
        ("THUMB_H", THUMB_H.0),
        ("DETAIL_OPEN_H", DETAIL_OPEN_H.0),
    ]
}

/// Nothing in the transcript is sized off the scale.
///
/// The point of a scale is that the *next* value is chosen from it rather
/// than measured by eye, and nothing about a rem constant stops somebody
/// writing `rems(0.7)`. This is what says so out loud — and it fails on the
/// value's name, so the failure names the step that left the ladder rather
/// than printing a number.
#[test]
fn every_step_is_on_the_scale() {
    // Half a step is a step nobody can see, so the ladder skips no rung it
    // does not use and admits no rung between two it does.
    const SCALE: &[f32] = &[
        2., 4., 6., 8., 10., 12., 13., 14., 16., 18., 20., 22., 24., 28., 32., 40., 44., 62., 64.,
        92., 320.,
    ];
    for (name, rems) in steps() {
        let px = rems * 16.;
        assert!(
            SCALE.iter().any(|step| (step - px).abs() < 0.01),
            "{name} is {px}px, which is not a step of the scale"
        );
    }
}

/// What is inside a thing is closer than what surrounds it, at every level.
///
/// This is the one rule the whole arrangement rests on: it is what makes a
/// turn boundary readable without a rule across the column, and the first
/// thing to break when one gap is nudged to fix the look of one block.
#[test]
fn the_gaps_nest_and_so_do_the_corners() {
    let ladder = [
        ("HAIR_GAP", HAIR_GAP.0),
        ("TIGHT_GAP", TIGHT_GAP.0),
        ("STACK_GAP", STACK_GAP.0),
        ("PART_GAP", PART_GAP.0),
        ("BLOCK_GAP", BLOCK_GAP.0),
        ("TURN_GAP", TURN_GAP.0),
    ];
    for pair in ladder.windows(2) {
        let [(inner, a), (outer, b)] = pair else {
            unreachable!()
        };
        assert!(a < b, "{inner} must stay under {outer}");
    }

    // What the agent did reads a step under what it said.
    const { assert!(TEXT_SM.0 < TEXT.0, "TEXT_SM must stay under TEXT") };
}

#[test]
fn every_activity_group_has_its_own_name_and_icon() {
    let groups = [
        activity::ActivityGroup::Explored,
        activity::ActivityGroup::Changed,
        activity::ActivityGroup::Ran,
        activity::ActivityGroup::Verified,
        activity::ActivityGroup::Reasoned,
        activity::ActivityGroup::Other,
    ];
    let identities = groups.map(activity_identity);
    let mut names = identities.iter().map(|(name, _)| *name).collect::<Vec<_>>();
    names.sort_unstable();
    names.dedup();
    // The identity already carries the asset path, which is the fact this
    // test is about: two groups drawing the same SVG is the collision worth
    // catching, whatever the two names in front of it are -- and the six
    // are no longer even drawn from one enum.
    let mut icons = identities
        .iter()
        .map(|(_, icon)| icon.clone())
        .collect::<Vec<_>>();
    icons.sort_unstable();
    icons.dedup();

    assert_eq!(names.len(), groups.len());
    assert_eq!(icons.len(), groups.len());
}

/// **A path is split so the name can lead.** A reader scanning a column of
/// them is looking for the file; the directory above it is only there for
/// the times two names are the same, and at one weight it takes the eye
/// first every time it is long.
#[test]
fn a_row_splits_a_path_and_leaves_a_command_whole() {
    let file = Object::path("crates/app/src/chat/pane.rs");
    assert_eq!(file.dir.as_deref(), Some("crates/app/src/chat/"));
    assert_eq!(file.name.as_ref(), "pane.rs");

    let bare = Object::path("README.md");
    assert_eq!(bare.dir, None);
    assert_eq!(bare.name.as_ref(), "README.md");

    // A command holds slashes and is not a path: cut at the last one it
    // would quote something nobody ran.
    let command = Object::path("cargo test -p onehand --manifest-path ./Cargo.toml");
    assert_eq!(command.dir, None);
    assert!(command.name.contains("cargo test"));
}

/// Output is read for the line that went wrong, so that line is the one
/// the ink follows — not the row it sits in. A count of none in a passing
/// summary is not a failure.
#[test]
fn the_line_that_went_wrong_is_the_one_marked() {
    assert!(is_error_line("error[E0433]: failed to resolve"));
    assert!(is_error_line("  FAILED: 1 test"));
    assert!(is_error_line("panicked at src/lib.rs:4"));
    assert!(is_error_line("test backoff_caps ... FAILED"));
    assert!(is_error_line(
        "thread 'backoff_caps' panicked at 'elapsed 5.2s > 5s'"
    ));
    assert!(is_error_line("test result: FAILED. 11 passed; 1 failed"));
    assert!(is_error_line("error[E0308]: mismatched types"));
    assert!(!is_error_line("test result: ok. 12 passed; 0 failed"));
    assert!(!is_error_line("test backoff_caps ... ok"));
    assert!(!is_error_line("test result: ok. 34 passed"));
    assert!(!is_error_line("   Compiling onehand v0.1.0"));
}

/// The mark a run's row carries reads its ending, not its worst moment.
#[test]
fn a_fixed_failure_is_not_an_alarm() {
    use onehand_core::chat::{Outcome, RunOutcome};
    let mark = |outcome| RowMark::of_run(RunOutcome { outcome, errors: 0 });
    assert!(matches!(mark(Outcome::Clean), RowMark::Done));
    assert!(matches!(mark(Outcome::Recovered), RowMark::Recovered));
    assert!(matches!(mark(Outcome::Failed), RowMark::Failed));
    assert!(matches!(mark(Outcome::Running), RowMark::Running));
}

/// A remark is a line across the column; an error and the failure a turn
/// ended on are cards, ringing while live and quiet once past.
#[test]
fn a_notice_is_a_divider_only_when_it_is_a_remark() {
    use onehand_core::chat::NoticeLevel;
    assert_eq!(notice_shape(NoticeLevel::Info, false), NoticeShape::Divider);
    assert_eq!(
        notice_shape(NoticeLevel::Error, false),
        NoticeShape::Card {
            failed: false,
            past: false
        }
    );
    assert_eq!(
        notice_shape(NoticeLevel::Error, true),
        NoticeShape::Card {
            failed: false,
            past: true
        }
    );
    assert_eq!(
        notice_shape(NoticeLevel::Failed, false),
        NoticeShape::Card {
            failed: true,
            past: false
        }
    );
    assert_eq!(
        notice_shape(NoticeLevel::Failed, true),
        NoticeShape::Card {
            failed: true,
            past: true
        }
    );
    // A stop is a remark; a turn cut short is a card of its own, with no
    // alarm in it.
    assert_eq!(
        notice_shape(NoticeLevel::Stopped, false),
        NoticeShape::Divider
    );
    let cut = onehand_core::chat::CutShort::OutputLimit;
    assert_eq!(
        notice_shape(NoticeLevel::CutShort(cut), false),
        NoticeShape::CutShort { cut, past: false }
    );
}

/// A failed step's code is an alarm while its turn runs and a record after.
#[test]
fn a_failed_step_quiets_once_its_turn_is_over() {
    use onehand_core::acp::ToolStatus;
    assert_eq!(
        step_end(ToolStatus::Failed, Some(2), false),
        Some(("exit 2".to_string(), StepInk::Danger))
    );
    assert_eq!(
        step_end(ToolStatus::Failed, None, false),
        Some(("failed".to_string(), StepInk::Danger))
    );
    assert_eq!(
        step_end(ToolStatus::Failed, Some(2), true),
        Some(("exit 2".to_string(), StepInk::Muted))
    );
    assert_eq!(
        step_end(ToolStatus::Stopped, None, false),
        Some(("stopped".to_string(), StepInk::Muted))
    );
    assert_eq!(step_end(ToolStatus::Completed, None, false), None);
    assert_eq!(step_end(ToolStatus::InProgress, None, false), None);
}

/// What Copy and *Open* hand over for a new file is its own lines; for a
/// changed one, the diff's.
#[test]
fn a_new_file_is_handed_over_as_its_content() {
    use onehand_core::diff::Row;
    let rows = [Row::Added("fn main() {}".into()), Row::Added("".into())];
    assert_eq!(super::tool::rows_text(&rows, true), ["fn main() {}", ""]);
    assert_eq!(super::tool::rows_text(&rows, false), ["+fn main() {}", "+"]);
}

/// The answer and the latest words stand over the content, what was said on
/// the way steps under it, and a subagent's float tells none of them apart.
#[gpui::test]
fn words_take_the_ink_of_what_they_are(cx: &mut gpui::TestAppContext) {
    use onehand_ui::Paint as _;
    cx.update(onehand_ui::init);
    cx.update(|cx| {
        let live = TranscriptItemId::Live(1);
        let palette = cx.palette().clone();
        assert_eq!(super::prose::words_ink(live, false, cx), palette.said);
        assert_eq!(
            super::prose::words_ink(live, true, cx),
            palette.muted_foreground
        );
        for progress in [false, true] {
            let errand = TranscriptItemId::InCard { card: 0, index: 1 };
            let ink = super::prose::words_ink(errand, progress, cx);
            assert_eq!(ink, palette.foreground);
        }
    });
}
