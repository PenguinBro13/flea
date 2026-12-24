use super::*;
use crate::i18n::I18n;
use crate::ui_logic_send_share::localsend;

fn english() -> I18n {
    let none = std::path::PathBuf::from("/nonexistent/flea-dialogue");
    I18n::load(crate::i18n::Paths {
        omarchy: none.clone(),
        language_file: none,
        catalogs: Vec::new(),
    })
}

fn open() -> Dialogue {
    let mut card = Dialogue::default();
    assert_eq!(card.open(0, vec!["/home/gm/a.txt".into()]), vec![Effect::Scan]);
    card
}

#[test]
fn opening_asks_once_and_the_first_wait_reads_as_looking() {
    let card = open();
    assert!(card.opened);
    assert_eq!(card.phase, Phase::Looking);
    assert!(!card.phase.urgent());
    assert!(!card.phase.pickable());
}

#[test]
fn an_answer_of_nothing_is_news_rather_than_a_failure() {
    let mut card = open();
    assert!(card.answer(false, true, None, Vec::new()));
    assert_eq!(card.phase, Phase::Empty);
    assert!(!card.phase.urgent(), "an empty LAN is not the person's mistake");
    assert_eq!(card.caption(&english()), "No devices found");
}

#[test]
fn a_box_that_owns_the_port_is_told_neutrally() {
    let mut card = open();
    card.answer(false, true, Some(localsend::RUNNING.to_string()), Vec::new());
    assert_eq!(card.phase, Phase::Refused);
    assert!(!card.phase.urgent());
    assert_eq!(card.caption(&english()), "LocalSend is running");
}

#[test]
fn devices_wear_their_names_and_the_cursor_stops_at_the_ends() {
    let mut card = open();
    card.answer(
        false,
        true,
        None,
        vec![
            ("One".into(), String::new()),
            ("Two".into(), String::new()),
            ("Three".into(), String::new()),
        ],
    );
    assert_eq!(card.phase, Phase::Ready);
    assert!(card.phase.pickable());
    assert!(card.move_cursor(1));
    assert_eq!(card.cursor, 1);
    for _ in 0..6 {
        card.move_cursor(1);
    }
    assert_eq!(card.cursor, 2, "the cursor stops at the last device");
    for _ in 0..6 {
        card.move_cursor(-1);
    }
    assert_eq!(card.cursor, 0, "and at the first");
}

#[test]
fn enter_sends_to_the_cursor_and_holds_the_card_for_the_verdict() {
    let mut card = open();
    card.answer(
        false,
        true,
        None,
        vec![("One".into(), String::new()), ("Two".into(), String::new())],
    );
    card.move_cursor(1);
    assert_eq!(card.confirm(), vec![Effect::Send { peer: "Two".into() }]);
    assert_eq!(card.phase, Phase::Sending);
    // A look that lands while the transfer runs may not move the card off its device.
    assert!(!card.answer(true, true, None, vec![("Other".into(), String::new())]));
    assert_eq!(card.peers, ["One".to_string(), "Two".to_string()]);
    assert_eq!(card.verdict(true, String::new()), vec![Effect::Closed]);
    assert!(!card.opened);
}

#[test]
fn a_failed_transfer_stays_and_reads_in_the_error_ink() {
    let mut card = open();
    card.answer(false, true, None, vec![("One".into(), String::new())]);
    card.confirm();
    assert_eq!(card.verdict(false, "Clean Lemon declined.".into()), Vec::new());
    assert!(card.opened, "the person has to be able to read it");
    assert!(card.phase.urgent());
    assert_eq!(card.caption(&english()), "Clean Lemon declined.");
    // Asking again from the failure puts the card back on the wait.
    assert_eq!(card.scan_again(), vec![Effect::Scan]);
    assert_eq!(card.phase, Phase::Looking);
    assert!(!card.phase.urgent());
}

#[test]
fn escape_leaves_at_every_point_and_ends_only_a_job_it_was_told() {
    for phase in [Phase::Looking, Phase::Empty, Phase::Refused, Phase::Ready] {
        let mut card = open();
        card.phase = phase;
        assert_eq!(card.leave(), vec![Effect::Closed]);
    }
    let mut card = open();
    card.answer(false, true, None, vec![("One".into(), String::new())]);
    card.confirm();
    card.sent(7);
    // Before the roots line names the job there is nothing to end but the card.
    assert_eq!(card.leave(), vec![Effect::Closed]);
    let mut card = open();
    card.answer(false, true, None, vec![("One".into(), String::new())]);
    card.confirm();
    card.sent(7);
    assert!(card.bind_job(7, 41));
    assert!(!card.bind_job(8, 42), "another request's job is none of ours");
    assert_eq!(card.leave(), vec![Effect::Cancel { job: 41 }, Effect::Closed]);
}

#[test]
fn empty_refused_and_waiting_each_answer_enter_their_own_way() {
    // Under a wait there is nothing to ask for, since one look is already flying.
    let mut card = open();
    card.phase = Phase::Looking;
    assert_eq!(card.confirm(), Vec::new());
    for phase in [Phase::Empty, Phase::Refused] {
        let mut card = open();
        card.phase = phase;
        assert_eq!(card.confirm(), vec![Effect::Scan]);
    }
    let mut card = open();
    card.phase = Phase::Sending;
    assert_eq!(card.confirm(), Vec::new(), "a second send may not start beside the first");
}

#[test]
fn a_device_that_went_away_lands_the_cursor_on_the_last_one_left() {
    let mut card = open();
    card.answer(
        false,
        true,
        None,
        vec![("One".into(), String::new()), ("Two".into(), String::new())],
    );
    card.cursor = 1;
    assert!(card.answer(false, true, None, vec![("One".into(), String::new())]));
    assert_eq!(card.cursor, 0);
    // A look that comes back with nobody on the LAN takes the rows with it and says so.
    assert!(card.answer(false, true, None, Vec::new()));
    assert_eq!(card.phase, Phase::Empty);
    assert!(card.peers.is_empty());
}

#[test]
fn a_closed_card_answers_nothing_at_all() {
    let mut card = Dialogue::default();
    assert_eq!(card.leave(), Vec::new());
    assert_eq!(card.scan_again(), Vec::new());
    assert!(!card.answer(true, true, Some(localsend::RUNNING.to_string()), vec![("One".into(), String::new())]));
    assert_eq!(card.confirm(), Vec::new());
}

#[test]
fn a_row_shows_its_address_while_the_send_carries_the_name() {
    let mut card = open();
    assert!(card.answer(
        false,
        true,
        None,
        vec![
            ("Clean Lemon".into(), "192.168.21.23".into()),
            ("Silent".into(), String::new()),
        ]
    ));
    // The CLI's own pairing, and a device the wire gave no address draws as its name alone.
    assert_eq!(card.shows, ["Clean Lemon (192.168.21.23)", "Silent"]);
    assert_eq!(card.peers, ["Clean Lemon", "Silent"]);
    // The send names the device the way the CLI's panel matches it: the bare name, address and all.
    assert_eq!(card.confirm(), vec![Effect::Send { peer: "Clean Lemon".into() }]);
    // An address that changed under the same name is news the row list carries.
    let mut card = open();
    card.answer(false, true, None, vec![("Clean Lemon".into(), "10.0.0.1".into())]);
    assert!(card.answer(false, true, None, vec![("Clean Lemon".into(), "10.0.0.2".into())]));
    assert_eq!(card.shows, ["Clean Lemon (10.0.0.2)"]);
}

#[test]
fn the_caption_says_the_transfer_and_says_nothing_over_a_device_list() {
    let i18n = english();
    let mut card = open();
    card.paths = vec!["/a/one.txt".into(), "/a/two.txt".into()];
    card.answer(false, true, None, vec![("One".into(), String::new())]);
    assert_eq!(card.caption(&i18n), "", "the rows are the message");
    card.confirm();
    assert_eq!(
        card.caption(&i18n),
        "Sending 2 items to One with LocalSend",
        "the same sentence the status line says"
    );
}
