//! Every way from one screen to another.

use game_core::session::{GUARD_TICKS, TIMEOUT_TICKS};
use game_core::{
    BestTimes, DeathCause, Effect, Event, Game, GameOptions, GameState, Input, Lang, MazeSize,
    Outcome, Screen, Session, Vec2, TILE_SIZE,
};

const FORWARD: Input = Input {
    forward: 1.0,
    strafe: 0.0,
    run: false,
    fire: false,
    pick_up: false,
    throw: false,
    toggle_lantern: false,
};

const EVENTS: [Event; 7] = [
    Event::Enter,
    Event::Space,
    Event::Escape,
    Event::GiveUp,
    Event::Bigger,
    Event::Click,
    Event::FocusLost,
];

fn size(tiles: u32) -> MazeSize {
    MazeSize::new(tiles).unwrap()
}

fn new_game(tiles: MazeSize, countdown: Option<u32>) -> Game {
    Game::with_options(
        42,
        tiles,
        GameOptions {
            countdown_seconds: countdown,
            map_seed: 7,
            sound_seed: 9,
            effects_seed: 9,
            no_biobots: true,
            ..GameOptions::default()
        },
    )
}

fn menu() -> Session {
    Session::new(MazeSize::default(), BestTimes::default())
}

/// A session that has just started a run.
fn playing(countdown: Option<u32>) -> Session {
    let mut session = menu();
    let Some(Effect::StartRun(tiles)) = session.handle(Event::Enter) else {
        panic!("Enter did not start a run");
    };
    session.begin(new_game(tiles, countdown));
    session
}

fn run(session: &mut Session, ticks: u32, input: Input) -> Vec<Effect> {
    (0..ticks).filter_map(|_| session.tick(input)).collect()
}

/// Puts the player in front of the exit door, facing it.
fn walk_to_the_door(session: &mut Session) {
    let game = session.game_mut().unwrap();
    let exit = game.maze.exit();
    let front = game.maze.open_neighbours(exit).next().unwrap();
    let direction = Vec2::new(
        exit.x as f32 - front.x as f32,
        exit.y as f32 - front.y as f32,
    );
    game.player.position = Vec2::new(front.x as f32 + 0.5, front.y as f32 + 0.5) * TILE_SIZE;
    game.previous_position = game.player.position;
    game.player.yaw = direction.y.atan2(direction.x);
}

fn escape(session: &mut Session) -> Vec<Effect> {
    walk_to_the_door(session);
    let mut effects = Vec::new();
    while session.screen() == Screen::Playing {
        effects.extend(session.tick(FORWARD));
    }
    effects
}

fn outcome(session: &Session) -> Outcome {
    match session.screen() {
        Screen::Ending { result, .. } => result.outcome,
        other => panic!("not an ending: {other:?}"),
    }
}

/// Sends every event except those in `but`; none of them may do anything.
fn ignores_all_but(session: &mut Session, but: &[Event]) {
    for event in EVENTS.into_iter().filter(|e| !but.contains(e)) {
        let (screen, tiles) = (session.screen(), session.next_size());
        assert_eq!(session.handle(event), None, "{event:?} on {screen:?}");
        assert_eq!(session.screen(), screen, "{event:?}");
        assert_eq!(session.next_size(), tiles, "{event:?}");
    }
}

#[test]
fn the_game_opens_on_the_menu_with_no_run() {
    let mut session = menu();
    assert_eq!(session.screen(), Screen::Menu);
    assert!(session.game().is_none());
    assert!(run(&mut session, 600, FORWARD).is_empty());
    assert!(session.game().is_none());
    ignores_all_but(&mut session, &[Event::Enter, Event::Escape, Event::Bigger]);
}

#[test]
fn enter_starts_a_run_of_the_chosen_size() {
    let mut session = menu();
    assert_eq!(
        session.handle(Event::Enter),
        Some(Effect::StartRun(size(21)))
    );
    session.begin(new_game(size(21), None));
    assert_eq!(session.screen(), Screen::Playing);
    ignores_all_but(&mut session, &[Event::Escape, Event::FocusLost]);
}

#[test]
fn escape_and_focus_loss_pause_and_enter_resumes_the_same_run() {
    for pause in [Event::Escape, Event::FocusLost] {
        let mut session = playing(None);
        run(&mut session, 90, FORWARD);
        let position = session.game().unwrap().player.position;
        let left = session.game().unwrap().remaining_ticks();
        assert_eq!(session.handle(pause), Some(Effect::Pause));
        assert_eq!(session.screen(), Screen::Menu);
        run(&mut session, 600, FORWARD);
        ignores_all_but(
            &mut session,
            &[Event::Enter, Event::Escape, Event::GiveUp, Event::Bigger],
        );
        assert_eq!(session.handle(Event::Enter), Some(Effect::Resume));
        assert_eq!(session.screen(), Screen::Playing);
        assert_eq!(session.game().unwrap().player.position, position);
        assert_eq!(session.game().unwrap().remaining_ticks(), left);
    }
}

#[test]
fn escape_in_the_menu_quits_with_or_without_a_run() {
    assert_eq!(menu().handle(Event::Escape), Some(Effect::Quit));
    let mut session = playing(None);
    session.handle(Event::Escape);
    assert_eq!(session.handle(Event::Escape), Some(Effect::Quit));
}

#[test]
fn giving_up_a_paused_run_ends_it() {
    let mut session = playing(None);
    run(&mut session, 30, FORWARD);
    session.handle(Event::Escape);
    assert_eq!(session.handle(Event::GiveUp), None);
    assert_eq!(outcome(&session), Outcome::GaveUp);
    assert!(session.message_shown());
    assert_eq!(session.game().unwrap().state(), GameState::GaveUp);
}

#[test]
fn reaching_the_exit_ends_with_an_escape_and_a_later_escape_key_does_not_pause() {
    let mut session = playing(None);
    escape(&mut session);
    assert_eq!(outcome(&session), Outcome::Escaped);
    for event in [Event::Escape, Event::FocusLost] {
        assert_eq!(session.handle(event), None);
        assert_eq!(outcome(&session), Outcome::Escaped);
    }
}

#[test]
fn the_countdown_ends_in_the_break_up_which_cannot_be_paused() {
    let mut session = playing(Some(1));
    run(&mut session, 60, Input::default());
    assert_eq!(outcome(&session), Outcome::Destroyed);
    assert!(!session.message_shown());
    ignores_all_but(&mut session, &[]);
    // Four seconds of break-up, then the message.
    run(&mut session, 239, Input::default());
    assert!(!session.message_shown());
    ignores_all_but(&mut session, &[]);
    run(&mut session, 1, Input::default());
    assert!(session.message_shown());
    ignores_all_but(&mut session, &[]);
}

#[test]
fn keys_in_the_first_second_of_a_message_are_ignored() {
    for event in [Event::Enter, Event::Space, Event::Escape, Event::Click] {
        let mut session = playing(None);
        escape(&mut session);
        run(&mut session, GUARD_TICKS - 1, Input::default());
        assert_eq!(session.handle(event), None);
        run(&mut session, 1, Input::default());
        assert_eq!(session.handle(event), Some(Effect::ShowMenu));
        assert_eq!(session.screen(), Screen::Menu);
        assert!(session.game().is_none());
    }
}

#[test]
fn other_keys_never_leave_a_message_and_escape_never_quits_there() {
    let mut session = playing(None);
    escape(&mut session);
    run(&mut session, GUARD_TICKS, Input::default());
    ignores_all_but(
        &mut session,
        &[Event::Enter, Event::Space, Event::Escape, Event::Click],
    );
    assert_ne!(session.handle(Event::Escape), Some(Effect::Quit));
}

#[test]
fn the_menu_comes_back_by_itself_after_eight_seconds() {
    for countdown in [None, Some(1)] {
        let mut session = playing(countdown);
        if countdown.is_none() {
            escape(&mut session);
        } else {
            run(&mut session, 60 + 240, Input::default());
        }
        assert!(session.message_shown());
        assert!(run(&mut session, TIMEOUT_TICKS - 1, Input::default()).is_empty());
        assert_eq!(session.tick(Input::default()), Some(Effect::ShowMenu));
        assert_eq!(session.screen(), Screen::Menu);
        assert!(session.game().is_none());
    }
}

#[test]
fn a_long_pause_changes_nothing() {
    let start = || {
        let mut session = playing(None);
        session.game_mut().unwrap().press_map();
        session
    };
    let (mut straight, mut paused) = (start(), start());
    run(&mut straight, 300, FORWARD);
    run(&mut paused, 300, FORWARD);
    paused.handle(Event::Escape);
    // Ten minutes of frames in the menu.
    run(&mut paused, 36_000, FORWARD);
    paused.handle(Event::Enter);
    for step in 0..2 {
        let a = straight.game_mut().unwrap();
        let b = paused.game_mut().unwrap();
        assert_eq!(a.remaining_ticks(), b.remaining_ticks(), "step {step}");
        assert_eq!(a.player.position, b.player.position);
        assert_eq!(a.player.view_direction(), b.player.view_direction());
        assert_eq!(a.active_sparks(), b.active_sparks());
        assert_eq!(a.map(), b.map());
        let (mut lamps_a, mut lamps_b) = (Vec::new(), Vec::new());
        a.lamp_states(&mut lamps_a);
        b.lamp_states(&mut lamps_b);
        assert_eq!(lamps_a, lamps_b);
        assert_eq!(a.drain_sounds(), b.drain_sounds());
        run(&mut straight, 600, FORWARD);
        run(&mut paused, 600, FORWARD);
    }
}

#[test]
fn only_b_changes_the_size_and_it_stops_at_the_largest() {
    let mut session = menu();
    session.handle(Event::Bigger);
    session.handle(Event::Bigger);
    assert_eq!(session.next_size(), size(29));
    assert_eq!(
        session.handle(Event::Enter),
        Some(Effect::StartRun(size(29)))
    );

    for (from, to) in [(99, 101), (101, 101), (23, 27), (5, 9)] {
        let mut session = Session::new(size(from), BestTimes::default());
        session.handle(Event::Bigger);
        assert_eq!(session.next_size(), size(to), "from {from}");
    }
}

#[test]
fn every_ending_keeps_the_size() {
    // Escaped, destroyed and given up.
    for ending in 0..3 {
        let mut session = Session::new(size(25), BestTimes::default());
        session.handle(Event::Enter);
        session.begin(new_game(size(25), (ending == 1).then_some(1)));
        match ending {
            0 => {
                escape(&mut session);
            }
            1 => {
                run(&mut session, 300, Input::default());
            }
            _ => {
                session.handle(Event::Escape);
                session.handle(Event::GiveUp);
            }
        }
        run(&mut session, TIMEOUT_TICKS, Input::default());
        assert_eq!(session.next_size(), size(25));
        assert_eq!(
            session.handle(Event::Enter),
            Some(Effect::StartRun(size(25)))
        );
    }
}

#[test]
fn b_does_not_touch_a_paused_run() {
    let mut session = playing(None);
    session.handle(Event::Escape);
    let digest = session.game().unwrap().maze.digest();
    session.handle(Event::Bigger);
    assert_eq!(session.next_size(), size(25));
    assert_eq!(session.game().unwrap().maze.digest(), digest);
    assert_eq!(session.game().unwrap().maze.size(), size(21));
    assert_eq!(session.handle(Event::Enter), Some(Effect::Resume));
}

#[test]
fn a_first_or_faster_escape_is_a_new_best_and_is_saved_once() {
    let mut session = playing(None);
    run(&mut session, 120, Input::default());
    // Time in the menu does not count.
    session.handle(Event::Escape);
    run(&mut session, 6000, Input::default());
    session.handle(Event::Enter);
    assert_eq!(escape(&mut session), [Effect::SaveBestTimes]);
    let Screen::Ending { result, .. } = session.screen() else {
        panic!("no ending");
    };
    assert!(result.new_best);
    let best = session.best().get(size(21)).unwrap();
    assert_eq!(result.best, Some(best));
    assert!((200..300).contains(&best), "{best}");
    assert!((result.run_seconds - f64::from(best) / 100.0).abs() < 0.01);
    assert!(result.remaining_seconds > 0);
    assert!(run(&mut session, TIMEOUT_TICKS, Input::default())
        .iter()
        .all(|e| *e == Effect::ShowMenu));

    // A slower escape saves nothing.
    session.handle(Event::Enter);
    session.begin(new_game(size(21), None));
    run(&mut session, 300, Input::default());
    assert!(escape(&mut session).is_empty());
    let Screen::Ending { result, .. } = session.screen() else {
        panic!("no ending");
    };
    assert!(!result.new_best);
    assert_eq!(result.best, Some(best));
    assert_eq!(session.best().get(size(21)), Some(best));
}

#[test]
fn a_destroyed_or_given_up_run_leaves_the_best_times_alone() {
    let mut session = playing(Some(1));
    assert!(run(&mut session, 300, Input::default()).is_empty());
    assert_eq!(session.best(), &BestTimes::default());

    let mut session = playing(None);
    session.handle(Event::Escape);
    assert_eq!(session.handle(Event::GiveUp), None);
    assert_eq!(session.best(), &BestTimes::default());
}

#[test]
fn the_station_and_the_crosshair_show_only_where_they_should() {
    let mut session = Session::new(MazeSize::default(), BestTimes::default());
    assert!(!session.station_shown() && !session.crosshair_shown());
    session.begin(Game::with_options(
        42,
        MazeSize::default(),
        GameOptions {
            countdown_seconds: Some(1),
            ..GameOptions::default()
        },
    ));
    assert!(session.station_shown() && session.crosshair_shown());
    for _ in 0..60 {
        session.tick(Input::default());
    }
    // The break-up is watched, hand and gun included, without a crosshair.
    assert!(session.station_shown() && !session.crosshair_shown());
    for _ in 0..4 * 60 {
        session.tick(Input::default());
    }
    assert!(session.message_shown());
    assert!(!session.station_shown() && !session.crosshair_shown());
}

/// A run in which the astronaut has just died.
fn died(cause: DeathCause) -> Session {
    let mut session = playing(Some(600));
    run(&mut session, 90, Input::default());
    session.game_mut().unwrap().kill_player(cause);
    session.tick(Input::default());
    assert_eq!(outcome(&session), Outcome::Died { cause });
    session
}

#[test]
fn each_death_plays_out_then_shows_its_message_and_leads_to_the_menu() {
    for cause in [DeathCause::Worm, DeathCause::Blob] {
        let mut session = died(cause);
        assert!(!session.message_shown() && session.station_shown());
        assert!(!session.crosshair_shown());
        // Nothing can be done while it plays.
        ignores_all_but(&mut session, &[]);
        run(&mut session, 148, Input::default());
        assert!(!session.message_shown());
        run(&mut session, 3, Input::default());
        assert!(session.message_shown());
        assert_eq!(session.best(), &BestTimes::default());
        // The first second of the message ignores the keys.
        ignores_all_but(&mut session, &[]);
        run(&mut session, GUARD_TICKS, Input::default());
        session.handle(Event::Escape);
        assert_eq!(session.screen(), Screen::Menu);

        // Left alone, it goes to the menu by itself.
        let mut session = died(cause);
        run(&mut session, 150 + TIMEOUT_TICKS + 5, Input::default());
        assert_eq!(session.screen(), Screen::Menu);
    }
}

#[test]
fn the_lantern_switch_does_nothing_outside_a_run() {
    let press = Input {
        toggle_lantern: true,
        ..Input::default()
    };
    let mut session = playing(None);
    session.handle(Event::Escape);
    run(&mut session, 5, press);
    assert!(session.game().unwrap().player.lantern_on);

    let mut session = died(DeathCause::Worm);
    run(&mut session, 5, press);
    assert!(session.game().unwrap().player.lantern_on);
}

const ALL_EVENTS: [Event; 12] = [
    Event::Enter,
    Event::Space,
    Event::Escape,
    Event::GiveUp,
    Event::Bigger,
    Event::Click,
    Event::FocusLost,
    Event::Help,
    Event::Language,
    Event::NextPage,
    Event::PreviousPage,
    Event::CutsceneEnded,
];

/// A session with a paused run behind the menu.
fn paused() -> Session {
    let mut session = menu();
    session.begin(new_game(MazeSize::default(), None));
    for _ in 0..30 {
        session.tick(FORWARD);
    }
    assert_eq!(session.handle(Event::Escape), Some(Effect::Pause));
    session
}

fn elapsed(session: &Session) -> u64 {
    session.game().unwrap().elapsed_ticks()
}

#[test]
fn sc_003_the_film_ends_with_escape_or_by_itself_and_never_quits() {
    for end in [Event::Escape, Event::CutsceneEnded] {
        let mut session = menu();
        session.start_cutscene();
        assert_eq!(session.screen(), Screen::Cutscene);
        assert!(session.run_held() && !session.station_shown() && !session.crosshair_shown());
        for event in ALL_EVENTS {
            if !matches!(event, Event::Escape | Event::CutsceneEnded) {
                assert_eq!(session.handle(event), None, "{event:?}");
                assert_eq!(session.screen(), Screen::Cutscene, "{event:?}");
            }
        }
        for _ in 0..600 {
            assert_eq!(session.tick(FORWARD), None);
        }
        assert_eq!(session.handle(end), Some(Effect::EndCutscene));
        assert_eq!(session.screen(), Screen::Menu);
        // The film is shown once: its end again does nothing.
        assert_eq!(session.handle(Event::CutsceneEnded), None);
        assert_eq!(session.screen(), Screen::Menu);
    }
}

#[test]
fn the_menu_still_quits_with_escape() {
    assert_eq!(menu().handle(Event::Escape), Some(Effect::Quit));
}

#[test]
fn the_language_switches_in_the_menu_and_the_run_waits() {
    let mut session = paused();
    assert_eq!(session.lang(), Lang::Pt);
    let before = elapsed(&session);
    assert_eq!(session.handle(Event::Language), Some(Effect::SaveSettings));
    assert_eq!(session.lang(), Lang::En);
    for _ in 0..600 {
        session.tick(FORWARD);
    }
    assert_eq!(elapsed(&session), before);
    assert_eq!(session.screen(), Screen::Menu);
    assert_eq!(session.handle(Event::Language), Some(Effect::SaveSettings));
    assert_eq!(session.lang(), Lang::Pt);
}

#[test]
fn the_help_turns_pages_and_comes_back() {
    let mut session = paused();
    let before = elapsed(&session);
    let last = session.help_pages() - 1;
    assert_eq!(session.handle(Event::Help), None);
    assert_eq!(session.screen(), Screen::Help { page: 0 });
    session.handle(Event::PreviousPage);
    assert_eq!(session.screen(), Screen::Help { page: 0 });
    session.handle(Event::NextPage);
    session.handle(Event::Enter);
    assert_eq!(session.screen(), Screen::Help { page: 2 });
    assert_eq!(session.handle(Event::Language), Some(Effect::SaveSettings));
    assert_eq!(session.screen(), Screen::Help { page: 2 });
    assert_eq!(session.lang(), Lang::En);
    for _ in 0..20 {
        session.handle(Event::NextPage);
    }
    assert_eq!(session.screen(), Screen::Help { page: last });
    for event in [
        Event::Space,
        Event::GiveUp,
        Event::Bigger,
        Event::Click,
        Event::FocusLost,
    ] {
        assert_eq!(session.handle(event), None, "{event:?}");
        assert_eq!(session.screen(), Screen::Help { page: last }, "{event:?}");
    }
    for _ in 0..600 {
        session.tick(FORWARD);
    }
    assert_eq!(elapsed(&session), before);
    assert!(session.run_held() && !session.station_shown());
    for back in [Event::Escape, Event::Help] {
        assert_eq!(session.handle(back), None);
        assert_eq!(session.screen(), Screen::Menu);
        session.handle(Event::Help);
        assert_eq!(session.screen(), Screen::Help { page: 0 });
    }
}

#[test]
fn the_language_survives_a_save_and_a_load() {
    let mut session = menu();
    session.handle(Event::Language);
    let saved = game_core::Settings {
        lang: session.lang(),
    }
    .to_text();
    let mut next_start = menu();
    next_start.set_lang(game_core::Settings::parse(&saved).0.lang);
    assert_eq!(next_start.lang(), Lang::En);
}
