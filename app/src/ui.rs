//! Every screen. Under 1100 points wide it's the phone layout.
mod body;
mod food;

#[cfg(test)]
pub use body::bare;
use crate::art::Pose;
use crate::{LOOKING, PHONE, State, Tab};
use chrono::{Days, NaiveDate};
use gym_core::claude;
use gym_core::planner::{self, Day, Plan};
use gym_core::{Data, Muscle, Priority, Session, Split, energy, exercises, progress};
use rune::tok::TextStyle;
use rune::{Color, Cx, El, ImageFilter, LineCap, ScrollSpec, Shape, TextEdit, col, el, row, text, text_input};

pub const FONTS: &[&[u8]] = &[include_bytes!("../assets/Barlow-Regular.ttf"), include_bytes!("../assets/Barlow-SemiBold.ttf"), include_bytes!("../assets/BarlowCondensed-Bold.ttf")];

const NIGHT: u32 = 0x101126;
const WALL: u32 = 0x191A37;
const CARD: u32 = 0x24244A;
const LINE: u32 = 0x3B3870;
const FLOOR: u32 = 0x464079;
const EDGE: u32 = 0x655B99;
const INK: u32 = 0xF1ECFF;
const SOFT: u32 = 0xB9AEDB;
const DONE: u32 = 0x6696FC;
const PLANNED: u32 = 0xD18C28;
const AMBER: u32 = 0xFFB852;

const BODY: TextStyle = TextStyle::new(16.0, 400.0).lh(23.0);
const STRONG: TextStyle = TextStyle::new(16.0, 600.0);
const SMALL: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
const TITLE: TextStyle = TextStyle::new(20.0, 600.0).lh(26.0);
const MUSCLE: TextStyle = TextStyle::new(19.0, 600.0);

fn c(rgb: u32) -> Color {
    Color::srgb(rgb)
}

fn condensed(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0).family(rune::tok::Family::Named("Barlow Condensed"))
}

fn say(s: impl Into<String>) -> El {
    text(s.into()).font(BODY).color(c(INK)).wrap().w_full()
}

fn soft(s: impl Into<String>) -> El {
    text(s.into()).font(SMALL).color(c(SOFT)).wrap().w_full()
}

fn title(s: impl Into<String>) -> El {
    text(s.into()).font(TITLE).color(c(INK)).wrap()
}

fn rule() -> El {
    el().w_full().h(1.0).fill(c(LINE))
}

fn sets(n: u32) -> String {
    if n == 1 { "1 set".into() } else { format!("{n} sets") }
}

fn are(m: Muscle) -> &'static str {
    if m.name().ends_with('s') && m != Muscle::Triceps && m != Muscle::Biceps { "are" } else { "is" }
}

fn day_name(d: NaiveDate, today: NaiveDate) -> String {
    match (today - d).num_days() {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => d.format("%A %-d %B").to_string(),
    }
}

fn pressable(key: impl Into<String>, label: impl Into<String>) -> El {
    row().key(key.into()).role("button").label(label).focusable(true).center_y().focus_ring(2.0, 2.0, c(AMBER))
}

fn button(key: impl Into<String>, label: &str) -> El {
    pressable(key, label).justify_center().h(46.0).px(18.0).radius(10.0).fill(c(CARD)).hover_fill(c(FLOOR)).press_scale(0.97)
        .child(text(label.to_string()).font(STRONG).color(c(INK)))
}

fn go(key: impl Into<String>, label: &str) -> El {
    pressable(key, label).justify_center().h(54.0).px(22.0).radius(12.0).fill(c(AMBER)).hover_fill(c(0xFFC874)).press_scale(0.97)
        .child(text(label.to_string()).font(TextStyle::new(18.0, 600.0)).color(c(NIGHT)))
}

fn chip(key: impl Into<String>, label: &str, on: bool) -> El {
    pressable(key, label).a11y_selected(on).h(40.0).px(14.0).radius(9.0).fill(c(if on { INK } else { WALL })).border(1.5, c(if on { INK } else { FLOOR }))
        .child(text(label.to_string()).font(if on { STRONG } else { BODY }).color(c(if on { NIGHT } else { INK })))
}

fn chips() -> El {
    row().w_full().gap(8.0).flex_wrap()
}

/// A set is a plate on the bar: blue is done, amber is planned, an outline is still to go.
fn plates(done: f64, planned: u32, goal: u32) -> El {
    let whole = done.floor() as u32;
    let half = done.fract() > 0.0;
    let open = (goal as f64 - done - planned as f64).floor().max(0.0) as u32;
    let n = whole + half as u32 + planned + open;
    // Up to 14 fit at full size on the narrowest phone; more get thinner.
    let w = 9.0 * (14.0 / n.max(1) as f32).min(1.0);
    let mut bar = row().w_full().h(22.0).center_y().gap(if n > 20 { 1.0 } else { 2.0 }).pl(8.0)
        .label(format!("{done} sets done, {planned} planned, {goal} is the goal"))
        .child(el().absolute(0.0, 9.0).w_full().h(4.0).fill(c(FLOOR)));
    let plate = |w: f32, fill: u32| el().size(w, 22.0).radius(2.0).fill(c(fill));
    for _ in 0..whole {
        bar = bar.child(plate(w, DONE));
    }
    if half {
        bar = bar.child(plate(w * 0.55, DONE));
    }
    for _ in 0..planned {
        bar = bar.child(plate(w, PLANNED));
    }
    for _ in 0..open {
        bar = bar.child(plate(w, WALL).border(1.5, c(FLOOR)));
    }
    bar
}

fn key_dot(name: &str, fill: u32) -> El {
    let dot = el().size(9.0, 16.0).radius(2.0).fill(c(fill));
    row().gap(7.0).center_y().child(if fill == WALL { dot.border(1.5, c(EDGE)) } else { dot }).child(text(name.to_string()).font(SMALL).color(c(SOFT)))
}

fn icon(s: &State, i: usize) -> El {
    el().size(24.0, 24.0).pixels(s.art.icon(i)).image_filter(ImageFilter::Nearest).a11y_hidden()
}

/// Clawd stands on the gym floor: his feet are on line 60 of 64.
fn clawd(s: &State, pose: Pose, scale: f32) -> El {
    s.pose.set(Some(pose));
    s.art.pose(pose, if s.still.get() { 0 } else { s.frame });
    let what = match pose {
        Pose::Press => "Clawd pressing a barbell",
        Pose::Squat => "Clawd squatting",
        Pose::Deadlift => "Clawd doing deadlifts",
        Pose::Bench => "Clawd bench pressing",
        Pose::Pullup => "Clawd doing pull-ups",
        Pose::Treadmill => "Clawd running on a treadmill",
        Pose::Rest => "Clawd asleep with a water bottle",
        Pose::Record => "Clawd holding a trophy",
    };
    el().size(80.0 * scale, 64.0 * scale).pixels(&s.art.picture).image_filter(ImageFilter::Nearest).role("img").label(what)
}

fn floor() -> El {
    col().w_full().h(39.0).child(el().w_full().h(3.0).fill(c(EDGE))).child(el().w_full().h(36.0).fill(c(FLOOR)))
}

fn stage(s: &State, pose: Pose, top: f32) -> El {
    let h = top + 192.0 + 20.0;
    el().w_full().h(h).fill(c(NIGHT))
        .child(floor().absolute(0.0, h - 39.0))
        .child(row().absolute(0.0, top).w_full().justify_center().child(clawd(s, pose, 3.0)))
}

fn pose(day: Option<Day>) -> Pose {
    match day {
        None => Pose::Rest,
        Some(Day::Push) => Pose::Bench,
        Some(Day::Upper) => Pose::Press,
        Some(Day::Pull) => Pose::Pullup,
        Some(Day::Legs) => Pose::Squat,
        Some(Day::Lower | Day::Full) => Pose::Deadlift,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.pose.set(None);
    s.still.set(cx.is_reduced_motion());
    let wide = cx.window_width() >= 1100.0;
    let [top, right, bottom, left] = cx.safe_area();
    let keyboard = cx.keyboard_inset();
    let page = match s.tab {
        Tab::Today if s.settings => scroll("settings", settings(s, wide), wide),
        Tab::Today if wide => today_wide(s),
        Tab::Today => today(s, top),
        Tab::Log if wide => log_wide(s),
        Tab::Log => scroll("log", if s.open.is_some() { detail(s) } else { log(s) }, false),
        Tab::Food => scroll("food", food::page(s, wide), wide),
        Tab::Progress => scroll("progress", progress_page(s, wide), wide),
    };
    let edge = if s.tab == Tab::Today && !s.settings && !wide { 0.0 } else { top };
    let mut app = col().w_full().h_full().fill(c(WALL)).pr(right).pl(left);
    if wide {
        app = app.child(bar(s, top));
    } else {
        app = app.child(el().w_full().h(edge).fill(c(WALL)));
    }
    if let Some(p) = &s.problem {
        app = app.child(row().w_full().padding(14.0).fill(c(CARD)).role("alert").child(say(p.clone())));
    }
    app = app.child(page.w_full().grow(1.0).min_h(0.0));
    if wide {
        app
    } else if keyboard > 0.0 {
        app.pb(keyboard)
    } else {
        app.child(tabs(s, bottom))
    }
}

fn scroll(key: &str, page: El, wide: bool) -> El {
    let side = if wide { 24.0 } else { 20.0 };
    col().key(key.to_string()).w_full().child(page.w_full().px(side).pt(22.0).pb(28.0)).scroll(ScrollSpec::default())
}

const TABS: [(Tab, &str); 4] = [(Tab::Today, "Today"), (Tab::Log, "Log"), (Tab::Food, "Food"), (Tab::Progress, "Progress")];

fn tabs(s: &State, bottom: f32) -> El {
    let mut r = row().w_full().fill(c(NIGHT)).pt(8.0).pb(bottom.max(10.0));
    for (i, (tab, name)) in TABS.into_iter().enumerate() {
        let on = s.tab == tab;
        r = r.child(col().key(format!("tab-{name}")).role("tab").label(name).a11y_selected(on).focusable(true).grow(1.0).min_h(50.0).center().gap(4.0).on_press(move |s: &mut State| s.go(tab))
            .child(icon(s, i).opacity(if on { 1.0 } else { 0.6 }))
            .child(text(name).font(TextStyle::new(13.0, if on { 600.0 } else { 400.0 })).color(c(if on { INK } else { SOFT }))));
    }
    r
}

fn bar(s: &State, top: f32) -> El {
    let mut r = row().w_full().fill(c(NIGHT)).pt(top + 8.0).pb(8.0).px(16.0).gap(8.0).center_y();
    for (i, (tab, name)) in TABS.into_iter().enumerate() {
        let on = s.tab == tab;
        r = r.child(pressable(format!("tab-{name}"), name).role("tab").a11y_selected(on).gap(8.0).h(40.0).px(10.0).radius(8.0).hover_fill(c(CARD)).on_press(move |s: &mut State| s.go(tab))
            .child(icon(s, i).opacity(if on { 1.0 } else { 0.6 }))
            .child(text(name).font(if on { STRONG } else { BODY }).color(c(if on { INK } else { SOFT }))));
    }
    r.child(el().grow(1.0)).child(status(s).max_w(520.0)).child(open_settings())
}

fn status(s: &State) -> El {
    let mut what = s.shown.sync.clone();
    if !s.paired() && s.shown.sync == LOOKING {
        what = "Not paired with the server yet".into();
    }
    if let Some(claude) = &s.shown.server.claude {
        what = format!("{claude}. {what}");
    }
    text(what).font(SMALL).color(c(SOFT)).truncate()
}

fn open_settings() -> El {
    button("settings", "Settings").h(40.0).on_press(|s: &mut State| { let open = s.settings; s.go(Tab::Today); s.settings = !open; })
}

fn lead(s: &State, tomorrow: bool, p: &Plan) -> String {
    if p.day.is_none() {
        return if Muscle::ALL.iter().all(|m| s.data.settings.goal(*m) == 0) {
            "Every muscle is set to Off. Turn one on in Settings.".into()
        } else {
            format!("{}: everything is either recovering or has its sets for the week.", if tomorrow { "Tomorrow" } else { "Today" })
        };
    }
    let mut out = format!("{}, {}.", if tomorrow { "Tomorrow" } else { "Today" }, sets(p.total()));
    if let Some(i) = p.items.iter().find(|i| i.catch_up) {
        out += &format!(" {} {} furthest behind, so {} of those are catch-up.", i.muscle.name(), are(i.muscle), i.sets);
    }
    if !p.resting.is_empty() {
        let names: Vec<String> = p.resting.iter().enumerate().map(|(i, m)| if i == 0 { m.name().into() } else { m.name().to_lowercase() }).collect();
        out += &format!(" Still recovering: {}.", names.join(", ").to_lowercase());
    }
    out
}

fn today(s: &State, top: f32) -> El {
    let (tomorrow, p) = s.plan();
    let mut body = col().w_full().px(20.0).pt(20.0).pb(24.0)
        .child(row().w_full().center_y().child(text(p.day.map_or("Rest day", Day::name)).key("day").font(condensed(52.0)).color(c(INK)).grow(1.0)).child(open_settings()))
        .child(say(lead(s, tomorrow, &p)).color(c(SOFT)).mt(6.0).mb(14.0));
    if s.data.live().is_empty() {
        body = body.child(soft("This is a first guess. Paste a note after the gym and it adapts to what you did.").mb(14.0));
    }
    body = body.children(forgot(s));
    for i in &p.items {
        let note = match (i.catch_up, i.from_help) {
            (true, _) => "catch-up, furthest behind".into(),
            (_, n) if n > 0 => format!("plus about {n} from your {} work", planner::helper(i.muscle).map_or("other".into(), |m| m.name().to_lowercase())),
            _ => format!("{} of {} done in the last 7 days", done(s, i.muscle), s.data.settings.goal(i.muscle)),
        };
        let m = i.muscle;
        body = body.child(rule()).child(
            pressable(format!("move-{}", m.name()), format!("{}, {}. Exercise ideas", m.name(), sets(i.sets))).expanded(s.muscle == Some(m)).w_full().min_h(62.0).py(10.0).gap(12.0)
                .on_press(move |s: &mut State| s.muscle = if s.muscle == Some(m) { None } else { Some(m) })
                .child(col().grow(1.0).gap(2.0).child(text(m.name()).font(MUSCLE).color(c(INK))).child(soft(note)))
                .child(text(i.sets.to_string()).font(condensed(32.0)).color(c(INK))),
        );
        if s.muscle == Some(m) {
            body = body.child(ideas(s, m));
        }
    }
    body = unknown(s, &p, body);
    body = if p.day.is_none() {
        body.child(go("anyway", "Train anyway").w_full().on_press(|s: &mut State| s.anyway = true))
    } else {
        body.child(go("log-this", "Log this session").w_full().mt(16.0).on_press(|s: &mut State| s.go(Tab::Log)))
    };
    body = body.children(food::glance(s).map(|g| g.mt(14.0))).child(row().w_full().pt(14.0).child(status(s).w_full()));
    col().key("today").w_full().child(stage(s, pose(p.day), top + 14.0)).child(body).scroll(ScrollSpec::default())
}

/// You were at the gym, but the plan doesn't know what you did.
fn forgot(s: &State) -> Option<El> {
    let day = *body::bare(&s.data, s.today, 2).first()?;
    Some(row().w_full().gap(12.0).center_y().padding(12.0).mb(14.0).radius(12.0).fill(c(CARD))
        .child(soft(format!("You were at the gym {}. Add a note, so the plan counts it.", day_name(day, s.today).to_lowercase())).grow(1.0).min_w(0.0))
        .child(button("forgot", "Add note").fill(c(WALL)).on_press(body::add_note(day))))
}

fn unknown(s: &State, p: &Plan, mut body: El) -> El {
    for name in &p.unknown {
        let at = s.data.live().into_iter().rev().find(|x| x.entries.iter().any(|e| e.name == *name)).map(|x| x.id.clone());
        let n = name.clone();
        body = body.child(row().w_full().gap(12.0).center_y().padding(12.0).my(6.0).radius(12.0).fill(c(CARD))
            .child(soft(format!("{name} doesn't count yet.")).grow(1.0).min_w(0.0))
            .child(button(format!("which-{name}"), "Which muscles?").fill(c(WALL)).on_press(move |s: &mut State| { s.go(Tab::Log); s.look_at(at.clone()); s.picking = Some(n.clone()); })));
    }
    body
}

fn done(s: &State, m: Muscle) -> f64 {
    planner::sets(&s.data, s.today, s.today, 7).get(&m).copied().unwrap_or(0.0)
}

fn ideas(s: &State, m: Muscle) -> El {
    let mut out = col().w_full().gap(8.0).pb(14.0).child(soft(exercises::ideas(m, &s.data).join(", ")));
    let i = s.data.ideas.get(&m).cloned().unwrap_or_default();
    if !i.list.is_empty() {
        out = out.child(soft(format!("From Claude: {}", i.list.join(", "))));
    }
    if i.asked > i.answered {
        out.child(soft(if s.shown.synced { "Asking Claude" } else { "Claude answers once the server can be reached" }))
    } else {
        out.child(row().child(button(format!("ask-{}", m.name()), if i.list.is_empty() { "Ask Claude" } else { "Ask for others" }).h(40.0).on_press(move |s: &mut State| s.ask_ideas(m))))
    }
}

fn priority(s: &State, m: Muscle) -> El {
    let mut r = row().w(224.0).padding(3.0).radius(8.0).fill(c(NIGHT)).role("group").label(format!("{} priority", m.name()));
    for p in Priority::ALL {
        let on = s.data.settings.priority(m) == p;
        r = r.child(pressable(format!("{}-{}", m.name(), p.name()), p.name()).a11y_selected(on).grow(1.0).h(if PHONE { 38.0 } else { 28.0 }).justify_center().radius(6.0)
            .fill(c(if on { FLOOR } else { NIGHT })).hover_fill(c(if on { FLOOR } else { CARD }))
            .on_press(move |s: &mut State| { s.change(|d| { d.settings.priority.insert(m, p); d.settings.touch(); }); })
            .child(text(p.name()).font(TextStyle::new(13.0, 400.0)).color(c(if on { INK } else { SOFT }))));
    }
    r
}

fn week(s: &State, tomorrow: bool, p: &Plan, wide: bool) -> El {
    let mut out = col().w_full()
        .child(title("Last 7 days").mb(8.0))
        .child(row().w_full().gap(16.0).mb(12.0).child(key_dot("Done", DONE)).child(key_dot(if tomorrow { "Tomorrow" } else { "Today" }, PLANNED)).child(key_dot("Still to go", WALL)));
    for m in Muscle::ALL {
        let (goal, did) = (s.data.settings.goal(m), done(s, m));
        let planned = p.items.iter().find(|i| i.muscle == m).map_or(0, |i| i.sets);
        let middle = if goal == 0 && did == 0.0 { soft("Not training these") } else { plates(did, planned, goal) };
        let count = if goal > 0 { format!("{did} of {goal}") } else if did > 0.0 { did.to_string() } else { String::new() };
        let mut r = row().w_full().gap(14.0).center_y().min_h(46.0)
            .child(pressable(format!("week-{}", m.name()), format!("{}, exercise ideas", m.name())).expanded(s.muscle == Some(m)).w(92.0).min_h(40.0)
                .on_press(move |s: &mut State| s.muscle = if s.muscle == Some(m) { None } else { Some(m) })
                .child(text(m.name()).font(BODY).color(c(INK))))
            .child(middle.grow(1.0).min_w(0.0))
            .child(text(count).font(SMALL).color(c(SOFT)).w(62.0).align(rune::Align::End));
        if wide {
            r = r.child(priority(s, m));
        }
        out = out.child(rule()).child(r);
        if s.muscle == Some(m) {
            out = out.child(ideas(s, m));
        }
    }
    out
}

fn today_wide(s: &State) -> El {
    let (tomorrow, p) = s.plan();
    let act = if p.day.is_none() { go("anyway", "Train anyway").on_press(|s: &mut State| s.anyway = true) } else { go("log-this", "Paste a session").on_press(|s: &mut State| s.go(Tab::Log)) };
    let hero = el().w_full().h(222.0).fill(c(NIGHT)).child(floor().absolute(0.0, 183.0))
        .child(row().absolute(0.0, 0.0).w_full().h(222.0).px(24.0).gap(24.0)
            .child(el().h(222.0).w(240.0).child(clawd(s, pose(p.day), 3.0).absolute(0.0, 10.0)))
            .child(col().grow(1.0).min_w(0.0).pt(50.0).gap(8.0)
                .child(text(p.day.map_or("Rest day", Day::name)).key("day").font(condensed(52.0)).color(c(INK)))
                .child(say(lead(s, tomorrow, &p)).color(c(SOFT)).max_w(560.0)))
            .child(el().pt(74.0).child(act)));
    let mut side = col().w_full().gap(10.0).children(food::glance(s).map(|g| g.mb(10.0))).children(forgot(s));
    if let Some(last) = s.data.live().last() {
        let id = last.id.clone();
        side = side.child(title(format!("{}, {}", session_name(s, last), day_name(last.date, s.today).to_lowercase())));
        side = feedback(s, last, side)
            .child(row().child(button("last", "Open session").h(40.0).on_press(move |s: &mut State| { s.go(Tab::Log); s.look_at(Some(id.clone())); })))
            .child(rule().my(12.0));
    } else {
        side = side.child(title("Start with one note")).child(soft("The plan is a first guess. Paste a note after the gym and it adapts to what you did.")).child(rule().my(12.0));
    }
    side = side.child(strength(s, false));
    let left = unknown(s, &p, week(s, tomorrow, &p, true));
    let page = col().w_full().child(hero).child(row().w_full().items_start().gap(36.0).padding(24.0)
        .child(left.grow(1.45).min_w(0.0)).child(side.grow(1.0).min_w(0.0)));
    col().key("today").w_full().child(page).scroll(ScrollSpec::default())
}

fn session_name(s: &State, x: &Session) -> String {
    planner::day_of(x, &s.data).map_or("Session".into(), |d| d.name().replace("day", "session").replace("Full body", "Full body session"))
}

fn feedback(s: &State, x: &Session, mut out: El) -> El {
    if let Some(r) = progress::remark(&s.data, &x.id) {
        out = out.child(say(r));
    }
    match &x.feedback {
        Some(f) => out.child(say(f.clone()).color(c(SOFT))).child(soft("Written by Claude")),
        None if x.entries.is_empty() || !claude::reads(x, s.today) => out,
        None => out.child(soft(if s.shown.synced { "Claude's feedback comes in a moment" } else { "Claude's feedback comes once the server can be reached" })),
    }
}

/// A long note scrolls inside its box.
fn note_box(edit: &TextEdit, key: &str, field: impl Fn(&mut State) -> &mut TextEdit + 'static) -> El {
    writing(edit, key, "Gym note", "Bench\n60 x 18\n80 x 7\n\nLateral raise\n2 sets", 168.0, field)
}

fn writing(edit: &TextEdit, key: &str, label: &str, hint: &str, least: f32, field: impl Fn(&mut State) -> &mut TextEdit + 'static) -> El {
    let input = text_input(edit, BODY).key(key.to_string()).label(label).placeholder(hint.to_string(), c(SOFT))
        .color(c(INK)).w_full().min_h(least).padding(14.0).return_inserts_newline(true).on_edit(field);
    col().key(format!("{key}-box")).w_full().max_h(250.0).radius(12.0).fill(c(NIGHT)).border(1.0, c(LINE)).child(input).scroll(ScrollSpec::default())
}

fn field(e: &TextEdit, key: &str, label: &str) -> El {
    text_input(e, BODY).key(key.to_string()).label(label).placeholder(label, c(SOFT)).color(c(INK)).single_line().align_y(rune::Align::Center).w_full().h(50.0).px(14.0).radius(12.0).fill(c(NIGHT)).border(1.0, c(LINE))
}

fn dates(date: NaiveDate, today: NaiveDate, key: &str, set: fn(&mut State, NaiveDate)) -> El {
    let step = |name: &str, sign: &str, to: NaiveDate| pressable(format!("{key}-{name}"), name).size(46.0, 46.0).justify_center().radius(10.0).fill(c(CARD)).hover_fill(c(FLOOR))
        .on_press(move |s: &mut State| set(s, to.min(s.today))).child(text(sign.to_string()).font(TITLE).color(c(INK)));
    row().w_full().gap(8.0).center_y().child(step("A day earlier", "‹", date - Days::new(1)))
        .child(text(day_name(date, today)).font(STRONG).color(c(INK)).grow(1.0).align(rune::Align::Center))
        .child(step("A day later", "›", date + Days::new(1)).opacity(if date >= today { 0.35 } else { 1.0 }))
}

fn compose(s: &State) -> El {
    let mut out = col().w_full().gap(12.0).child(title("Paste your note"))
        .child(note_box(&s.draft, "draft", |s| { s.twin = false; &mut s.draft }))
        .child(dates(s.date.unwrap_or(s.today), s.today, "date", |s, d| { s.date = (d != s.today).then_some(d); s.twin = false; }));
    if s.twin {
        out = out.child(soft("You already saved this exact note for that day."));
    }
    out.child(go("save", if s.twin { "Save it twice" } else { "Save session" }).w_full().on_press(|s: &mut State| s.save_note()))
}

fn history(s: &State) -> El {
    let live = s.data.live();
    let mut out = col().w_full().child(title("Sessions").mb(10.0));
    if live.is_empty() {
        return out.child(soft("Your sessions show up here."));
    }
    // shortcut: draws every session, fine for a few hundred; use Rune's virtual list after that.
    for x in live.into_iter().rev() {
        let id = x.id.clone();
        let names: Vec<&str> = x.entries.iter().map(|e| e.name.as_str()).collect();
        let on = s.open.as_ref() == Some(&x.id);
        out = out.child(rule()).child(
            pressable(format!("session-{}", x.id), format!("{}, {}", session_name(s, x), day_name(x.date, s.today))).w_full().min_h(62.0).py(10.0).px(8.0).radius(8.0).fill(c(if on { CARD } else { WALL })).hover_fill(c(CARD))
                .on_press(move |s: &mut State| s.look_at(Some(id.clone())))
                .child(col().w_full().min_w(0.0).gap(2.0)
                    .child(row().w_full().gap(10.0).child(text(session_name(s, x)).font(STRONG).color(c(INK)).grow(1.0)).child(text(day_name(x.date, s.today)).font(SMALL).color(c(SOFT))))
                    .child(text(if names.is_empty() { "Only comments".into() } else { names.join(", ") }).font(SMALL).color(c(SOFT)).truncate().w_full())),
        );
    }
    out
}

fn log(s: &State) -> El {
    col().w_full().gap(28.0).child(compose(s)).child(history(s))
}

fn log_wide(s: &State) -> El {
    let right = if s.open.is_some() { detail(s) } else { col().w_full().gap(8.0).child(title("Pick a session")).child(soft("Or paste a note. You'll see here what it understood.")) };
    row().w_full().child(scroll("log", log(s), true).h_full().w_frac(0.42)).child(el().w(1.0).h_full().fill(c(LINE))).child(scroll("detail", right.max_w(620.0), true).h_full().grow(1.0).min_w(0.0))
}

fn detail(s: &State) -> El {
    let Some(x) = s.open.as_ref().and_then(|id| s.data.sessions.get(id)).filter(|x| !x.deleted) else {
        return col().w_full().gap(12.0).child(title("This session was deleted")).child(row().child(button("back", "Back").on_press(|s: &mut State| s.look_at(None))));
    };
    if s.editing {
        return col().w_full().gap(12.0).child(title("Edit session"))
            .child(note_box(&s.edit, "edit", |s| &mut s.edit))
            .child(dates(s.edit_date, s.today, "edit-date", |s, d| s.edit_date = d))
            .child(go("save-edit", "Save changes").w_full().on_press(|s: &mut State| s.save_edit()))
            .child(button("cancel", "Cancel").w_full().on_press(|s: &mut State| s.editing = false));
    }
    let mut out = col().w_full();
    if s.trophy.as_ref() == Some(&x.id) {
        out = out.child(stage(s, Pose::Record, 10.0).clip_rounded(12.0).mb(16.0));
    }
    out = out.child(row().w_full().gap(12.0).center_y().mb(14.0).child(icon(s, 4)).child(col().grow(1.0).min_w(0.0).child(title(session_name(s, x))).child(soft(day_name(x.date, s.today))))
        .child(button("back", "Close").h(40.0).on_press(|s: &mut State| s.look_at(None))));
    for (i, e) in x.entries.iter().enumerate() {
        let what = if e.sets.is_empty() { sets(e.count) } else { e.sets.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", ") };
        let known = exercises::find(&e.name, &s.data);
        let name = e.name.clone();
        let picking = s.picking.as_ref() == Some(&e.name);
        out = out.child(rule()).child(
            pressable(format!("entry-{i}"), format!("{}, {what}. Change its muscles", e.name)).expanded(picking).w_full().min_h(46.0).py(10.0).gap(12.0)
                .on_press(move |s: &mut State| s.picking = if s.picking.as_ref() == Some(&name) { None } else { Some(name.clone()) })
                .child(text(e.name.clone()).font(BODY).color(c(INK)).wrap().grow(1.0).min_w(0.0))
                .child(text(what).font(BODY).color(c(SOFT)).wrap().max_w_frac(0.55).align(rune::Align::End)),
        );
        if e.by_claude {
            out = out.child(row().w_full().gap(12.0).center_y().pb(10.0).child(soft("Claude found this in your note").grow(1.0).min_w(0.0)).child(button(format!("undo-{i}"), "Remove").h(40.0).on_press(move |s: &mut State| s.undo(i))));
        }
        if let Some(other) = e.maybe {
            let mut r = row().w_full().gap(8.0);
            for n in [e.count, other] {
                r = r.child(button(format!("answer-{i}-{n}"), &sets(n)).fill(c(WALL)).border(1.5, c(FLOOR)).grow(1.0).on_press(move |s: &mut State| s.answer(i, n)));
            }
            out = out.child(col().w_full().gap(10.0).padding(14.0).mb(10.0).radius(12.0).fill(c(CARD)).child(say(format!("{}: {} or {}? It counts as {} for now.", e.name, e.count, sets(other), e.count))).child(r));
        }
        let by_claude = known.as_ref().is_some_and(|k| k.by_claude);
        if picking || known.is_none() || by_claude {
            let line = match &known {
                None => "Which muscles does it train? Until you pick, it counts for none.".to_string(),
                Some(k) => format!("{} {}{}", if by_claude { "Claude thinks it trains" } else { "Trains" }, names(&k.main), if k.helps.is_empty() { String::new() } else { format!(", helped by {}", names(&k.helps)) }),
            };
            let mut card = col().w_full().gap(10.0).padding(14.0).mb(10.0).radius(12.0).fill(c(CARD)).child(soft(line));
            if picking || known.is_none() {
                let mut r = chips();
                for m in Muscle::ALL {
                    let n = e.name.clone();
                    r = r.child(chip(format!("pick-{i}-{}", m.name()), m.name(), known.as_ref().is_some_and(|k| k.main.contains(&m))).on_press(move |s: &mut State| { s.picking = Some(n.clone()); s.toggle(&n, m) }));
                }
                card = card.child(r);
            }
            out = out.child(card);
        }
        if !e.remembered.is_empty() {
            out = out.child(soft(format!("You remember doing {}. Kept apart from your history.", e.remembered.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", "))).pb(10.0));
        }
    }
    if !x.comments.is_empty() {
        out = out.child(rule()).child(soft(x.comments.join("\n")).py(12.0));
    }
    let got = planner::session_sets(x, &s.data);
    if !got.is_empty() {
        out = out.child(title("Loaded onto that week").mt(18.0).mb(8.0));
        for (m, n) in &got {
            out = out.child(row().w_full().h(34.0).gap(12.0).center_y().child(text(m.name()).font(BODY).color(c(INK)).w(92.0)).child(plates(*n, 0, 0).grow(1.0).min_w(0.0)).child(text(n.to_string()).font(SMALL).color(c(SOFT)).w(30.0).align(rune::Align::End)));
        }
    }
    out = feedback(s, x, out.child(col().w_full().gap(8.0).pt(18.0)));
    let mut act = row().w_full().gap(10.0).pt(20.0).child(button("edit-note", "Edit").grow(1.0).on_press(|s: &mut State| s.start_edit()));
    act = if s.deleting {
        act.child(button("delete-yes", "Yes, delete").grow(1.0).fill(c(FLOOR)).on_press(|s: &mut State| s.delete())).child(button("delete-no", "Keep").grow(1.0).on_press(|s: &mut State| s.deleting = false))
    } else {
        act.child(button("delete", "Delete").grow(1.0).on_press(|s: &mut State| s.deleting = true))
    };
    out.child(act)
}

fn names(m: &[Muscle]) -> String {
    m.iter().map(|m| m.name().to_lowercase()).collect::<Vec<_>>().join(", ")
}

/// Estimated one-rep max over time, for one exercise.
fn strength(s: &State, pick: bool) -> El {
    let lifts = progress::lifts(&s.data);
    let mut out = col().w_full().gap(10.0);
    let Some(lift) = s.lift.clone().filter(|l| lifts.contains(l)).or(lifts.first().cloned()) else {
        return out.child(title("Strength")).child(soft("Write weights down, like 80 x 7, and your progress shows up here."));
    };
    out = out.child(title(format!("{lift}, estimated one-rep max")));
    if pick && lifts.len() > 1 {
        let mut r = chips();
        for l in lifts {
            let to = l.clone();
            r = r.child(chip(format!("lift-{l}"), &l, l == lift).on_press(move |s: &mut State| (s.lift, s.point) = (Some(to.clone()), None)));
        }
        out = out.child(r);
    }
    let all = progress::history(&s.data, &lift);
    let h = &all[all.len().saturating_sub(24)..];
    let n = h.len();
    if n == 0 {
        return out.child(soft("Only sets of 10 reps or fewer give a useful estimate."));
    }
    let words = |i: usize| format!("{}: {:.0} kg, from {}", day_name(h[i].0, s.today), h[i].1, h[i].2);
    if n == 1 {
        return out.child(say(words(0))).child(soft("One session so far. The line starts with your next one."));
    }
    let v: Vec<f64> = h.iter().map(|p| p.1).collect();
    let lo = v.iter().copied().fold(f64::MAX, f64::min).floor() - 1.0;
    let mut hi = v.iter().copied().fold(0.0, f64::max).ceil() + 1.0;
    if (hi - lo) % 2.0 != 0.0 {
        hi += 1.0;
    }
    let mut axis = col().w(34.0).h(160.0).justify_between();
    for y in [hi, (hi + lo) / 2.0, lo] {
        axis = axis.child(text(format!("{y:.0}")).font(TextStyle::new(13.0, 400.0).lh(16.0)).color(c(SOFT)));
    }
    let at = s.point.filter(|p| *p < n);
    let mut hits = row().absolute(0.0, 0.0).w_full().h(160.0);
    for i in 0..n {
        hits = hits.child(el().key(format!("point-{i}")).role("button").label(words(i)).grow(1.0).h_full().on_hover(move |s: &mut State| s.point = Some(i)).on_press(move |s: &mut State| s.point = Some(i)));
    }
    let plot = el().grow(1.0).min_w(0.0).h(160.0).child(hits).shape_with(move |[w, h], _| {
        let y = |v: f64| 8.0 + (1.0 - ((v - lo) / (hi - lo)) as f32) * (h - 16.0);
        let x = |i: usize| (i as f32 + 0.5) * w / n as f32;
        let mut g = Shape::new();
        for v in [hi, (hi + lo) / 2.0, lo] {
            g = g.line([0.0, y(v)], [w, y(v)], 1.0, LineCap::Butt, c(LINE));
        }
        g = g.stroke(v.iter().enumerate().map(|(i, v)| [x(i), y(*v)]).collect::<Vec<_>>(), 2.0, c(DONE));
        for (i, v) in v.iter().enumerate() {
            let r = if at == Some(i) { 13.0 } else { 9.0 };
            for (r, fill) in [(r + 4.0, WALL), (r, DONE)] {
                g = g.line([x(i), y(*v)], [x(i) + 0.01, y(*v)], r, LineCap::Round, c(fill));
            }
        }
        g
    });
    out = out.child(row().w_full().child(axis).child(plot)).child(soft(words(at.unwrap_or(n - 1))));
    if pick {
        let mut best = all.clone();
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        out = out.child(soft(format!("Best sets: {}", best.iter().take(3).map(|b| b.2.to_string()).collect::<Vec<_>>().join(", "))));
    }
    out
}

/// Eight weeks of sets for each muscle, against its goal.
fn volume(s: &State) -> El {
    let weeks = progress::weeks(&s.data, s.today, 8);
    let mut out = col().w_full().child(title("Sets a week")).child(soft("The last 8 weeks. The line is your goal.").mb(10.0));
    let mut none = vec![];
    for m in Muscle::ALL {
        let goal = s.data.settings.goal(m) as f64;
        let v: Vec<f64> = weeks.iter().map(|w| w.1.get(&m).copied().unwrap_or(0.0)).collect();
        if v.iter().all(|n| *n == 0.0) {
            if goal > 0.0 { none.push(m) }
            continue;
        }
        let top = v.iter().copied().fold(goal, f64::max).max(1.0);
        let label = format!("{}, sets a week, oldest first: {}. Goal {goal}", m.name(), v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", "));
        let now = v[7];
        let bars = el().grow(1.0).min_w(0.0).h(44.0).role("img").label(label).shape_with(move |[w, h], _| {
            let (step, y) = (w / 8.0, |n: f64| h - (n / top) as f32 * (h - 2.0));
            let mut g = Shape::new();
            for (i, n) in v.iter().enumerate().filter(|(_, n)| **n > 0.0) {
                g = g.rounded_rect_corners([i as f32 * step, y(*n), (step - 4.0).min(34.0), h - y(*n)], [3.0, 3.0, 0.0, 0.0], c(DONE));
            }
            g = g.line([0.0, h - 0.5], [w, h - 0.5], 1.0, LineCap::Butt, c(LINE));
            if goal > 0.0 { g.line([0.0, y(goal)], [w, y(goal)], 1.5, LineCap::Butt, c(SOFT)) } else { g }
        });
        out = out.child(rule()).child(row().w_full().gap(14.0).center_y().py(8.0).child(text(m.name()).font(BODY).color(c(INK)).w(92.0)).child(bars).child(text(format!("{now} of {goal}")).font(SMALL).color(c(SOFT)).w(62.0).align(rune::Align::End)));
    }
    if none.is_empty() { out } else { out.child(rule()).child(soft(format!("No sets yet for {}.", names(&none))).py(10.0)) }
}

fn thousands(n: u32) -> String {
    if n < 1000 { n.to_string() } else { format!("{},{:03}", n / 1000, n % 1000) }
}

fn progress_page(s: &State, wide: bool) -> El {
    let mut words = col().w_full().gap(10.0);
    for (monday, summary) in s.data.summaries.iter().rev().take(if s.all_weeks { 8 } else { 1 }) {
        words = words.child(title(format!("Week of {}", monday.format("%-d %B")))).child(say(summary.clone())).child(soft("Written by Claude").mb(10.0));
    }
    if s.data.summaries.len() > 1 {
        words = words.child(row().child(button("all-weeks", if s.all_weeks { "Only the last week" } else { "Earlier weeks" }).h(40.0).on_press(|s: &mut State| s.all_weeks = !s.all_weeks)));
    }
    let graphs = body::body(s, wide);
    if wide {
        return col().w_full().gap(28.0).child(graphs).child(rule())
            .child(row().w_full().items_start().gap(36.0).child(col().grow(1.0).min_w(0.0).gap(28.0).child(strength(s, true)).child(words)).child(volume(s).grow(1.0).min_w(0.0)));
    }
    let (tomorrow, p) = s.plan();
    col().w_full().gap(30.0).child(week(s, tomorrow, &p, false)).child(strength(s, true)).child(graphs).child(volume(s)).child(words)
}

fn settings(s: &State, wide: bool) -> El {
    let mut split = chips();
    for x in Split::ALL {
        split = split.child(chip(format!("split-{}", x.name()), x.name(), s.data.settings.split == x).on_press(move |s: &mut State| { s.change(|d| { d.settings.split = x; d.settings.touch(); }); }));
    }
    let mut out = col().w_full().max_w(640.0).gap(14.0)
        .child(row().w_full().center_y().child(title("Settings").grow(1.0)).child(button("done", "Done").h(40.0).on_press(|s: &mut State| s.settings = false)))
        .child(title("Your split").mt(8.0)).child(split);
    if s.data.settings.split != Split::FullBody && Muscle::LEGS.iter().map(|m| s.data.settings.priority(*m)).max() == Some(Priority::Low) {
        out = out.child(soft(if s.data.settings.split == Split::UpperLower { "Legs are on Low, so they take turns on your Upper day." } else { "Legs are on Low, so they take turns on your Pull day." }));
    }
    if !wide {
        out = out.child(title("What matters to you").mt(12.0));
        for m in Muscle::ALL {
            out = out.child(row().w_full().gap(10.0).center_y().child(text(m.name()).font(BODY).color(c(INK)).grow(1.0)).child(priority(s, m)));
        }
    }
    out = out.child(title("Sets a week").mt(12.0)).child(soft("10 or more is linked to more growth. The exact numbers are a judgement, so change what doesn't fit you."));
    for p in &Priority::ALL[1..] {
        let i = *p as usize;
        let step = move |name: &str, sign: &str, by: i32| pressable(format!("{}-{name}", p.name()), format!("{} {name}", p.name())).size(46.0, 46.0).justify_center().radius(10.0).fill(c(CARD)).hover_fill(c(FLOOR))
            .on_press(move |s: &mut State| { s.change(|d| { d.settings.goals[i] = d.settings.goals[i].saturating_add_signed(by).clamp(1, 30); d.settings.touch(); }); })
            .child(text(sign.to_string()).font(TITLE).color(c(INK)));
        out = out.child(row().w_full().gap(8.0).center_y().child(text(p.name()).font(BODY).color(c(INK)).grow(1.0))
            .child(step("fewer", "−", -1)).child(text(s.data.settings.goals[i].to_string()).font(MUSCLE).color(c(INK)).w(40.0).align(rune::Align::Center)).child(step("more", "+", 1)));
    }
    if PHONE {
        out = out.child(title("Steps").mt(12.0)).child(soft(match (&s.shown.steps, s.data.steps.get(&s.today)) {
            (Some(problem), _) => problem.clone(),
            (None, Some(n)) => format!("{} today, from Health Connect", thousands(*n)),
            (None, None) => "None found today. In Samsung Health's settings, let it share steps with Health Connect.".into(),
        }));
    }
    out = out.child(title("Server").mt(12.0)).child(status(s).w_full());
    if s.shown.synced {
        out = out.child(soft("Paired. To pair another device, type this code in its Settings."))
            .child(text(s.shown.server.code.clone()).key("code").font(condensed(44.0)).color(c(INK)))
            .child(row().child(button("unpair", "Unpair all other devices").on_press(|s: &mut State| s.unpair_others())));
        if let Some(problem) = &s.shown.unpairing {
            out = out.child(soft(problem.clone()));
        }
    } else {
        out = out.child(soft("To pair, type the code from Settings on a device that is paired. The first one gets it from the server's log."))
            .child(field(&s.pair_code, "pair-code", "6-digit code").on_edit(|s: &mut State| &mut s.pair_code))
            .child(field(&s.address, "address", "Server address").on_edit(|s: &mut State| &mut s.address))
            .child(go("pair", "Pair").w_full().on_press(|s: &mut State| s.pair()));
    }
    out
}
