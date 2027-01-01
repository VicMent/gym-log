//! The Food tab: what is left today, logging, your goal, and where the numbers come from.
use super::*;
use chrono::Datelike;
use gym_core::energy::{Budget, Goal, Missing, budget};
use gym_core::food::{self, Eaten, Food};
use rune::{FileDialogOptions, Phase, Tx};

fn n(x: f64) -> String {
    thousands(x.round().max(0.0) as u32)
}

pub fn page(s: &State, wide: bool) -> El {
    let day = s.food_day.unwrap_or(s.today);
    let mut diet = s.data.diet.clone();
    if let Some(p) = s.pace {
        diet.pace[diet.goal as usize] = p;
    }
    let b = budget(&s.data, &diet, s.today);
    let ate = food::days(&s.data, day, day).remove(&day).unwrap_or_default();
    let top = match &b {
        Ok(b) => left(s, b, &ate, day, wide),
        Err(m) => welcome(s, *m, wide),
    };
    let log = col().w_full().gap(28.0).child(compose(s, day)).child(list(s, day, &ate));
    let mut plan = col().w_full().gap(28.0);
    if let Ok(b) = &b {
        plan = plan.child(goal(s, b)).child(week(s, b)).child(how(s, b));
    }
    if wide {
        col().w_full().gap(28.0).child(top).child(row().w_full().items_start().gap(36.0).child(log.grow(1.0).min_w(0.0)).child(plan.grow(1.0).min_w(0.0)))
    } else {
        col().w_full().gap(28.0).child(top).child(log).child(plan)
    }
}

/// Today's food on the Today tab, once there is a budget.
pub fn glance(s: &State) -> Option<El> {
    let b = budget(&s.data, &s.data.diet, s.today).ok()?;
    let ate = food::days(&s.data, s.today, s.today).remove(&s.today).unwrap_or_default();
    let words = format!("{} kcal {}", n((b.kcal - ate.kcal).abs()), if ate.kcal > b.kcal { "over" } else { "left" });
    let protein = if ate.protein >= b.protein { "Protein done".into() } else { format!("{} g protein to go", n(b.protein - ate.protein)) };
    Some(pressable("glance", format!("Food: {words}, {protein}")).w_full().padding(14.0).radius(12.0).fill(c(CARD)).hover_fill(c(FLOOR)).on_press(|s: &mut State| s.go(Tab::Food))
        .child(col().w_full().gap(8.0)
            .child(row().w_full().gap(10.0).center_y().child(icon(s, 2)).child(text(words.clone()).font(STRONG).color(c(INK)).grow(1.0)).child(text(protein.clone()).font(SMALL).color(c(SOFT))))
            .child(meter(ate.kcal / b.kcal, 10.0, words))))
}

/// Amber once it is well over.
fn meter(part: f64, h: f32, label: String) -> El {
    el().w_full().h(h).radius(3.0).fill(c(WALL)).border(1.0, c(FLOOR)).role("img").label(label)
        .child(el().w_frac(part.clamp(0.0, 1.0) as f32).h_full().radius(3.0).fill(c(if part > 1.05 { AMBER } else { DONE })))
}

/// Clawd on the treadmill, standing on the floor of a night scene.
fn scene(s: &State, h: f32, scale: f32, beside: El) -> El {
    let top = h - 20.0 - 64.0 * scale;
    el().w_full().h(h).fill(c(NIGHT)).clip_rounded(12.0).child(floor().absolute(0.0, h - 39.0))
        .child(row().absolute(0.0, 0.0).w_full().h(h).child(beside.grow(1.0).min_w(0.0)).child(el().size(80.0 * scale + 8.0, h).child(clawd(s, Pose::Treadmill, scale).absolute(0.0, top))))
}

fn left(s: &State, b: &Budget, ate: &Eaten, day: NaiveDate, wide: bool) -> El {
    let over = ate.kcal > b.kcal;
    let when = if day == s.today { "today".into() } else { day_name(day, s.today).to_lowercase() };
    let big = col().pl(20.0).pt(if wide { 34.0 } else { 18.0 })
        .child(text(n((b.kcal - ate.kcal).abs())).key("left").font(condensed(if wide { 72.0 } else { 58.0 })).color(c(INK)))
        .child(text(format!("kcal {} {when}", if over { "over" } else { "left" })).font(STRONG).color(c(INK)));
    let mut out = col().w_full().gap(14.0).child(scene(s, if wide { 212.0 } else { 160.0 }, if wide { 3.0 } else { 2.0 }, big));
    let eaten = format!("{} of {} kcal eaten", n(ate.kcal), n(b.kcal));
    out = out.child(col().w_full().gap(6.0).child(meter(ate.kcal / b.kcal, 16.0, eaten.clone())).child(soft(eaten)));
    let mut macros = row().w_full().gap(16.0);
    for (name, did, goal) in [("Protein", ate.protein, b.protein), ("Carbs", ate.carbs, b.carbs), ("Fat", ate.fat, b.fat)] {
        let words = format!("{} of {} g", n(did), n(goal));
        macros = macros.child(col().grow(1.0).w(0.0).min_w(0.0).gap(6.0).child(text(name).font(STRONG).color(c(INK))).child(meter((did / goal.max(1.0)).min(1.0), 10.0, format!("{name}, {words}"))).child(text(words).font(SMALL).color(c(SOFT))));
    }
    out = out.child(macros);
    if ate.waiting > 0 {
        out = out.child(soft(format!("{} not counted yet, {}.", if ate.waiting == 1 { "1 thing is".into() } else { format!("{} things are", ate.waiting) }, if s.shown.synced { "Claude is reading" } else { "that comes once the server can be reached" })));
    }
    out
}

fn welcome(s: &State, m: Missing, wide: bool) -> El {
    let words = match m {
        Missing::You | Missing::Weight => "Your calorie budget",
        Missing::Adult => "Food log",
    };
    let h = if wide { 212.0 } else { 160.0 };
    let head = scene(s, h, if wide { 3.0 } else { 2.0 }, col().w_full().pl(20.0).pt(20.0).child(text(words).font(condensed(if wide { 52.0 } else { 34.0 })).color(c(INK)).wrap().w_full()));
    let out = col().w_full().gap(14.0).child(head);
    match m {
        Missing::Adult => out.child(say("The formulas behind the budget were measured on adults, so there is no budget under 18. Logging works.")).child(about(s)),
        _ => out.child(say(if s.data.weight.is_empty() { "Fill this in once and Gym works out what you burn." } else { "Your weight is already known. Fill in the rest once and Gym works out what you burn." })).child(about(s)),
    }
}

fn about(s: &State) -> El {
    if !s.about {
        return row().child(button("about", "Fill in age and height").on_press(|s: &mut State| s.open_about()));
    }
    let labelled = |name: &str, f: El| col().w_full().gap(6.0).child(text(name.to_string()).font(STRONG).color(c(INK))).child(f);
    let mut sex = chips();
    for (male, name) in [(true, "Male"), (false, "Female")] {
        sex = sex.child(chip(format!("sex-{name}"), name, s.data.diet.male == Some(male)).on_press(move |s: &mut State| { s.change(|d| { d.diet.male = Some(male); d.diet.touch(); }); }));
    }
    col().w_full().max_w(420.0).gap(14.0)
        .child(labelled("Age", field(&s.age, "age", "Years").on_edit(|s: &mut State| &mut s.age)))
        .child(labelled("Height", field(&s.height, "height", "Centimetres").on_edit(|s: &mut State| &mut s.height)))
        .child(labelled("Sex", sex)).child(soft("The formulas were measured on men and women apart."))
        .child(labelled("Weight today, if you know it", field(&s.weight, "weight", "Kilos").on_edit(|s: &mut State| &mut s.weight)))
        .child(go("about-save", "Save").w_full().on_press(|s: &mut State| s.save_about()))
}

fn compose(s: &State, day: NaiveDate) -> El {
    let mut out = col().w_full().gap(12.0)
        .child(title("What did you eat?"))
        .child(writing(&s.meal, "meal", "Food note", "500 g kwark, 40 g oats, 1 banana", 92.0, |s| &mut s.meal));
    if let Some(p) = &s.photo {
        let k = (120.0 / p.size.1).min(200.0 / p.size.0);
        out = out.child(row().w_full().gap(12.0).center_y()
            .child(el().size(p.size.0 * k, p.size.1 * k).pixels(&p.picture).clip_rounded(8.0).role("img").label("Your picture"))
            .child(soft("Add amounts if you know them. That makes the estimate about twice as good.").grow(1.0).min_w(0.0))
            .child(button("photo-remove", "Remove").h(40.0).on_press(|s: &mut State| { s.photo = None; s.keep_draft(); })));
    } else if PHONE {
        out = out.child(row().w_full().gap(10.0)
            .child(button("camera", "Take picture").grow(1.0).on_press(|s: &mut State| s.ask_photo("camera")))
            .child(button("gallery", "Choose picture").grow(1.0).on_press(|s: &mut State| s.ask_photo("gallery"))));
    } else {
        out = out.child(row().w_full().gap(12.0).center_y()
            .child(button("picture", "Add picture").on_press(|_: &mut State, tx: &mut Tx| {
                tx.open_file(FileDialogOptions::new().filter("Pictures", &["jpg", "jpeg", "png", "webp"]).add_to_recent(false), |s: &mut State, picked, _| match picked {
                    Ok(Some(path)) => s.load_photo(path),
                    Ok(None) => {}
                    Err(e) => s.problem = Some(format!("No picture could be chosen: {e}")),
                });
            }))
            .child(soft("Or drop one here").grow(1.0).min_w(0.0)));
    }
    out = out.child(dates(day, s.today, "food-date", |s, d| { s.food_day = (d != s.today).then_some(d); s.look_at_food(None); }))
        .child(go("save-food", "Save food").w_full().on_press(|s: &mut State| s.save_food()));
    let usual = food::usual(&s.data, s.today);
    if !usual.is_empty() {
        let mut r = chips();
        for f in usual.iter().take(if s.all_usual { 30 } else { 5 }) {
            let (id, name) = (f.id.clone(), f.title());
            let short = if name.chars().count() > 30 { format!("{}…", name.chars().take(28).collect::<String>().trim_end()) } else { name.clone() };
            r = r.child(chip(format!("again-{id}"), &short, false).label(format!("Log again: {name}")).on_press(move |s: &mut State| s.again(&id)));
        }
        if usual.len() > 5 {
            r = r.child(chip("all-usual", if s.all_usual { "Fewer" } else { "More" }, false).on_press(|s: &mut State| s.all_usual = !s.all_usual));
        }
        out = out.child(soft("Again, in one tap")).child(r);
    }
    out.on_drop_files(|s: &mut State, files, _| if let Some(f) = files.first() { s.load_photo(f.clone()) }).accepts_extensions(&["jpg", "jpeg", "png", "webp"])
}

fn list(s: &State, day: NaiveDate, ate: &Eaten) -> El {
    let foods = food::on(&s.data, day);
    let mut out = col().w_full().child(title(day_name(day, s.today)).mb(8.0));
    if foods.is_empty() {
        return out.child(soft("Nothing logged. A day without food here counts as not logged, never as zero."));
    }
    for f in foods {
        let (id, open) = (f.id.clone(), s.food.as_ref() == Some(&f.id));
        let t = f.total();
        let (right, under) = match (f.read, f.items.is_empty()) {
            (false, _) => ("…".into(), if s.shown.synced { "Claude is reading".to_string() } else { "Waiting for the server".into() }),
            (true, true) => ("?".into(), "No food found in this. Open it and say what it was".into()),
            _ => (n(t.kcal), format!("{} g protein, {} g carbs, {} g fat", n(t.protein), n(t.carbs), n(t.fat))),
        };
        out = out.child(rule()).child(
            pressable(format!("food-{}", f.id), format!("{}, {right} kcal", f.title())).expanded(open).w_full().min_h(62.0).py(10.0).gap(12.0)
                .on_press(move |s: &mut State| { let open = s.food.as_ref() == Some(&id); s.look_at_food((!open).then(|| id.clone())) })
                .child(col().grow(1.0).min_w(0.0).gap(2.0).child(if open { say(f.title()) } else { text(f.title()).font(BODY).color(c(INK)).truncate().w_full() }).child(soft(under)))
                .child(text(right).font(condensed(28.0)).color(c(INK))),
        );
        if open {
            out = out.child(detail(s, f));
        }
    }
    let more = s.data.ate_more.get(&day).is_some_and(|m| m.1);
    out = out.child(rule()).child(chips().pt(12.0).child(chip("ate-more", "I ate more than this", more).on_press(move |s: &mut State| s.ate_more(day))));
    if more { out.child(soft("This day won't be used to work out what you burn.").pt(8.0)) } else if ate.waiting > 0 { out.child(soft("Saved. You can close Gym.").pt(8.0)) } else { out }
}

fn detail(s: &State, f: &Food) -> El {
    let mut out = col().w_full().gap(12.0).padding(14.0).mb(12.0).radius(12.0).fill(c(CARD));
    if f.items.len() > 1 {
        for i in &f.items {
            out = out.child(row().w_full().gap(12.0).child(soft(i.name.clone()).grow(1.0).min_w(0.0)).child(text(format!("{} kcal, {} g protein", n(i.kcal * f.times), n(i.protein * f.times))).font(SMALL).color(c(SOFT))));
        }
    }
    if !f.assumed.is_empty() {
        out = out.child(soft(if f.assumed.starts_with("Your own") { f.assumed.clone() } else { format!("Claude assumed: {}", f.assumed) }));
    }
    if f.read && !f.items.is_empty() {
        let mut r = chips();
        for (times, name) in [(0.5, "Half"), (1.0, "All"), (1.5, "1½ times"), (2.0, "Twice")] {
            r = r.child(chip(format!("times-{times}"), name, f.times == times).on_press(move |s: &mut State| { s.change_food(|f| f.times = times); }));
        }
        out = out.child(r);
    }
    if f.read {
        out = out.child(field(&s.fix, "fix", "Not right? Say what it was").fill(c(NIGHT)).on_edit(|s: &mut State| &mut s.fix))
            .child(button("fix-send", "Correct it").w_full().fill(c(FLOOR)).on_press(|s: &mut State| s.correct()));
    }
    let id = f.id.clone();
    let mut act = row().w_full().gap(10.0);
    act = if s.deleting {
        act.child(button("food-delete-yes", "Yes, remove").grow(1.0).fill(c(FLOOR)).on_press(|s: &mut State| s.remove_food())).child(button("food-delete-no", "Keep").grow(1.0).fill(c(WALL)).on_press(|s: &mut State| s.deleting = false))
    } else {
        if f.read && !f.items.is_empty() {
            act = act.child(button("food-again", "Log again").grow(1.0).fill(c(WALL)).on_press(move |s: &mut State| s.again(&id)));
        }
        act.child(button("food-delete", "Remove").grow(1.0).fill(c(WALL)).on_press(|s: &mut State| s.deleting = true))
    };
    out.child(act)
}

const STEP: f64 = 0.025;

fn slider(goal: Goal, pace: f64) -> El {
    let (lo, hi) = goal.range();
    let snap = move |v: f64| ((v / STEP).round() * STEP).clamp(lo, hi);
    let part = ((pace - lo) / (hi - lo)) as f32;
    el().key("pace").role("slider").label("Speed, in percent of your weight a week").range_value(pace, lo, hi).focus_ring(2.0, 2.0, c(AMBER)).w_full().h(48.0).touch_drag_axis(true)
        .on_drag(move |s: &mut State, d, _| {
            let to = snap(lo + ((d.x - 14.0) / (d.w - 28.0).max(1.0)).clamp(0.0, 1.0) as f64 * (hi - lo));
            match d.phase {
                Phase::Up if d.cancelled => s.pace = None,
                Phase::Up => s.set_pace(to),
                _ => s.pace = Some(to),
            }
        })
        .on_step(move |s: &mut State, by, _| { let now = s.data.diet.pace(); s.set_pace(snap(now + by as f64 * STEP)) })
        .on_step_limit(move |s: &mut State, end, _| s.set_pace(if end { hi } else { lo }))
        .shape_with(move |[w, h], _| {
            let (y, x) = (h / 2.0, 14.0 + part * (w - 28.0));
            Shape::new().line([4.0, y], [w - 4.0, y], 8.0, LineCap::Round, c(NIGHT)).line([4.0, y], [x, y], 8.0, LineCap::Round, c(DONE))
                .line([x, y], [x + 0.01, y], 26.0, LineCap::Round, c(INK))
        })
}

fn goal(s: &State, b: &Budget) -> El {
    let (g, pace) = (s.data.diet.goal, s.pace.unwrap_or(s.data.diet.pace()));
    let mut r = row().w_full().padding(4.0).radius(11.0).fill(c(NIGHT)).role("group").label("Goal");
    for x in Goal::ALL {
        let on = g == x;
        r = r.child(pressable(format!("goal-{}", x.name()), x.name()).a11y_selected(on).grow(1.0).w(0.0).h(44.0).justify_center().radius(8.0).fill(c(if on { INK } else { NIGHT })).hover_fill(c(if on { INK } else { CARD }))
            .on_press(move |s: &mut State| s.set_goal(x)).child(text(x.name()).font(STRONG).color(c(if on { NIGHT } else { INK }))));
    }
    let change = b.change.abs();
    let kilos = |k: f64| if k < 1.0 { format!("{:.0} grams", (k * 100.0).round() * 10.0) } else { format!("{k:.1} kg") };
    let line = if change < 25.0 { "Eat what you burn".to_string() } else { format!("{} kcal a day {} what you burn, about {} a week", n((change / 10.0).round() * 10.0), if b.change < 0.0 { "under" } else { "over" }, kilos(b.kg_a_week.abs())) };
    let ends = match g { Goal::Cut => ("Easy", "Hard"), Goal::Recomp => ("Hold weight", "Lose slowly"), Goal::Bulk => ("Lean", "Fast") };
    let note = if b.limited {
        "This is the least that is sensible for your body, so the slider stops counting here."
    } else {
        match g {
            Goal::Cut if change > 500.0 => "Over 500 kcal under, studies on average find no muscle gain any more, and slower cuts keep more muscle.",
            Goal::Cut => "Slow enough to keep your muscle, if you train and reach your protein.",
            Goal::Recomp => "Muscle up and fat down at about the same weight. It goes slowly, and best with plenty of protein.",
            Goal::Bulk if pace > 0.3 => "Fits if you're fairly new to lifting. With more years of training, the extra mostly becomes fat.",
            Goal::Bulk => "A small surplus builds about as much muscle as a big one, with less fat.",
        }
    };
    col().w_full().gap(12.0).child(title("Your goal")).child(r)
        .child(col().w_full().child(slider(g, pace)).child(row().w_full().justify_between().child(text(ends.0).font(SMALL).color(c(SOFT))).child(text(ends.1).font(SMALL).color(c(SOFT)))))
        .child(say(format!("{line}."))).child(soft(note))
}

fn week(s: &State, b: &Budget) -> El {
    let from = s.today - Days::new(6);
    let days = food::days(&s.data, from, s.today);
    let v: Vec<(NaiveDate, Option<Eaten>)> = (0..7).map(|i| from + Days::new(i)).map(|d| (d, days.get(&d).copied())).collect();
    let full: Vec<f64> = v[..6].iter().filter_map(|x| x.1).filter(|e| e.complete(b.burn.formula)).map(|e| e.kcal).collect();
    let words = if full.is_empty() { "Full days show up here. A missed day is just left out.".into() } else {
        let mut w = format!("{} kcal on average over {}.", n(full.iter().sum::<f64>() / full.len() as f64), if full.len() == 1 { "1 full day".into() } else { format!("{} full days", full.len()) });
        if full.len() < 6 {
            w += " Days that are missing or half logged are left out.";
        }
        w
    };
    let top = v.iter().filter_map(|x| x.1).map(|e| e.kcal).fold(b.kcal, f64::max) * 1.05;
    let goal = b.kcal;
    let mut bars = row().w_full().h(134.0).gap(6.0);
    for (day, e) in &v {
        let (day, kcal) = (*day, e.map_or(0.0, |e| e.kcal));
        // Today is still going, so it doesn't look like a day with something missing.
        let solid = day == s.today || e.is_some_and(|e| e.complete(b.burn.formula));
        let said = if e.is_some() { format!("{} kcal", n(kcal)) } else { "not logged".into() };
        let bar = el().w_full().h(110.0).shape_with(move |[w, h], _| {
            let y = |k: f64| h - (k / top) as f32 * h;
            let g = if kcal > 0.0 { Shape::new().rounded_rect_corners([0.0, y(kcal), w, h - y(kcal)], [4.0, 4.0, 0.0, 0.0], c(if solid { DONE } else { FLOOR })) } else { Shape::new() };
            g.line([0.0, h - 0.5], [w, h - 0.5], 1.0, LineCap::Butt, c(LINE)).line([-3.0, y(goal)], [w + 3.0, y(goal)], 1.5, LineCap::Butt, c(SOFT))
        });
        bars = bars.child(col().key(format!("day-{day}")).role("button").label(format!("{}, {said}", day_name(day, s.today))).focusable(true).focus_ring(2.0, 2.0, c(AMBER)).grow(1.0).w(0.0).gap(4.0)
            .on_press(move |s: &mut State| { s.food_day = (day != s.today).then_some(day); s.look_at_food(None); })
            .child(bar).child(text(if e.is_some() { day.format("%a").to_string() } else { format!("{} ?", &day.format("%a").to_string()[..2]) }).font(TextStyle::new(13.0, 400.0)).color(c(SOFT)).w_full().align(rune::Align::Center)));
    }
    if v.iter().all(|x| x.1.is_none()) {
        return col().w_full().gap(10.0).child(title("Last 7 days")).child(soft("Log your food and each day shows up here, against your budget."));
    }
    col().w_full().gap(10.0).child(title("Last 7 days")).child(soft(words)).child(bars).child(soft("The line is your budget. Tap a day to see it or add to it."))
}

fn how(s: &State, b: &Budget) -> El {
    let x = &b.burn;
    let mut out = col().w_full().gap(10.0).child(title("What you burn")).child(say(format!("About {} kcal a day.", n((x.total / 10.0).round() * 10.0))));
    // The parts add up to the formula; your own log then moves the total.
    let parts = [("At rest", x.rest), ("Steps", x.steps), ("Lifting", x.lifting), ("Other moving", x.other), ("Digesting", x.digesting)];
    for (name, kcal) in parts {
        let most = x.rest;
        let bar = el().grow(1.0).min_w(0.0).h(14.0).a11y_hidden().shape_with(move |[w, h], _| Shape::new().rounded_rect_corners([0.0, 0.0, ((kcal / most) as f32 * w).max(2.0), h], [0.0, 4.0, 4.0, 0.0], c(DONE)));
        out = out.child(row().w_full().gap(12.0).center_y().child(text(name).font(SMALL).color(c(INK)).w(92.0)).child(bar).child(text(n(kcal)).font(SMALL).color(c(SOFT)).w(44.0).align(rune::Align::End)));
    }
    out = out.child(row().child(button("how", if s.how { "Hide how" } else { "How it's worked out" }).h(40.0).on_press(|s: &mut State| s.how = !s.how)));
    if s.how {
        let steps = if x.steps_known { format!("Steps: {} a day. Your phone counted {}, but phones miss about 12% because they aren't always on you.", n(x.steps_a_day), n(x.steps_counted)) } else { "Steps: guessed at 5,000 a day until your phone gives them.".into() };
        out = out
            .child(soft(format!("At rest: for {:.1} kg{}.", x.kg, if x.fat_known { format!(" with {:.0}% fat", (1.0 - x.lean / x.kg) * 100.0) } else { ", fat level not known".into() })))
            .child(soft(steps)).child(soft(format!("Lifting: {} gym days in the last 4 weeks, spread over every day.", x.gym_days)));
        out = out.child(soft(match x.learned {
            Some(l) => format!("The parts add up to {} kcal. Your own log, {} days of food against your weight, says {} and counts for {:.0}%.", n(x.formula), l.days, n(l.total), l.weight * 100.0),
            None => "After 10 full days of food and 3 weigh-ins over 2 weeks, your own log starts to correct this. Missed days only make it slower.".into(),
        }));
        out = out.child(soft(format!("The formulas can be 10% off for one person. Protein: {:.1} g per kilo of what isn't fat. Fat: a quarter of your calories, for your hormones. Carbs: whatever is left, because no study has found a best amount for building muscle.", b.protein / x.lean)))
            .child(text("Research").font(STRONG).color(c(INK)).mt(8.0));
        for source in SOURCES {
            out = out.child(soft(*source));
        }
    }
    let year = s.data.diet.born.map_or(0, |b| s.today.year() - b);
    let own = format!("{year} years, {:.0} cm", s.data.diet.height.unwrap_or(0.0));
    out = out.child(rule().my(6.0));
    if s.about { out.child(about(s)) } else { out.child(row().w_full().gap(12.0).center_y().child(soft(own).grow(1.0).min_w(0.0)).child(button("about", "Change, or add weight").h(40.0).on_press(|s: &mut State| s.open_about()))) }
}

const SOURCES: &[&str] = &[
    "At rest: ten Haaf & Weijs 2014, the most accurate equation for athletes in O'Neill 2023 (meta-analysis).",
    "Moving: Compendium of Physical Activities 2024. Whole day: checked against the National Academies' energy equations, 2023.",
    "Steps a phone misses: Amagasa 2019.",
    "Weight and calories: Hall 2008, Sanghvi 2015.",
    "Cutting: International Society of Sports Nutrition 2026, Murphy & Koehler 2022 (meta-analysis), Garthe 2011.",
    "Protein: Refalo 2025 (meta-regression) for a deficit, Iraki 2019 for a surplus.",
    "Bulking: Helms 2023, Iraki 2019. Carbs: Henselmans 2026 (meta-analysis).",
];
