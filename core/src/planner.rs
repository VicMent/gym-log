//! Counts sets per muscle and decides what to train.
use crate::{Data, Entry, Muscle, Muscle::*, Priority, Session, Split, exercises};
use chrono::{Days, NaiveDate};
use std::collections::BTreeMap;

/// A muscle with this many sets today or yesterday hasn't recovered.
const HARD: f64 = 4.0;
const MOST: u32 = 20;
/// Sets lighter than this part of the day's heaviest are warm-ups.
const WARM_UP: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day { Push, Pull, Legs, Upper, Lower, Full }

impl Day {
    pub fn name(self) -> &'static str {
        match self {
            Day::Push => "Push day",
            Day::Pull => "Pull day",
            Day::Legs => "Leg day",
            Day::Upper => "Upper day",
            Day::Lower => "Lower day",
            Day::Full => "Full body",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub muscle: Muscle,
    pub sets: u32,
    /// Sets this muscle also gets from the day's work for its `helper`.
    pub from_help: u32,
    pub catch_up: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// None is a rest day.
    pub day: Option<Day>,
    pub items: Vec<Item>,
    /// Muscles of this day left out because they were trained hard today or yesterday.
    pub resting: Vec<Muscle>,
    /// Exercises of this week that count for no muscle yet.
    pub unknown: Vec<String>,
}

impl Plan {
    pub fn total(&self) -> u32 {
        self.items.iter().map(|i| i.sets).sum()
    }
}

pub type Sets = BTreeMap<Muscle, f64>;

pub fn counted(e: &Entry) -> u32 {
    if e.sets.is_empty() {
        return e.count;
    }
    let top = e.sets.iter().map(|s| s.kg).fold(0.0, f64::max);
    e.sets.iter().filter(|s| s.kg >= top * WARM_UP).count() as u32
}

pub fn session_sets(s: &Session, data: &Data) -> Sets {
    let mut out = Sets::new();
    for e in &s.entries {
        if let Some(c) = exercises::find(&e.name, data) {
            let n = counted(e) as f64;
            for m in c.main {
                *out.entry(m).or_default() += n;
            }
            for m in c.helps {
                *out.entry(m).or_default() += n / 2.0;
            }
        }
    }
    out
}

/// Sets per muscle over the `days` days that end with `last`. A date in the future counts as `today`.
pub fn sets(data: &Data, today: NaiveDate, last: NaiveDate, days: u64) -> Sets {
    let mut out = Sets::new();
    for s in within(data, today, last, days) {
        for (m, n) in session_sets(s, data) {
            *out.entry(m).or_default() += n;
        }
    }
    out
}

fn within(data: &Data, today: NaiveDate, last: NaiveDate, days: u64) -> Vec<&Session> {
    data.live().into_iter().filter(|s| { let d = s.date.min(today); d <= last && d + Days::new(days) > last }).collect()
}

fn legs_day(data: &Data) -> bool {
    Muscle::LEGS.iter().any(|m| data.settings.priority(*m) >= Priority::Normal)
}

fn rotation(data: &Data) -> Vec<Day> {
    let (mut days, legs) = match data.settings.split {
        Split::PushPullLegs => (vec![Day::Push, Day::Pull], Day::Legs),
        Split::UpperLower => (vec![Day::Upper], Day::Lower),
        Split::FullBody => return vec![Day::Full],
    };
    if legs_day(data) {
        days.push(legs);
    }
    days
}

/// Big muscles first: what they give their helpers is taken off after.
fn muscles(day: Day, data: &Data) -> Vec<Muscle> {
    let mut m = match day {
        Day::Push => vec![Chest, SideDelts, FrontDelts, Triceps],
        Day::Pull => vec![Back, RearDelts, Biceps],
        Day::Legs | Day::Lower => Muscle::LEGS.to_vec(),
        Day::Upper => vec![Chest, Back, SideDelts, RearDelts, FrontDelts, Biceps, Triceps],
        Day::Full => vec![Chest, Back, Quads, HamsGlutes, Calves, SideDelts, RearDelts, FrontDelts, Biceps, Triceps],
    };
    // Without a day of their own, legs join Pull or Upper.
    if matches!(day, Day::Pull | Day::Upper) && !legs_day(data) {
        m.extend(Muscle::LEGS);
    }
    m
}

pub fn helper(m: Muscle) -> Option<Muscle> {
    match m {
        RearDelts | Biceps => Some(Back),
        FrontDelts | Triceps => Some(Chest),
        HamsGlutes => Some(Quads),
        _ => None,
    }
}

/// The day of the split a session was. None when it was only abs or unknown exercises.
pub fn day_of(s: &Session, data: &Data) -> Option<Day> {
    let sets = session_sets(s, data);
    let score = |d: &Day| muscles(*d, data).iter().filter_map(|m| sets.get(m)).sum::<f64>();
    // On a tie the first day wins.
    rotation(data).into_iter().rev().max_by(|a, b| score(a).total_cmp(&score(b))).filter(|d| score(d) > 0.0)
}

/// What to train on `on`: today, or tomorrow if today is done. `anyway` ignores recovery and full targets.
pub fn plan(data: &Data, on: NaiveDate, anyway: bool) -> Plan {
    let done = sets(data, on, on, 7);
    let recent = sets(data, on, on, 2);
    let get = |s: &Sets, m| s.get(&m).copied().unwrap_or(0.0);
    let fresh = |m: Muscle| anyway || get(&recent, m) < HARD;
    let goal = |m: Muscle| data.settings.goal(m);
    let behind = |m: Muscle| (goal(m) as f64 - get(&done, m)).max(0.0);
    let days = rotation(data);
    let last = data.live().into_iter().rev().find_map(|s| day_of(s, data));
    let start = last.and_then(|d| days.iter().position(|x| *x == d)).map_or(0, |i| i + 1);
    let mut plan = Plan { unknown: unknown(data, on), ..Default::default() };

    // Low legs take turns, the one furthest behind first. All three at once would crowd out what matters more.
    let turn = Muscle::LEGS.into_iter().rev().filter(|m| goal(*m) > 0 && fresh(*m)).max_by(|a, b| behind(*a).total_cmp(&behind(*b)));
    let skip = |m: &Muscle| Muscle::LEGS.contains(m) && !legs_day(data) && Some(*m) != turn;

    for i in 0..days.len() {
        let day = days[(start + i) % days.len()];
        let per_week = if day == Day::Full { 3 } else { 2 };
        let mut items: Vec<Item> = Vec::new();
        for m in muscles(day, data).into_iter().filter(|m| fresh(*m) && !skip(m)) {
            let left = if anyway { goal(m) } else { behind(m).floor() as u32 };
            let want = goal(m).div_ceil(per_week).min(left);
            let help = helper(m).and_then(|h| items.iter().find(|i| i.muscle == h)).map_or(0, |i| i.sets / 2);
            if want > help {
                items.push(Item { muscle: m, sets: want - help, from_help: help, catch_up: false });
            }
        }
        if !items.is_empty() {
            plan.day = Some(day);
            plan.items = items;
            plan.resting = muscles(day, data).into_iter().filter(|m| goal(*m) > 0 && !fresh(*m)).collect();
            break;
        }
    }
    let Some(day) = plan.day else { return plan };

    let today = muscles(day, data);
    // On a tie the first muscle wins.
    let late = Muscle::ALL.into_iter().rev().filter(|m| data.settings.priority(*m) == Priority::High && !today.contains(m) && fresh(*m) && behind(*m) >= 1.0).max_by(|a, b| behind(*a).total_cmp(&behind(*b)));
    if let Some(m) = late {
        // A muscle with its own day stays under HARD, or this catch-up would cancel that day.
        let most = if m == Abs { 4 } else { HARD as u32 - 1 };
        plan.items.push(Item { muscle: m, sets: ((behind(m) / 3.0).round() as u32).clamp(2, most), from_help: 0, catch_up: true });
    }
    if late != Some(Abs) && fresh(Abs) && behind(Abs) >= 1.0 {
        plan.items.push(Item { muscle: Abs, sets: 2, from_help: 0, catch_up: false });
    }
    while plan.total() > MOST {
        let cut = plan.items.iter_mut().min_by_key(|i| (data.settings.priority(i.muscle), std::cmp::Reverse(i.sets))).unwrap();
        cut.sets -= 1;
        plan.items.retain(|i| i.sets > 0);
    }
    plan
}

fn unknown(data: &Data, on: NaiveDate) -> Vec<String> {
    let mut out: Vec<String> = within(data, on, on, 7).into_iter().flat_map(|s| &s.entries).filter(|e| exercises::find(&e.name, data).is_none()).map(|e| e.name.clone()).collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Custom, note};

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn with(notes: &[(u32, &str)]) -> Data {
        let mut data = Data::default();
        for (i, (day, text)) in notes.iter().enumerate() {
            let mut s = Session::new(text, d(*day), "t");
            s.id = i.to_string();
            data.sessions.insert(s.id.clone(), s);
        }
        data
    }

    fn rate(data: &mut Data, r: &[(Muscle, Priority)]) {
        data.settings.priority.extend(r.iter().copied());
    }

    /// The priorities in the approved mockup.
    fn mockup() -> Data {
        let mut data = with(&[(27, note::TODAY)]);
        rate(&mut data, &[(Chest, Priority::High), (Back, Priority::High), (Abs, Priority::High), (FrontDelts, Priority::Low)]);
        rate(&mut data, &legs(Priority::Off));
        data
    }

    fn legs(p: Priority) -> [(Muscle, Priority); 3] {
        Muscle::LEGS.map(|m| (m, p))
    }

    fn short(p: &Plan) -> Vec<(Muscle, u32)> {
        p.items.iter().map(|i| (i.muscle, i.sets)).collect()
    }

    #[test]
    fn counts_the_sample_note() {
        let mut data = mockup();
        let want = |c, t, f| Sets::from([(Chest, c), (Triceps, t), (SideDelts, 4.0), (FrontDelts, f), (Abs, 2.0)]);
        assert_eq!(sets(&data, d(27), d(27), 7), want(6.0, 5.0, 3.0));
        data.sessions.get_mut("0").unwrap().entries.iter_mut().find(|e| e.name == "Dip machine").unwrap().count = 2;
        assert_eq!(sets(&data, d(27), d(27), 7), want(7.0, 5.5, 3.5));
    }

    #[test]
    fn warm_ups_do_not_count() {
        assert_eq!(counted(&note::read("Bench\n40 x 10\n80 x 7\n90 x 3").0[0]), 2);
        assert_eq!(counted(&note::read("Pull up\nbw x 10\nbw x 8").0[0]), 2);
    }

    #[test]
    fn unknown_exercise_counts_for_nothing_until_you_say_so() {
        let mut data = with(&[(27, "Zercher thing\n4 sets")]);
        assert!(sets(&data, d(27), d(27), 7).is_empty());
        assert_eq!(plan(&data, d(28), false).unknown, ["Zercher thing"]);
        data.exercises.insert(exercises::key("zercher things"), (1, Custom { main: vec![Quads], ..Default::default() }));
        assert_eq!(sets(&data, d(27), d(27), 7), Sets::from([(Quads, 4.0)]));
        assert!(plan(&data, d(28), false).unknown.is_empty());
    }

    #[test]
    fn monday_is_pull_with_abs_catch_up() {
        let p = plan(&mockup(), d(28), false);
        assert_eq!(p.day, Some(Day::Pull));
        assert_eq!(short(&p), [(Back, 7), (RearDelts, 2), (Biceps, 2), (Abs, 4)]);
        assert_eq!(p.items.iter().map(|i| (i.from_help, i.catch_up)).collect::<Vec<_>>(), [(0, false), (3, false), (3, false), (0, true)]);
    }

    #[test]
    fn half_push_moves_on_to_pull_and_catches_up_without_blocking_the_next_push() {
        let mut data = with(&[(25, "Lateral raise\n4 sets\nTriceps pushdown\n4 sets")]);
        rate(&mut data, &[(Chest, Priority::High)]);
        rate(&mut data, &legs(Priority::Off));
        let p = plan(&data, d(26), false);
        assert_eq!(p.day, Some(Day::Pull));
        assert!(p.items.contains(&Item { muscle: Chest, sets: 3, from_help: 0, catch_up: true }), "{p:?}");
        let mut s = Session::new("Row\n5 sets\nPec fly\n3 sets", d(26), "t");
        s.id = "x".into();
        data.sessions.insert(s.id.clone(), s);
        let p = plan(&data, d(27), false);
        assert_eq!(p.day, Some(Day::Push));
        assert_eq!(short(&p)[0], (Chest, 7));
    }

    #[test]
    fn a_week_off_starts_from_zero() {
        let p = plan(&mockup(), NaiveDate::from_ymd_opt(2027, 1, 3).unwrap(), false);
        assert_eq!(p.day, Some(Day::Pull));
        assert!(p.resting.is_empty());
        assert!(sets(&mockup(), d(31), NaiveDate::from_ymd_opt(2027, 1, 3).unwrap(), 7).is_empty());
    }

    #[test]
    fn recovery_is_two_calendar_days() {
        let data = with(&[(21, "Bench\n5 sets"), (22, "Row\n5 sets")]);
        let p = plan(&data, d(23), false);
        assert_eq!((p.day, short(&p)[0].0), (Some(Day::Push), Chest));
    }

    #[test]
    fn every_split_has_a_plan() {
        for split in Split::ALL {
            for leg in Priority::ALL {
                for rest in Priority::ALL {
                    let mut data = Data::default();
                    data.settings.split = split;
                    rate(&mut data, &Muscle::ALL.map(|m| (m, rest)));
                    rate(&mut data, &legs(leg));
                    let p = plan(&data, d(28), false);
                    assert!(p.total() <= MOST, "{split:?} {p:?}");
                    assert_eq!(p.day.is_none(), rest == Priority::Off && leg == Priority::Off, "{split:?} {leg:?} {rest:?} {p:?}");
                    assert!(p.items.iter().all(|i| i.sets > 0 && data.settings.goal(i.muscle) > 0));
                }
            }
        }
        assert_eq!(plan(&Data::default(), d(28), false).day, Some(Day::Push));
    }

    #[test]
    fn nothing_recovered_is_rest_unless_anyway() {
        let all = "Bench\n6 sets\nLateral raise\n6 sets\nRow\n6 sets\nFace pull\n6 sets\nCurl\n6 sets\nTriceps pushdown\n6 sets\nFront raise\n6 sets\nLeg press\n6 sets\nLeg curl\n6 sets\nCalf raise\n6 sets\nCrunch\n6 sets";
        let data = with(&[(27, all)]);
        assert_eq!(plan(&data, d(28), false).day, None);
        let p = plan(&data, d(28), true);
        assert!(p.day.is_some() && p.total() > 0);
    }

    #[test]
    fn low_legs_join_pull_and_normal_legs_get_a_day() {
        let mut data = with(&[(27, "Bench\n5 sets")]);
        let on = |data: &Data, day| short(&plan(data, d(day), false)).into_iter().filter(|(m, _)| Muscle::LEGS.contains(m)).collect::<Vec<_>>();
        assert_eq!(on(&data, 28), [(Quads, 3)]);
        // One at a time, and each gets its turn.
        let mut turns = data.clone();
        for (i, (did, next)) in [("Leg press", Calves), ("Calf raise", HamsGlutes)].into_iter().enumerate() {
            let mut s = Session::new(&format!("{did}\n3 sets"), d(26), "t");
            s.id = format!("turn {i}");
            turns.sessions.insert(s.id.clone(), s);
            assert_eq!(on(&turns, 28).iter().map(|x| x.0).collect::<Vec<_>>(), [next]);
        }
        rate(&mut data, &legs(Priority::Normal));
        assert!(on(&data, 28).is_empty());
        let mut s = Session::new("Row\n5 sets", d(28), "t");
        s.id = "x".into();
        data.sessions.insert(s.id.clone(), s);
        assert_eq!(plan(&data, d(29), false).day, Some(Day::Legs));
        assert_eq!(on(&data, 29), [(Quads, 5), (HamsGlutes, 3), (Calves, 5)]);
    }

    #[test]
    fn abs_only_keeps_the_split_where_it_was() {
        let data = with(&[(26, "Bench\n5 sets"), (27, "Crunch\n3 sets")]);
        assert_eq!(plan(&data, d(28), false).day, Some(Day::Pull));
    }

    #[test]
    fn future_dates_count_as_today() {
        let data = with(&[(31, "Bench\n5 sets")]);
        assert_eq!(sets(&data, d(28), d(28), 7)[&Chest], 5.0);
        assert!(plan(&data, d(28), false).items.iter().all(|i| i.muscle != Chest));
    }
}
