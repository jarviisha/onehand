use super::*;

const AT: &str = "/p";

fn coming() -> Coming {
    Coming {
        branch: "x".into(),
        commit: "c".into(),
        count: 2,
    }
}

/// Press, and the stop of the pull it began.
fn begun(drive: &mut PullDrive) -> Stop {
    match &drive.press(Path::new(AT))[..] {
        [Effect::Look { stop, .. }, Effect::Wait { .. }] => stop.clone(),
        other => panic!("{other:?}"),
    }
}

fn hear(drive: &mut PullDrive, stop: &Stop, input: Input) -> Vec<Effect> {
    drive.handle(Path::new(AT), stop, input)
}

/// Free, asked, moved, said; the branch is moved only by an effect that holds
/// the checkout anew, as an agent may have begun while `origin` was asked.
#[test]
fn each_step_waits_on_the_one_before() {
    let mut drive = PullDrive::default();
    let stop = begun(&mut drive);
    assert!(hear(&mut drive, &stop, Input::Asked(Ok(Some(coming())))).is_empty());
    let asked = hear(&mut drive, &stop, Input::Free(Ok(())));
    assert!(matches!(&asked[..], [Effect::Ask { .. }]));
    let take = hear(&mut drive, &stop, Input::Asked(Ok(Some(coming()))));
    assert!(matches!(&take[..], [Effect::Take { .. }]));
    let said = hear(&mut drive, &stop, Input::Taken(Ok(())));
    let words = "Pulled 2 commits from origin/x".to_string();
    assert_eq!(said, [Effect::Say(Say::Done(words))]);
    begun(&mut drive);
}

#[test]
fn one_refused_at_any_step_is_said_and_over() {
    for step in 0..3 {
        let mut drive = PullDrive::default();
        let stop = begun(&mut drive);
        let no = || Err("no".to_string());
        if step > 0 {
            let _ = hear(&mut drive, &stop, Input::Free(Ok(())));
        }
        if step > 1 {
            let _ = hear(&mut drive, &stop, Input::Asked(Ok(Some(coming()))));
        }
        let said = match step {
            0 => hear(&mut drive, &stop, Input::Free(no())),
            1 => hear(&mut drive, &stop, Input::Asked(Err("no".into()))),
            _ => hear(&mut drive, &stop, Input::Taken(no())),
        };
        assert_eq!(said, [Effect::Say(Say::Failed("no".into()))], "step {step}");
        assert!(!drive.under_way(Path::new(AT)));
    }
}

/// Stopped, it says nothing more, and what still answers is not taken for the
/// pull begun since.
#[test]
fn a_second_press_stops_it_silently() {
    let mut drive = PullDrive::default();
    let first = begun(&mut drive);
    assert!(drive.stoppable(Path::new(AT)));
    assert!(drive.press(Path::new(AT)).is_empty());
    assert!(first.load(Ordering::SeqCst) && !drive.under_way(Path::new(AT)));
    assert!(hear(&mut drive, &first, Input::Free(Err("busy".into()))).is_empty());
    assert!(hear(&mut drive, &first, Input::Slow).is_empty());
    let second = begun(&mut drive);
    assert!(hear(&mut drive, &first, Input::Free(Ok(()))).is_empty());
    assert!(!hear(&mut drive, &second, Input::Slow).is_empty());
}

/// While the branch is moved nothing stops it, and a press says so.
#[test]
fn a_press_while_it_moves_says_that_it_does() {
    let mut drive = PullDrive::default();
    let stop = begun(&mut drive);
    let _ = hear(&mut drive, &stop, Input::Free(Ok(())));
    let _ = hear(&mut drive, &stop, Input::Asked(Ok(Some(coming()))));
    assert!(!drive.stoppable(Path::new(AT)));
    let said = drive.press(Path::new(AT));
    assert!(matches!(&said[..], [Effect::Say(Say::Going(_))]));
    assert!(!stop.load(Ordering::SeqCst) && drive.under_way(Path::new(AT)));
}
