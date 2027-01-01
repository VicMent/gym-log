use super::*;
use gym_core::Priority;
use rune::{Env, Runtime};

fn folder(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("gym-app-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn app(name: &str, size: (f32, f32)) -> Runtime<State> {
    let mut rt = Runtime::new(State::open(folder(name)), ui::view, size, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

const TODAY: &str = include_str!("../../core/src/sample-note.txt");
const PHONE_SIZE: (f32, f32) = (390.0, 844.0);
const WIDE: (f32, f32) = (1180.0, 860.0);

fn press(rt: &mut Runtime<State>, key: &str) {
    rt.click(key);
    rt.frame(0.1);
}

fn paste(rt: &mut Runtime<State>, note: &str) {
    rt.state.go(Tab::Log);
    rt.state.draft = TextEdit::new(note);
    rt.state.save_note();
}

fn only(s: &State) -> &Session {
    s.data.sessions.values().next().unwrap()
}

#[test]
fn paste_save_and_answer_the_dips_question() {
    let mut rt = app("paste", (390.0, 2400.0));
    press(&mut rt, "tab-Log");
    rt.state.draft = TextEdit::new(TODAY);
    rt.state.keep_draft();
    press(&mut rt, "save");
    assert_eq!(rt.state.draft.text, "");
    let dips = only(&rt.state).entries.iter().position(|e| e.maybe == Some(2)).unwrap();
    rt.invalidate();
    rt.frame(0.2);
    press(&mut rt, &format!("answer-{dips}-2"));
    assert_eq!((only(&rt.state).entries[dips].count, only(&rt.state).entries[dips].maybe), (2, None));
    // It is all on disk.
    let again = State::open(folder_of("paste"));
    assert_eq!(again.data, rt.state.data);
    assert_eq!(again.draft.text, "");
}

fn folder_of(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gym-app-{}-{name}", std::process::id()))
}

#[test]
fn a_priority_changes_the_plan() {
    let mut rt = app("priority", WIDE);
    assert!(rt.state.plan().1.items.iter().any(|i| i.muscle == Muscle::Chest && i.sets == 5));
    press(&mut rt, "Chest-High");
    assert_eq!(rt.state.data.settings.priority(Muscle::Chest), Priority::High);
    assert!(rt.state.plan().1.items.iter().any(|i| i.muscle == Muscle::Chest && i.sets == 7));
}

#[test]
fn save_stays_above_the_keyboard() {
    let mut rt = app("keyboard", PHONE_SIZE);
    press(&mut rt, "tab-Log");
    // Longer than the box: it must scroll, not push or spill.
    rt.state.draft = TextEdit::new(TODAY.repeat(3));
    rt.invalidate();
    rt.set_safe_area([32.0, 0.0, 24.0, 0.0]);
    rt.set_keyboard_inset(330.0);
    rt.frame(0.2);
    let (_, y) = rt.find("save").expect("save button");
    assert!(y + 27.0 < 844.0 - 330.0, "the keyboard covers Save at {y}");
}

#[test]
fn the_same_note_twice_asks_first() {
    let mut rt = app("twice", PHONE_SIZE);
    paste(&mut rt, "Bench\n80 x 7");
    paste(&mut rt, "Bench\n80 x 7");
    assert_eq!((rt.state.data.sessions.len(), rt.state.twin), (1, true));
    std::thread::sleep(Duration::from_millis(3));
    rt.state.save_note();
    assert_eq!(rt.state.data.sessions.len(), 2);
}

#[test]
fn edit_redate_and_delete() {
    let mut rt = app("edit", PHONE_SIZE);
    paste(&mut rt, "Bench\n80 x 7");
    rt.state.start_edit();
    rt.state.edit = TextEdit::new("Bench\n85 x 7");
    rt.state.edit_date = rt.state.today - Days::new(1);
    rt.state.save_edit();
    assert_eq!((only(&rt.state).entries[0].sets[0].kg, only(&rt.state).date), (85.0, rt.state.today - Days::new(1)));
    rt.state.delete();
    assert!(rt.state.data.live().is_empty() && rt.state.open.is_none());
}

#[test]
fn unknown_exercise_counts_once_picked() {
    let mut rt = app("unknown", (390.0, 1600.0));
    paste(&mut rt, "Zercher thing\n4 sets");
    rt.invalidate();
    rt.frame(0.2);
    press(&mut rt, "pick-0-Quads");
    assert_eq!(planner::session_sets(only(&rt.state), &rt.state.data)[&Muscle::Quads], 4.0);
}

#[test]
fn a_draft_survives_closing() {
    let dir = folder("draft");
    let mut s = State::open(dir.clone());
    s.draft = TextEdit::new("Bench\n80");
    s.keep_draft();
    assert_eq!(State::open(dir).draft.text, "Bench\n80");
}

#[test]
fn damaged_notes_are_said_and_left_alone() {
    let dir = folder("damaged");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("data.json"), "{oops").unwrap();
    let mut rt = Runtime::new(State::open(dir.clone()), ui::view, PHONE_SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    paste(&mut rt, "Bench\n80 x 7");
    assert!(rt.state.problem.is_some());
    assert_eq!(rt.state.draft.text, "Bench\n80 x 7", "what you typed stays");
    assert_eq!(std::fs::read_to_string(dir.join("data.json")).unwrap(), "{oops");
}

/// Every screen draws, at both sizes, empty and full.
#[test]
fn every_screen_draws() {
    for (i, size) in [PHONE_SIZE, WIDE].into_iter().enumerate() {
        let mut rt = app(&format!("draw-{i}"), size);
        for full in [false, true] {
            if full {
                for (days, n) in [(9, "Bench\n80 x 7"), (6, "Bench\n82,5 x 7\nRow\n60 x 8"), (0, TODAY)] {
                    rt.state.date = Some(rt.state.today - Days::new(days));
                    paste(&mut rt, n);
                    std::thread::sleep(Duration::from_millis(3));
                }
            }
            for tab in [Tab::Today, Tab::Log, Tab::Food, Tab::Progress] {
                rt.state.go(tab);
                rt.invalidate();
                rt.frame(0.3);
            }
            rt.state.go(Tab::Today);
            rt.state.settings = true;
            rt.invalidate();
            rt.frame(0.4);
            assert!(rt.find("done").is_some());
        }
    }
}

/// Fills the folder in GYM_EXAMPLE with made-up weeks, to look at the screens.
#[test]
#[ignore = "only for drawing pictures"]
fn example_data() {
    let mut s = State::open(std::env::var_os("GYM_EXAMPLE").expect("GYM_EXAMPLE").into());
    let bench = [(80, 5), (80, 6), (80, 6), (82, 6), (85, 5), (85, 6), (87, 6), (90, 3)];
    for (i, (kg, reps)) in bench.into_iter().enumerate() {
        let at = s.today - Days::new(49 - 7 * i as u64);
        if i < 7 {
            s.date = Some(at);
            s.draft = TextEdit::new(format!("Bench\n60 x 8\n{kg} x {reps}\n{kg} x {}\nLateral raise\n4 sets\nTriceps pushdown\n3 sets", reps - 1));
            s.save_note();
            std::thread::sleep(Duration::from_millis(3));
            s.date = Some(at + Days::new(2));
            s.draft = TextEdit::new(format!("Row\n60 x {}\n60 x 8\nLat pulldown\n3 sets\nCurls\n3 sets", 8 + i % 3));
        } else {
            s.draft = TextEdit::new(TODAY);
        }
        s.save_note();
        std::thread::sleep(Duration::from_millis(3));
    }
    assert_eq!(s.data.sessions.len(), 15);
    s.change(|d| {
        for (m, p) in [(Muscle::Chest, Priority::High), (Muscle::Back, Priority::High), (Muscle::Abs, Priority::High), (Muscle::FrontDelts, Priority::Low), (Muscle::Quads, Priority::Low), (Muscle::HamsGlutes, Priority::Low), (Muscle::Calves, Priority::Low)] {
            d.settings.priority.insert(m, p);
        }
        d.settings.touch();
        d.summaries.insert(s_monday(), "Example text, to show where the weekly summary goes.".into());
    });
}

fn s_monday() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 14).unwrap()
}

#[test]
fn settings_open_from_every_tab_on_the_laptop() {
    let mut rt = app("settings", WIDE);
    press(&mut rt, "tab-Progress");
    press(&mut rt, "settings");
    assert!(rt.find("done").is_some());
}

fn soon(what: &str, f: impl Fn() -> bool) {
    for _ in 0..200 {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("{what} did not happen");
}

fn start_syncing(s: &mut State) {
    let (store, info, visible, nudged) = (s.store.clone().unwrap(), s.info.clone(), s.visible.clone(), s.nudged.take().unwrap());
    std::thread::spawn(move || keep_synced(store, info, Arc::default(), visible, nudged, Arc::new(|| {})));
}

/// Both apps' own background work, against the server's.
#[test]
fn notes_arrive_after_pairing() {
    let server = sync::Server::new(Store::open(folder("pair-server")).unwrap());
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let a = server.clone();
    std::thread::spawn(move || sync::serve(a, l));
    let there = || server.store.lock().unwrap().data().sessions.len();

    let mut p = State::open(folder("pair-phone"));
    p.draft = TextEdit::new("Bench\n80 x 7");
    p.save_note();
    start_syncing(&mut p);
    p.address = TextEdit::new(addr.to_string());
    p.pair_code = TextEdit::new("wrong");
    p.pair();
    soon("the refusal", || p.info.lock().unwrap().sync.contains("isn't right"));
    p.pair_code = TextEdit::new(server.code.lock().unwrap().now.clone());
    p.pair();
    soon("the first sync", || there() == 1);
    p.visible.store(false, Ordering::Relaxed);
    p.draft = TextEdit::new("Row\n60 x 8");
    p.save_note();
    soon("the sync after a change, also when minimised", || there() == 2);

    // The laptop pairs with the code the phone shows.
    let mut lap = State::open(folder("pair-laptop"));
    start_syncing(&mut lap);
    lap.address = TextEdit::new(addr.to_string());
    p.visible.store(true, Ordering::Relaxed);
    let code = server.code.lock().unwrap().now.clone();
    p.change(|d| d.settings.touch());
    soon("the code on the phone", || p.info.lock().unwrap().server.code == code);
    lap.pair_code = TextEdit::new(code);
    lap.pair();
    soon("the phone's notes on the laptop", || lap.store.as_ref().unwrap().lock().unwrap().data().sessions.len() == 2);
}

#[test]
fn settings_ask_for_a_code_or_show_one() {
    let mut rt = app("server-settings", (390.0, 3600.0));
    rt.state.settings = true;
    rt.invalidate();
    rt.frame(0.1);
    assert!(rt.find("pair").is_some() && rt.find("code").is_none());
    (rt.state.shown.synced, rt.state.shown.server.code) = (true, "123456".into());
    rt.invalidate();
    rt.frame(0.2);
    assert!(rt.find("pair").is_none() && rt.find("code").is_some());
}

#[test]
fn steps_from_the_phone_are_understood() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
    assert_eq!(steps(r#"{"steps":{"2026-12-27":8123}}"#), Ok(BTreeMap::from([(day, 8123)])));
    assert_eq!(steps(r#"{"problem":"No"}"#), Err("No".into()));
    assert!(steps("{").is_err());
}

#[test]
fn a_gym_visit_without_a_note_can_get_one() {
    let mut rt = app("visits", (390.0, 3600.0));
    paste(&mut rt, "Bench\n80 x 7");
    let (today, before) = (rt.state.today, rt.state.today - Days::new(1));
    rt.state.change(|d| { d.visits.extend([today, before]); });
    assert_eq!(ui::bare(&rt.state.data, today, 28), [before]);
    rt.state.go(Tab::Today);
    rt.invalidate();
    rt.frame(0.1);
    assert!(rt.find("forgot").is_some());
    press(&mut rt, "tab-Progress");
    press(&mut rt, &format!("visit-{before}"));
    assert_eq!((rt.state.tab, rt.state.date), (Tab::Log, Some(before)));
    press(&mut rt, "tab-Progress");
    press(&mut rt, &format!("visit-{today}"));
    assert!(rt.state.open.is_some());
}

/// One reading, a flat line and gaps must not trip the graphs.
#[test]
fn graphs_draw_with_little_data() {
    let mut rt = app("graphs", (390.0, 3600.0));
    let today = rt.state.today;
    for ago in [400, 3, 0] {
        rt.state.change(|d| { d.own_weight.insert(today - Days::new(ago), (1, 80.0)); d.steps.insert(today - Days::new(ago), 100); });
        rt.state.go(Tab::Progress);
        rt.invalidate();
        rt.frame(0.1);
    }
    press(&mut rt, "steps-27");
    assert_eq!(rt.state.seen, Some(("steps", 27)));
    press(&mut rt, "weight-0");
    assert_eq!(rt.state.seen, Some(("weight", 0)));
}

const TALL: (f32, f32) = (390.0, 3600.0);

fn food_app(name: &str) -> Runtime<State> {
    let mut rt = app(name, TALL);
    press(&mut rt, "tab-Food");
    rt
}

#[test]
fn a_budget_after_filling_in_once() {
    let mut rt = food_app("budget");
    assert!(rt.find("left").is_none());
    press(&mut rt, "about");
    press(&mut rt, "sex-Male");
    (rt.state.age, rt.state.height, rt.state.weight) = (TextEdit::new("28"), TextEdit::new("1,82"), TextEdit::new("84,5"));
    press(&mut rt, "about-save");
    assert!(rt.state.problem.is_some() && rt.state.about, "1,82 isn't centimetres");
    rt.state.height = TextEdit::new("182");
    press(&mut rt, "about-save");
    assert!(rt.find("left").is_some() && rt.state.problem.is_none());
    press(&mut rt, "goal-Cut");
    let burned = |s: &State| gym_core::energy::budget(&s.data, &s.data.diet, s.today).unwrap();
    let easy = burned(&rt.state);
    let (x, y) = rt.find("pace").unwrap();
    // Dragging shows, letting go saves.
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.1);
    rt.pointer_move(x + 170.0, y);
    rt.frame(0.1);
    assert_eq!((rt.state.pace, rt.state.data.diet.pace()), (Some(1.0), 0.5));
    rt.pointer_up(x + 170.0, y);
    rt.frame(0.1);
    assert_eq!((rt.state.pace, rt.state.data.diet.pace()), (None, 1.0));
    assert!(burned(&rt.state).kcal < easy.kcal);
    assert_eq!(State::open(folder_of("budget")).data, rt.state.data);
}

#[test]
fn food_is_logged_repeated_corrected_and_removed() {
    let mut rt = food_app("food");
    rt.state.meal = TextEdit::new("Bar 217 kcal 21 protein");
    press(&mut rt, "save-food");
    let id = rt.state.data.foods.keys().next().unwrap().clone();
    let total = |s: &State| food::days(&s.data, s.today, s.today)[&s.today];
    assert_eq!((total(&rt.state).kcal, total(&rt.state).waiting, rt.state.meal.text.as_str()), (217.0, 0, ""));
    std::thread::sleep(Duration::from_millis(3));
    press(&mut rt, &format!("again-{id}"));
    assert_eq!(total(&rt.state).kcal, 434.0);
    press(&mut rt, &format!("food-{id}"));
    press(&mut rt, "times-2");
    assert_eq!(total(&rt.state).kcal, 651.0);
    rt.state.fix = TextEdit::new("it was a different bar");
    press(&mut rt, "fix-send");
    assert_eq!((total(&rt.state).waiting, total(&rt.state).kcal), (1, 651.0), "the old estimate counts until Claude answers");
    press(&mut rt, "food-delete");
    press(&mut rt, "food-delete-yes");
    assert_eq!((total(&rt.state).kcal, rt.state.food.is_none()), (217.0, true));
    press(&mut rt, "save-food");
    assert_eq!(rt.state.data.foods.len(), 2, "nothing typed, nothing saved");
}

#[test]
fn a_picture_survives_closing_and_goes_with_the_food() {
    let mut png = vec![];
    image::RgbImage::new(900, 600).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let mut rt = food_app("picture");
    rt.state.take(photo::shrink(&png));
    rt.state.meal = TextEdit::new("with butter");
    rt.state.keep_draft();
    let again = State::open(folder_of("picture"));
    assert!(again.photo.is_some() && again.meal.text == "with butter");
    rt.invalidate();
    rt.frame(0.2);
    press(&mut rt, "save-food");
    let f = rt.state.data.foods.values().next().unwrap();
    assert!(f.photo.is_some() && !f.read && rt.state.photo.is_none());
    assert!(State::open(folder_of("picture")).photo.is_none());
    rt.state.take(Err("No camera".into()));
    assert_eq!(rt.state.problem.as_deref(), Some("No camera"));
}

#[test]
fn food_can_go_on_an_earlier_day() {
    let mut rt = food_app("earlier");
    press(&mut rt, "food-date-A day earlier");
    rt.state.meal = TextEdit::new("Soup");
    press(&mut rt, "save-food");
    assert_eq!(rt.state.data.foods.values().next().unwrap().date, rt.state.today - Days::new(1));
}

#[test]
fn save_food_stays_above_the_keyboard_once_scrolled() {
    let mut rt = app("food-keyboard", PHONE_SIZE);
    press(&mut rt, "tab-Food");
    rt.state.meal = TextEdit::new("500 g kwark\n".repeat(60));
    rt.invalidate();
    rt.frame(0.2);
    let (_, meal) = rt.find("meal-box").unwrap();
    let (_, save) = rt.find("save-food").unwrap();
    assert!(save - meal < 330.0, "a long note scrolls in its box");
}

/// Shows the real Claude a picture: `GYM_PICTURE=plate.jpg cargo test -p gym-app real_claude -- --ignored --nocapture`.
#[test]
#[ignore = "uses your Claude login"]
fn real_claude_sees_a_picture() {
    use gym_core::claude;
    let mut data = Data::default();
    let mut f = Food::new("ate all of this", NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(), "t");
    f.photo = Some(photo::shrink(&std::fs::read(std::env::var("GYM_PICTURE").unwrap()).unwrap()).unwrap());
    let id = f.id.clone();
    data.foods.insert(id.clone(), f);
    let (asked, ask) = (data.clone(), gym_core::claude::Ask::Food(vec![id.clone()]));
    let answer = claude::run(&claude::program().unwrap(), &std::env::temp_dir(), &claude::prompt(&data, &ask)).unwrap();
    assert!(claude::apply(&mut data, &asked, &ask, answer));
    println!("{:#?}", data.foods[&id]);
    assert!(data.foods[&id].total().kcal > 0.0 && data.foods[&id].photo.is_none());
}
