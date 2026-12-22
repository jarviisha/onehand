use super::*;
use crate::holds::tests::{project, until};
use crate::shell::rig::{folder, shell};
use gpui::VisualTestContext;
use onehand_core::connector::{PrState, fake};
use onehand_core::issues::work::fixture;
use onehand_core::task::Section;

const URL: &str = "https://forge.test/o/r/pull/8";

/// The forge's answer for [`URL`], as a read of it lands.
fn answered(state: PrState, cx: &mut VisualTestContext) {
    let read = fake::pull(state, URL);
    let input = Input::Answered {
        url: URL.into(),
        read: Ok(Some(read)),
        now: onehand_core::Now::read(),
    };
    cx.update(|_, cx| handle(input, cx));
}

/// Issue 4 of `file` standing on [`URL`], delivered by a session.
fn deliver(file: &Path, asks: bool) {
    let issues = serde_json::json!({"next": 5, "issues": [{
        "number": 4, "title": "Ship it", "open": true,
        "finished": {
            "by": {"kind": "session", "conversation": "s1"},
            "pull": {"number": 8, "url": URL},
            "close_on_merge": asks,
        },
    }]});
    std::fs::write(file, issues.to_string()).unwrap();
}

fn open(file: &Path) -> bool {
    let kept = onehand_core::issues::load_blocking(file).unwrap();
    kept.get(4).unwrap().open()
}

/// Read merged, the pull request a local issue stands on closes it on disk,
/// its result having asked for that.
#[gpui::test]
fn a_merge_closes_the_issue_that_asked(cx: &mut gpui::TestAppContext) {
    let dir = folder("pulls-merged");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, file) = project(90, &dir, None, window, &shell, cx);
    deliver(&file, true);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.open_root(root, window, cx));
        look(cx);
    });
    // The gather lands from a thread of its own, the answer after it.
    until(cx, |cx| {
        answered(PrState::Merged, cx);
        !open(&file)
    });
    let kept = onehand_core::issues::load_blocking(&file).unwrap();
    let last = kept.get(4).unwrap().notes().last().unwrap();
    assert_eq!(last.text, "Closed: pull request #8 merged");
    let _ = std::fs::remove_dir_all(dir);
}

/// A done task is listed under *To review* while its pull request is read
/// open, and offers it there; under *Finished* before the read and after the
/// merge.
#[gpui::test]
fn a_done_task_is_to_review_while_its_pull_request_is_open(cx: &mut gpui::TestAppContext) {
    let dir = folder("pulls-to-review");
    let (_, _, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let task = fixture::done_task("t1", "b", "Forge");
    let (root, url) = (
        task.setup().repo.clone(),
        task.delivered_pull().unwrap().url,
    );
    cx.update(|_, cx| crate::task::add(task, cx));
    let read = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let row = crate::task::rows(std::slice::from_ref(&root), cx).remove(0);
            let acts = crate::tasks_page::task_acts(&row, false);
            let counts = crate::task::needing(std::slice::from_ref(&root), cx);
            (row.section(), acts.len(), counts)
        })
    };
    assert_eq!(read(cx), (Section::Finished, 0, (0, 0)));
    for (state, section, acts, counts) in [
        (PrState::Open, Section::ToReview, 1, (0, 1)),
        (PrState::Merged, Section::Finished, 0, (0, 0)),
    ] {
        let pr = fake::pull(state, &url);
        let input = Input::Answered {
            url: url.clone(),
            read: Ok(Some(pr)),
            now: onehand_core::Now::read(),
        };
        cx.update(|_, cx| handle(input, cx));
        assert_eq!(read(cx), (section, acts, counts), "{state:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// *To review* says there is none only once every pull request was read.
#[test]
fn to_review_says_nothing_only_once_all_was_read() {
    use crate::tasks_page::nothing_to_review as said;
    use onehand_core::issues::pulls::drive::Unsure;
    assert_eq!(said(None), "Nothing to review");
    assert_eq!(said(Some(Unsure::Reading)), "Reading the pull requests…");
    let unread = |n| said(Some(Unsure::Unread(n)));
    assert_eq!(unread(1), "1 pull request could not be read");
    assert_eq!(unread(3), "3 pull requests could not be read");
}

/// *Link* says on the dialog what it cannot read, and keeps it up.
#[gpui::test]
fn a_link_refused_is_said_on_the_dialog(cx: &mut gpui::TestAppContext) {
    let dir = folder("pulls-link");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, file) = project(91, &dir, None, window, &shell, cx);
    deliver(&file, false);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let on = crate::shell::Linked {
                root: root.clone(),
                number: 4,
                title: "Ship it".into(),
                by: Holder::Session {
                    conversation: Some("s1".into()),
                },
                current: Some(PullRef {
                    number: 8,
                    url: URL.into(),
                }),
                closes: true,
                closes_itself: false,
            };
            shell.open_link_pull(on, Vec::new(), window, cx);
            let draft = shell.link_pull_draft().unwrap();
            // Linking again keeps what a merge was to do.
            assert!(draft.closes);
            assert_eq!(draft.typed.value(cx), "8");
            draft.typed.clone().set_value("soon", window, cx);
            shell.commit_link_pull(cx);
            let draft = shell.link_pull_draft().unwrap();
            let refused = Some("Type its number or its address");
            assert_eq!(draft.error.as_deref(), refused);
            // The project is served by no forge, so none is asked.
            draft.typed.clone().set_value("#8", window, cx);
            shell.commit_link_pull(cx);
            shell.cancel_link_pull(cx);
            assert!(shell.link_pull_draft().is_some_and(|d| d.linking));
        })
    });
    until(cx, |cx| {
        cx.update(|_, cx| {
            (shell.read(cx).link_pull_draft()).is_some_and(|d| !d.linking && d.error.is_some())
        })
    });
    let _ = std::fs::remove_dir_all(dir);
}
