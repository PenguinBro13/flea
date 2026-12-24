//! The LocalSend card's window half: what opens it, what it asks the backend, and what ends it.
use crate::{
    backend::{Backend, Event},
    g2::send_share::join::Pipe,
    state::Shell,
};
use flea::ui_logic_send_share::{
    dialogue::{Phase, SCAN_EVERY},
    localsend::{NO_DEVICES, RUNNING},
    providers::Facts,
};
use gpui::{Context, Entity, KeyDownEvent, Keystroke, TestAppContext, VisualTestContext};

const DEVICE: &str = "Clean Lemon";
const PATH: &str = "/files/report.pdf";

fn key(word: &str) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke::parse(word).unwrap(),
        is_held: false,
        prefer_character_input: false,
    }
}

// A shell whose pane owns a backend, with the LocalSend row switched on as a menu open would.
fn seeded(backend: Backend, cx: &mut Context<Shell>) -> Shell {
    let mut shell = crate::state::tests::shell_with(backend, cx);
    let facts = Facts {
        localsend_command: "/usr/bin/localsend-cli".into(),
        ..Facts::default()
    };
    shell.menu.providers.sides[0].menu_opened(&Pipe(None), &facts, None, &[], 0);
    shell
}

fn open(entity: &Entity<Shell>, cx: &mut VisualTestContext) {
    entity.update_in(cx, |shell, window, cx| {
        shell.localsend_open(0, &[PATH.into()], window, cx);
    });
}

// The next line the backend was asked for that carries `want`, ignoring unrelated traffic.
fn next(lines: &mut impl FnMut() -> Option<String>, want: &str) -> String {
    for _ in 0..24 {
        if let Some(line) = lines() {
            if line.contains(want) {
                return line;
            }
        }
    }
    panic!("no line carrying {want}");
}

// Whether discovery was asked for again, which is the only thing the card itself asks on a timer.
fn asks(lines: &mut impl FnMut() -> Option<String>) -> Option<u64> {
    for _ in 0..24 {
        if let Some(line) = lines() {
            if line.contains(r#""op":"peers""#) {
                return Some(id_of(&line, "id"));
            }
        }
    }
    None
}

fn asked(lines: &mut impl FnMut() -> Option<String>) -> u64 {
    asks(lines).expect("a discovery ask")
}

fn id_of(line: &str, field: &str) -> u64 {
    let head = line
        .split(&format!(r#""{field}":"#))
        .nth(1)
        .unwrap_or_else(|| panic!("no {field} in {line}"));
    head.trim_start_matches('"')
        .split([',', '}'])
        .next()
        .unwrap()
        .trim_matches('"')
        .parse()
        .unwrap()
}

fn feed(cx: &mut VisualTestContext, entity: &Entity<Shell>, line: String) {
    entity.update_in(cx, |shell, window, cx| {
        shell.provider_event(0, &Event::Operations(line), window, cx);
    });
}

// Forgets whatever the card asked for up to now, so a later check sees only what comes after.
fn quiet(lines: &mut impl FnMut() -> Option<String>) {
    for _ in 0..24 {
        if lines().is_none() {
            break;
        }
    }
}

// Lets a breath of the scan cycle pass.
fn breathe(cx: &mut TestAppContext) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(SCAN_EVERY * 2));
    cx.run_until_parked();
}

fn peers(id: u64, found: bool, reason: &str) -> String {
    let list = if found {
        format!(r#"[{{"name":"{DEVICE}","address":"10.0.0.7"}}]"#)
    } else {
        "[]".into()
    };
    format!(r#"{{"t":"localsendpeers","id":{id},"peers":{list},"reason":"{reason}"}}"#)
}

// Open the card, take it to a device list, and start the send; the send's request id comes back.
fn sending(
    lines: &mut impl FnMut() -> Option<String>,
    cx: &mut VisualTestContext,
    entity: &Entity<Shell>,
) -> u64 {
    open(entity, cx);
    feed(cx, entity, peers(asked(lines), true, ""));
    entity.update_in(cx, |shell, window, cx| {
        assert!(shell.localsend_key(&key("enter"), window, cx));
    });
    id_of(&next(lines, r#""op":"send""#), "id")
}

#[gpui::test]
fn the_leaf_opens_one_card_that_holds_the_keyboard_and_asks_once(cx: &mut TestAppContext) {
    let (backend, mut lines) = Backend::test_lines();
    let (entity, cx) = cx.add_window_view(|_, cx| seeded(backend, cx));
    entity.update_in(cx, |shell, window, cx| {
        assert!(!shell.localsend_showing());
        assert!(shell.localsend_layer(window, cx).is_none());
    });
    open(&entity, cx);
    let look = asked(&mut lines);
    entity.update_in(cx, |shell, window, cx| {
        assert!(shell.localsend_showing());
        assert!(shell.modal_card_holds_keyboard(cx), "the card is modal");
        assert!(shell.localsend_layer(window, cx).is_some());
        assert_eq!(shell.menu.providers.localsend.model.phase, Phase::Looking);
    });
    // A look already in flight is not asked for twice, however often the card is nudged.
    entity.update_in(cx, |shell, window, cx| {
        shell.localsend_look(window, cx);
        shell.localsend_look(window, cx);
    });
    assert_ne!(look, 0, "the look was asked by number");
    assert!(
        asks(&mut lines).is_none(),
        "a second look started while the first was still out"
    );
}

#[gpui::test]
fn an_answer_puts_the_devices_on_the_card_and_enter_sends(cx: &mut TestAppContext) {
    let (backend, mut lines) = Backend::test_lines();
    let (entity, cx) = cx.add_window_view(|_, cx| seeded(backend, cx));
    open(&entity, cx);
    feed(cx, &entity, peers(asked(&mut lines), true, ""));
    entity.update_in(cx, |shell, _, _| {
        let card = &shell.menu.providers.localsend.model;
        assert_eq!(card.phase, Phase::Ready);
        assert_eq!(card.peers, vec![DEVICE.to_string()]);
        assert_eq!(
            card.shows,
            vec!["Clean Lemon (10.0.0.7)".to_string()],
            "the row draws the wire's own pairing, name and address"
        );
        assert_eq!(
            card.cursor, 0,
            "the first device is the one Enter would take"
        );
    });
    let request = {
        entity.update_in(cx, |shell, window, cx| {
            assert!(shell.localsend_key(&key("enter"), window, cx));
        });
        next(&mut lines, r#""op":"send""#)
    };
    assert!(
        request.contains(DEVICE),
        "the send named the cursor's device: {request}"
    );
    assert!(
        request.contains("report.pdf"),
        "the send carried the paths: {request}"
    );
    entity.update_in(cx, |shell, _, _| {
        let card = &shell.menu.providers.localsend.model;
        assert_eq!(card.phase, Phase::Sending);
        assert_ne!(
            card.request, 0,
            "the card kept the request to match its verdict"
        );
    });
}

// The three answers discovery can come back with, in the words the backend actually writes: an empty
// LAN is nobody's fault, a held port says which app, and a look that could not run says its own piece.
#[gpui::test]
fn an_empty_lan_and_a_held_port_each_read_neutrally_and_ask_on_enter(cx: &mut TestAppContext) {
    let could_not_start = "LocalSend could not start: no terminal.";
    for (reason, phase, said) in [
        (NO_DEVICES, Phase::Empty, "No devices found"),
        ("", Phase::Empty, "No devices found"),
        (RUNNING, Phase::Refused, "LocalSend is running"),
        (could_not_start, Phase::Refused, could_not_start),
    ] {
        let (backend, mut lines) = Backend::test_lines();
        let (entity, cx) = cx.add_window_view(|_, cx| seeded(backend, cx));
        open(&entity, cx);
        feed(cx, &entity, peers(asked(&mut lines), false, reason));
        entity.update_in(cx, |shell, window, cx| {
            let card = &shell.menu.providers.localsend.model;
            assert_eq!(card.phase, phase);
            assert!(
                !card.phase.urgent(),
                "a wait, an empty LAN and a refusal are news, not a fault"
            );
            assert_eq!(
                card.caption(&shell.locale.catalog),
                said,
                "the line above Scan again"
            );
            shell.localsend_key(&key("enter"), window, cx);
            assert_eq!(
                shell.menu.providers.localsend.model.phase,
                Phase::Looking,
                "Enter asks again rather than sending to nobody"
            );
        });
    }
}

#[gpui::test]
fn escape_while_sending_ends_the_job_the_backend_named(cx: &mut TestAppContext) {
    let (backend, mut lines) = Backend::test_lines();
    let (entity, cx) = cx.add_window_view(|_, cx| seeded(backend, cx));
    let request = sending(&mut lines, cx, &entity);
    feed(
        cx,
        &entity,
        format!(
            r#"{{"t":"roots","id":41,"job":true,"kind":"send","requestId":{request},"paths":[]}}"#
        ),
    );
    entity.update_in(cx, |shell, window, cx| {
        assert_eq!(shell.menu.providers.localsend.model.job, Some(41));
        shell.localsend_key(&key("escape"), window, cx);
    });
    let cancel = next(&mut lines, r#""op":"cancel""#);
    assert!(
        cancel.contains(r#""id":41"#),
        "Escape ended the job: {cancel}"
    );
    entity.update_in(cx, |shell, window, cx| {
        assert!(!shell.localsend_showing(), "leaving took the card down");
        assert!(shell.localsend_layer(window, cx).is_none());
        assert!(!shell.modal_card_holds_keyboard(cx));
    });
}

#[gpui::test]
fn a_verdict_closes_on_success_and_stays_red_on_failure(cx: &mut TestAppContext) {
    for (ok, showing) in [(true, false), (false, true)] {
        let (backend, mut lines) = Backend::test_lines();
        let (entity, cx) = cx.add_window_view(|_, cx| seeded(backend, cx));
        let request = sending(&mut lines, cx, &entity);
        feed(
            cx,
            &entity,
            format!(
                r#"{{"t":"localsendsent","id":{request},"ok":{ok},"reason":"the device declined"}}"#
            ),
        );
        entity.update_in(cx, |shell, window, cx| {
            assert_eq!(shell.localsend_showing(), showing, "ok={ok}");
            assert_eq!(shell.localsend_layer(window, cx).is_some(), showing);
            assert!(!shell.modal_card_holds_keyboard(cx) || showing);
            if showing {
                let card = &shell.menu.providers.localsend.model;
                assert_eq!(card.phase, Phase::Failed);
                assert!(card.phase.urgent(), "a lost transfer is the one red");
                // A failed card sends nothing more on its own, and still leaves on Escape.
                shell.localsend_key(&key("enter"), window, cx);
                assert_eq!(shell.menu.providers.localsend.model.phase, Phase::Failed);
                shell.localsend_key(&key("escape"), window, cx);
                assert!(!shell.localsend_showing());
            }
        });
    }
}

#[gpui::test]
fn the_card_keeps_asking_while_it_stands_and_stops_when_it_leaves(cx: &mut TestAppContext) {
    let (backend, mut lines) = Backend::test_lines();
    let (entity, cx) = cx.add_window_view(|_, cx| seeded(backend, cx));
    open(&entity, cx);
    let first = asked(&mut lines);
    // One `localsend-cli` run holds the port, so a look in flight is never asked twice.
    breathe(cx);
    assert!(
        asks(&mut lines).is_none(),
        "a second look started while the first was still out"
    );
    // The answer frees the port, and the card asks again while it stands.
    feed(cx, &entity, peers(first, false, ""));
    breathe(cx);
    let again = asked(&mut lines);
    assert_ne!(again, first, "the card asked discovery again");
    // Leaving stops it: no wake is left to ask once more.
    quiet(&mut lines);
    entity.update_in(cx, |shell, window, cx| {
        shell.localsend_key(&key("escape"), window, cx);
    });
    breathe(cx);
    assert!(
        asks(&mut lines).is_none(),
        "a closed card still asked for devices"
    );
}

#[gpui::test]
fn a_backend_that_goes_away_takes_the_card_with_it(cx: &mut TestAppContext) {
    let (backend, mut lines) = Backend::test_lines();
    let (entity, cx) = cx.add_window_view(|_, cx| seeded(backend, cx));
    open(&entity, cx);
    asked(&mut lines);
    entity.update_in(cx, |shell, _, cx| {
        assert!(shell.localsend_showing());
        shell.localsend_backend_gone(1, cx);
        assert!(
            shell.localsend_showing(),
            "the other pane's backend is none of ours"
        );
        shell.localsend_backend_gone(0, cx);
        assert!(!shell.localsend_showing());
    });
}
