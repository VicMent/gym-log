//! Weight, steps and gym visits, as graphs.
use super::*;
use chrono::Datelike;
use gym_core::energy::{Burn, carried};

const TINY: TextStyle = TextStyle::new(13.0, 400.0).lh(16.0);

fn short(d: NaiveDate) -> String {
    d.format("%-d %b").to_string()
}

/// The number that matters, and what it is.
fn headline(big: String, small: String) -> El {
    col().w_full().gap(2.0).child(text(big).font(condensed(36.0)).color(c(INK))).child(soft(small))
}

/// Dates under a graph: its start, middle and end.
fn ends(from: NaiveDate, today: NaiveDate) -> El {
    let middle = from + Days::new(((today - from).num_days() / 2) as u64);
    let mut r = row().w_full();
    for (d, side) in [(short(from), rune::Align::Start), (short(middle), rune::Align::Center), ("Today".into(), rune::Align::End)] {
        r = r.child(text(d).font(TINY).color(c(SOFT)).grow(1.0).w(0.0).align(side));
    }
    r
}

/// Round numbers for the axis, highest first, around all of `v`.
fn ticks(v: impl Iterator<Item = f64> + Clone) -> Vec<f64> {
    let (lo, hi) = (v.clone().fold(f64::MAX, f64::min), v.fold(f64::MIN, f64::max));
    let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0].into_iter().find(|s| (hi - lo) / s <= 3.0).unwrap_or(100.0);
    let (first, last) = ((lo / step).floor() as i64, (hi / step).ceil() as i64);
    (first..=last.max(first + 1)).rev().map(|i| i as f64 * step).collect()
}

/// The middle reading of the three weeks on both sides of each, so one odd one bends nothing.
fn trend(v: &[(NaiveDate, f64)]) -> Vec<f64> {
    v.iter().map(|(day, _)| {
        let mut near: Vec<f64> = v.iter().filter(|o| (o.0 - *day).num_days().abs() <= 21).map(|o| o.1).collect();
        near.sort_by(f64::total_cmp);
        (near[(near.len() - 1) / 2] + near[near.len() / 2]) / 2.0
    }).collect()
}

fn weight(s: &State) -> El {
    let all = energy::weights(&s.data);
    let year = s.today - Days::new(365);
    let fat_known = all.range(year..).any(|x| x.1.fat.is_some());
    let fat = s.fat && fat_known;
    let v: Vec<(NaiveDate, f64)> = all.range(year..=s.today).filter_map(|(d, w)| Some((*d, if fat { w.fat? } else { w.kg }))).collect();
    let mut out = col().w_full().gap(10.0).child(title("Weight and fat"));
    let Some(last) = v.last().copied() else {
        return out.child(soft(if all.is_empty() { "Your weigh-ins show up here. Type one in on the Food tab." } else { "No weigh-in in the last year." }));
    };
    let line = trend(&v);
    let now = *line.last().unwrap();
    // Compared with about three months back, or with the start if there is less.
    let then = v.iter().rposition(|p| (last.0 - p.0).num_days() >= 90).unwrap_or(0);
    let (unit, change) = (if fat { "% fat" } else { " kg" }, now - line[then]);
    let since = if v.len() < 2 { "One reading so far".into() } else if change.abs() < 0.3 { format!("Steady since {}", short(v[then].0)) } else { format!("{} {:.1}{} since {}", if change > 0.0 { "Up" } else { "Down" }, change.abs(), if fat { " points" } else { " kg" }, short(v[then].0)) };
    out = out.child(headline(format!("{now:.1}{unit}"), since));
    if fat_known {
        let mut r = chips();
        for (on, name) in [(false, "Weight"), (true, "Fat level")] {
            r = r.child(chip(format!("show-{name}"), name, fat == on).on_press(move |s: &mut State| (s.fat, s.seen) = (on, None)));
        }
        out = out.child(r);
    }
    let words = |p: (NaiveDate, f64)| format!("{}: {:.1}{unit}", day_name(p.0, s.today), p.1);
    if v.len() > 1 {
        let marks = ticks(v.iter().map(|p| p.1));
        let (hi, lo, from) = (marks[0], marks[marks.len() - 1], v[0].0);
        let span = (s.today - from).num_days().max(1) as f32;
        let at = s.seen_in("weight").filter(|i| *i < v.len());
        let across = move |d: NaiveDate| (d - from).num_days() as f32 / span;
        let mut axis = col().w(34.0).h(160.0).justify_between();
        for y in &marks {
            axis = axis.child(text(format!("{y:.0}")).font(TINY).color(c(SOFT)));
        }
        // Weigh-ins are unevenly spread, so every strip shows the one nearest to it.
        let mut hits = row().absolute(0.0, 0.0).w_full().h(160.0);
        for i in 0..40 {
            let x = (i as f32 + 0.5) / 40.0;
            let near = (0..v.len()).min_by(|a, b| (across(v[*a].0) - x).abs().total_cmp(&(across(v[*b].0) - x).abs())).unwrap();
            hits = hits.child(el().key(format!("weight-{i}")).grow(1.0).h_full().on_hover(move |s: &mut State| s.seen = Some(("weight", near))).on_press(move |s: &mut State| s.seen = Some(("weight", near))));
        }
        let said = format!("{} over the last year, from {:.1} to {now:.1}{unit}. {}", if fat { "Fat level" } else { "Weight" }, line[0], words(last));
        let dots = v.clone();
        let plot = el().grow(1.0).min_w(0.0).h(160.0).role("img").label(said).child(hits).shape_with(move |[w, h], _| {
            let y = |v: f64| 8.0 + (1.0 - ((v - lo) / (hi - lo)) as f32) * (h - 16.0);
            let x = |d: NaiveDate| 5.0 + across(d) * (w - 10.0);
            let mut g = Shape::new();
            for m in &marks {
                g = g.line([0.0, y(*m)], [w, y(*m)], 1.0, LineCap::Butt, c(LINE));
            }
            for p in &dots {
                g = g.line([x(p.0), y(p.1)], [x(p.0) + 0.01, y(p.1)], 5.0, LineCap::Round, c(EDGE));
            }
            g = g.stroke(dots.iter().zip(&line).map(|(p, t)| [x(p.0), y(*t)]).collect::<Vec<_>>(), 2.5, c(DONE));
            if let Some(p) = at.map(|i| dots[i]) {
                g = g.line([x(p.0), 0.0], [x(p.0), h], 1.0, LineCap::Butt, c(EDGE));
                for (r, fill) in [(14.0, WALL), (10.0, INK)] {
                    g = g.line([x(p.0), y(p.1)], [x(p.0) + 0.01, y(p.1)], r, LineCap::Round, c(fill));
                }
            }
            g
        });
        out = out.child(col().w_full().gap(4.0).child(row().w_full().child(axis).child(plot)).child(row().w_full().child(el().w(34.0)).child(ends(from, s.today).grow(1.0).min_w(0.0))))
            .child(say(words(at.map_or(last, |i| v[i]))))
            .child(soft("A dot is one weigh-in, the line is the trend. Trust the line: gym scales jump around, most of all for fat."));
    }
    if (s.today - last.0).num_days() > 30 {
        out = out.child(soft("That's over a month ago. A new weigh-in keeps your calorie budget right."));
    }
    out
}

fn steps(s: &State, burn: Option<&Burn>) -> El {
    let mut out = col().w_full().gap(10.0).child(title("Steps"));
    let from = s.today - Days::new(27);
    let v: Vec<(NaiveDate, u32)> = (0..28).map(|i| from + Days::new(i)).map(|d| (d, s.data.steps.get(&d).copied().unwrap_or(0))).collect();
    let least = carried(&s.data, s.today);
    let lost = move |p: (NaiveDate, u32), today: NaiveDate| p.1 > 0 && p.0 < today && (p.1 as f64) < least;
    let counted: Vec<u32> = v.iter().filter(|p| p.1 > 0 && p.0 < s.today && !lost(**p, s.today)).map(|p| p.1).collect();
    if v.iter().all(|p| p.1 == 0) {
        return out.child(soft("Your phone's steps show up here, through Health Connect."));
    }
    let mean = counted.iter().map(|n| *n as f64).sum::<f64>() / counted.len().max(1) as f64;
    out = out.child(headline(format!("{} a day", thousands(mean.round() as u32)), "Average over the last 4 weeks".into()));
    let top = v.iter().map(|p| p.1).max().unwrap_or(1) as f64;
    let at = s.seen_in("steps").filter(|i| *i < v.len());
    let words = |p: (NaiveDate, u32)| format!("{}: {}", day_name(p.0, s.today), match p.1 { 0 => "no steps found".into(), n if lost(p, s.today) => format!("{} steps, phone probably left somewhere", thousands(n)), n if p.0 == s.today => format!("{} steps so far", thousands(n)), n => format!("{} steps", thousands(n)) });
    let mut hits = row().absolute(0.0, 0.0).w_full().h(120.0);
    for i in 0..v.len() {
        hits = hits.child(el().key(format!("steps-{i}")).role("button").label(words(v[i])).grow(1.0).h_full().on_hover(move |s: &mut State| s.seen = Some(("steps", i))).on_press(move |s: &mut State| s.seen = Some(("steps", i))));
    }
    let (bars, today) = (v.clone(), s.today);
    let plot = el().w_full().h(120.0).child(hits).shape_with(move |[w, h], _| {
        let (step, y) = (w / bars.len() as f32, |n: f64| h - (n / top) as f32 * (h - 4.0));
        let mut g = Shape::new();
        for (i, p) in bars.iter().enumerate().filter(|(_, p)| p.1 > 0) {
            let fill = if at == Some(i) { INK } else if lost(*p, today) { FLOOR } else { DONE };
            let t = y(p.1 as f64);
            g = g.rounded_rect_corners([i as f32 * step + 1.0, t, step - 2.0, h - t], [3.0, 3.0, 0.0, 0.0], c(fill));
        }
        g.line([0.0, h - 0.5], [w, h - 0.5], 1.0, LineCap::Butt, c(LINE)).line([0.0, y(mean)], [w, y(mean)], 1.5, LineCap::Butt, c(SOFT))
    });
    out = out.child(col().w_full().gap(4.0).child(plot).child(ends(from, s.today))).child(say(words(at.map_or(v[27], |i| v[i]))));
    let mut note = "The line is your average.".to_string();
    if v.iter().any(|p| lost(*p, s.today)) {
        note += " Dim days don't count: the phone was probably left somewhere.";
    }
    if let Some(b) = burn.filter(|b| b.steps_known) {
        note += &format!(" Your phone isn't always on you, so your calorie budget uses {}.", thousands(b.steps_a_day.round() as u32));
    }
    out.child(soft(note))
}

/// Days at the gym without a note, newest first.
pub fn bare(d: &Data, today: NaiveDate, days: u64) -> Vec<NaiveDate> {
    let live = d.live();
    d.visits.range(today - Days::new(days - 1)..=today).rev().filter(|v| !live.iter().any(|x| x.date == **v)).copied().collect()
}

pub fn add_note(day: NaiveDate) -> impl Fn(&mut State) + 'static {
    move |s: &mut State| {
        s.go(Tab::Log);
        (s.date, s.twin) = ((day != s.today).then_some(day), false);
    }
}

const WEEKS: u64 = 16;

fn visits(s: &State) -> El {
    let mut out = col().w_full().gap(10.0).child(title("Gym visits"));
    let live = s.data.live();
    let trained = |d: NaiveDate| live.iter().rev().find(|x| x.date == d).map(|x| x.id.clone());
    let there = |d: NaiveDate| s.data.visits.contains(&d) || trained(d).is_some();
    let count = |ago: u64| (0..28).filter(|i| there(s.today - Days::new(ago + i))).count();
    let monday = s.today - Days::new(s.today.weekday().num_days_from_monday() as u64 + 7 * (WEEKS - 1));
    if !(0..7 * WEEKS).any(|i| there(monday + Days::new(i))) {
        return out.child(soft("Days you train show up here, from your notes."));
    }
    let (now, before) = (count(0), count(28));
    out = out.child(headline(if now == 1 { "1 day".into() } else { format!("{now} days") }, format!("In the last 4 weeks. {before} in the 4 weeks before")));
    let mut names = col().w(34.0).gap(3.0).child(el().h(16.0));
    for name in ["Mon", "", "Wed", "", "Fri", "", "Sun"] {
        names = names.child(row().h(18.0).center_y().child(text(name).font(TINY).color(c(SOFT))));
    }
    let mut grid = row().w_full().gap(3.0).child(names);
    for w in 0..WEEKS {
        let start = monday + Days::new(7 * w);
        let label = if w > 0 && start.month() != (start - Days::new(7)).month() { start.format("%b").to_string() } else { String::new() };
        let mut week = col().grow(1.0).w(0.0).min_w(0.0).gap(3.0).child(el().w_full().h(16.0).child(text(label).font(TINY).color(c(SOFT)).absolute(0.0, 0.0)));
        for i in 0..7 {
            let day = start + Days::new(i);
            let square = el().w_full().h(18.0).radius(4.0);
            week = week.child(match (there(day), trained(day)) {
                _ if day > s.today => square,
                (false, _) => square.fill(c(CARD)),
                (_, Some(id)) => square.fill(c(DONE)).key(format!("visit-{day}")).role("button").label(format!("{}, open the session", day_name(day, s.today))).focusable(true).focus_ring(2.0, 2.0, c(AMBER))
                    .on_press(move |s: &mut State| { s.go(Tab::Log); s.look_at(Some(id.clone())); }),
                _ => square.fill(c(CARD)).border(2.0, c(DONE)).key(format!("visit-{day}")).role("button").label(format!("{}, add a note", day_name(day, s.today))).focusable(true).focus_ring(2.0, 2.0, c(AMBER)).on_press(add_note(day)),
            });
        }
        grid = grid.child(week);
    }
    let dot = |name: &str, square: El| row().gap(7.0).center_y().child(square.size(14.0, 14.0).radius(4.0)).child(text(name.to_string()).font(SMALL).color(c(SOFT)));
    out = out.child(grid).child(row().w_full().gap(16.0).child(dot("With a note", el().fill(c(DONE)))).child(dot("No note yet", el().fill(c(CARD)).border(2.0, c(DONE)))));
    let missing = bare(&s.data, s.today, 28);
    if !missing.is_empty() {
        let mut r = chips();
        for day in missing.into_iter().take(3) {
            r = r.child(chip(format!("note-{day}"), &day.format("%a %-d %b").to_string(), false).label(format!("Add a note for {}", day_name(day, s.today))).on_press(add_note(day)));
        }
        out = out.child(soft("Remember what you did? Add a note, so your sets count.")).child(r);
    }
    out
}

pub fn body(s: &State, wide: bool) -> El {
    let burn = energy::budget(&s.data, &s.data.diet, s.today).ok().map(|b| b.burn);
    let parts = [weight(s), steps(s, burn.as_ref()), visits(s)];
    if wide {
        row().w_full().items_start().gap(36.0).children(parts.map(|p| p.grow(1.0).w(0.0).min_w(0.0)))
    } else {
        col().w_full().gap(30.0).children(parts)
    }
}
