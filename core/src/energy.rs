//! What you burn, and what to eat for your goal. Every number's source is in docs/superpowers/specs/2026-12-28-food-design.md.
use crate::{Data, Weighing, food};
use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal { Cut, Recomp, Bulk }

impl Goal {
    pub const ALL: [Goal; 3] = [Goal::Cut, Goal::Recomp, Goal::Bulk];

    pub fn name(self) -> &'static str {
        ["Cut", "Recomp", "Bulk"][self as usize]
    }

    /// The slider's ends, in % of body weight a week.
    pub fn range(self) -> (f64, f64) {
        [(0.25, 1.0), (0.0, 0.25), (0.1, 0.5)][self as usize]
    }
}

/// You, and what you eat for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Diet {
    pub edited: i64,
    pub born: Option<i32>,
    /// In centimetres.
    pub height: Option<f64>,
    /// The formulas were measured on men and women apart.
    pub male: Option<bool>,
    pub goal: Goal,
    /// % of body weight a week, for each goal.
    pub pace: [f64; 3],
}

impl Default for Diet {
    fn default() -> Diet {
        Diet { edited: 0, born: None, height: None, male: None, goal: Goal::Recomp, pace: [0.5, 0.1, 0.25] }
    }
}

impl Diet {
    pub fn touch(&mut self) {
        self.edited = crate::now().max(self.edited + 1);
    }

    pub fn pace(&self) -> f64 {
        let (lo, hi) = self.goal.range();
        self.pace[self.goal as usize].clamp(lo, hi)
    }
}

/// Why there is no budget yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing { You, Weight, Adult }

#[derive(Clone, Debug, PartialEq)]
pub struct Burn {
    pub kg: f64,
    /// Fat-free mass, and whether it comes from a measured fat level.
    pub lean: f64,
    pub fat_known: bool,
    pub rest: f64,
    /// What you walk, a bit more than the phone counted.
    pub steps_a_day: f64,
    pub steps_counted: f64,
    pub steps_known: bool,
    pub steps: f64,
    /// Gym days in the last 4 weeks.
    pub gym_days: usize,
    pub lifting: f64,
    pub other: f64,
    pub digesting: f64,
    /// By the formula alone.
    pub formula: f64,
    pub learned: Option<Learned>,
    pub total: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Learned {
    pub total: f64,
    /// How much it counts against the formula, 0 to 1.
    pub weight: f64,
    pub days: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Budget {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    /// A day, negative for a deficit, after the lower limit.
    pub change: f64,
    pub kg_a_week: f64,
    /// The slider asked for less than is sensible.
    pub limited: bool,
    pub burn: Burn,
}

/// Imported weigh-ins, with your own typed ones over them.
pub fn weights(d: &Data) -> BTreeMap<NaiveDate, Weighing> {
    let mut all = d.weight.clone();
    for (day, (_, kg)) in &d.own_weight {
        all.entry(*day).and_modify(|w| w.kg = *kg).or_insert(Weighing { kg: *kg, fat: None });
    }
    all
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    (n > 0).then(|| (v[(n - 1) / 2] + v[n / 2]) / 2.0)
}

/// Kilos, and the fraction that is fat. Gym scales are noisy, so never just the last reading.
fn body(d: &Data, today: NaiveDate) -> Option<(f64, Option<f64>)> {
    let all = weights(d);
    let last = *all.range(..=today).next_back()?.0;
    let kg = median(all.range(last - Days::new(30)..=last).rev().take(3).map(|x| x.1.kg).collect())?;
    let fat = median(all.range(last - Days::new(60)..=last).rev().filter_map(|x| x.1.fat).take(5).collect());
    Some((kg, fat.map(|f| f / 100.0)))
}

/// kcal in a kilo of body weight gained or lost: Hall 2008, on Forbes' curve.
fn per_kg(fat_kg: f64) -> f64 {
    (9440.0 * fat_kg + 1820.0 * 10.4) / (10.4 + fat_kg)
}

/// Phones miss about 12% of a day's steps, more in a bag than in a pocket: Amagasa 2019.
const SEEN: f64 = 0.88;

/// The last 4 weeks, without today. So one lazy or busy week doesn't move your budget much.
const MONTH: u64 = 28;

/// Under this many steps the phone was most likely left somewhere: a quarter of your ordinary day.
pub fn carried(d: &Data, today: NaiveDate) -> f64 {
    median(d.steps.range(today - Days::new(MONTH)..today).map(|x| *x.1 as f64).filter(|n| *n > 0.0).collect()).unwrap_or(0.0) / 4.0
}

fn burn(d: &Data, diet: &Diet, today: NaiveDate) -> Result<Burn, Missing> {
    let (Some(born), Some(cm), Some(male)) = (diet.born, diet.height, diet.male) else { return Err(Missing::You) };
    let age = (today.year() - born) as f64;
    if age < 18.0 {
        return Err(Missing::Adult);
    }
    let (kg, fat) = body(d, today).ok_or(Missing::Weight)?;
    // Without a reading, an ordinary fat level, only for protein and the lower limit.
    let lean = kg * (1.0 - fat.unwrap_or(if male { 0.2 } else { 0.28 }));
    let by_weight = 11.936 * kg + 587.728 * cm / 100.0 - 8.129 * age + if male { 191.027 } else { 0.0 } + 29.279;
    let rest = if fat.is_some() { (by_weight + 22.771 * lean + 484.264) / 2.0 } else { by_weight };

    let month = today - Days::new(MONTH);
    let least = carried(d, today);
    let counted: Vec<f64> = d.steps.range(month..today).map(|x| *x.1 as f64).filter(|n| *n > 0.0 && *n >= least).collect();
    let steps_known = counted.len() >= 4;
    let steps_counted = if steps_known { counted.iter().sum::<f64>() / counted.len() as f64 } else { 0.0 };
    let steps_a_day = if steps_known { steps_counted / SEEN } else { 5000.0 };
    let km = steps_a_day * 0.414 * cm / 100_000.0;
    let steps = km / 5.0 * 2.8 * kg;

    let mut gym: BTreeSet<NaiveDate> = d.visits.range(month..today).copied().collect();
    gym.extend(d.live().iter().filter(|s| s.date >= month && s.date < today && !s.entries.is_empty()).map(|s| s.date));
    let first = d.visits.first().copied().into_iter().chain(d.live().first().map(|s| s.date)).min().unwrap_or(today);
    let known = (today - first).num_days().clamp(7, MONTH as i64);
    let lifting = 2.5 * kg * gym.len() as f64 / known as f64;

    let other = 0.15 * rest;
    let formula = (rest + steps + lifting + other) / 0.9;
    let learned = learn(d, today, formula, kg - lean);
    let total = learned.map_or(formula, |l| l.weight * l.total + (1.0 - l.weight) * formula);
    Ok(Burn { kg, lean, fat_known: fat.is_some(), rest, steps_a_day, steps_counted, steps_known, steps, gym_days: gym.len(), lifting, other, digesting: formula * 0.1, formula, learned, total })
}

/// Expenditure from what you ate and what your weight did. Days without a full log only make it less sure.
fn learn(d: &Data, today: NaiveDate, formula: f64, fat_kg: f64) -> Option<Learned> {
    let ate: Vec<(NaiveDate, f64)> = food::days(d, today - Days::new(42), today - Days::new(1)).into_iter().filter(|x| x.1.complete(formula)).map(|(day, x)| (day, x.kcal)).collect();
    let (first, last) = (ate.first()?.0, ate.last()?.0);
    let weighed: Vec<(f64, f64)> = weights(d).range(first..=last + Days::new(1)).map(|(day, w)| ((*day - first).num_days() as f64, w.kg)).collect();
    let n = ate.len() as f64;
    if ate.len() < 10 || weighed.len() < 3 || weighed[weighed.len() - 1].0 - weighed[0].0 < 14.0 {
        return None;
    }
    let mean = |v: &mut dyn Iterator<Item = f64>, n: f64| v.sum::<f64>() / n;
    let m = weighed.len() as f64;
    let (x, y) = (mean(&mut weighed.iter().map(|w| w.0), m), mean(&mut weighed.iter().map(|w| w.1), m));
    let spread: f64 = weighed.iter().map(|w| (w.0 - x).powi(2)).sum();
    let slope = weighed.iter().map(|w| (w.0 - x) * (w.1 - y)).sum::<f64>() / spread;
    let energy = per_kg(fat_kg);
    let eaten = mean(&mut ate.iter().map(|a| a.1), n);
    let total = eaten - slope * energy;
    // Weight swings about 0.8 kg from day to day through water alone, eating about 500 kcal.
    let missing = 1.0 - n / ((last - first).num_days() + 1) as f64;
    let unsure = (0.8 / spread.sqrt() * energy).powi(2) + 500f64.powi(2) / n + (400.0 * missing).powi(2);
    let prior = (0.1 * formula).powi(2);
    // Half or double the formula is a wrong log or scale, not a person.
    (formula * 0.6..formula * 1.5).contains(&total).then_some(Learned { total, weight: prior / (prior + unsure), days: ate.len() })
}

/// `diet` apart from the data, so a slider can show where it leads before it is saved.
pub fn budget(d: &Data, diet: &Diet, today: NaiveDate) -> Result<Budget, Missing> {
    let burn = burn(d, diet, today)?;
    let (goal, pace, male) = (diet.goal, diet.pace(), diet.male == Some(true));
    let (kg, lean) = (burn.kg, burn.lean);
    let sign = if goal == Goal::Bulk { 1.0 } else { -1.0 };
    let energy = per_kg(kg - lean);
    let tall = diet.height.unwrap_or(0.0) / 100.0;
    let thin = goal != Goal::Bulk && kg / (tall * tall) < 18.5;
    let want = if thin { burn.total } else { burn.total + sign * pace / 100.0 * kg * energy / 7.0 };
    let least = (lean * if male { 25.0 } else { 30.0 } + burn.lifting).max(if male { 1500.0 } else { 1200.0 });
    // The limit stops a deficit, it never turns one into a surplus.
    let kcal = (want.max(least.min(burn.total)) / 10.0).round() * 10.0;
    let per_lean = match goal {
        Goal::Cut => 2.5 + 0.6 * (pace - 0.25) / 0.75,
        Goal::Recomp => 2.7,
        Goal::Bulk => 2.2,
    };
    let five = |g: f64| (g / 5.0).round() * 5.0;
    let protein = five(per_lean * lean);
    let fat = five((0.25 * kcal / 9.0).max(0.6 * kg));
    let carbs = five(((kcal - protein * 4.0 - fat * 9.0) / 4.0).max(0.0));
    let change = kcal - burn.total;
    Ok(Budget { kcal, protein, carbs, fat, change, kg_a_week: change * 7.0 / energy, limited: thin || want < least, burn })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::{Food, Item};

    fn day(n: u64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 1).unwrap() + Days::new(n)
    }

    fn me() -> Data {
        let mut d = Data::default();
        (d.diet.born, d.diet.height, d.diet.male) = (Some(2000), Some(180.0), Some(true));
        d.weight.insert(day(0), Weighing { kg: 80.0, fat: Some(18.0) });
        d
    }

    /// `days` of eating `kcal`, weighed every third day while weight moves `slope` kg a day.
    fn logged(kcal: f64, slope: f64, days: impl Iterator<Item = u64>) -> Data {
        let mut d = me();
        for n in (0..=42).step_by(3) {
            d.weight.insert(day(n), Weighing { kg: 80.0 + slope * n as f64, fat: Some(18.0) });
        }
        for n in days {
            let mut f = Food::new("x", day(n), &format!("t{n}"));
            (f.read, f.items) = (true, vec![Item { name: "x".into(), kcal, protein: 0.0, carbs: 0.0, fat: 0.0 }]);
            d.foods.insert(f.id.clone(), f);
        }
        d
    }

    fn burned(d: &Data) -> Burn {
        burn(d, &d.diet, day(42)).unwrap()
    }

    #[test]
    fn asks_for_what_it_lacks() {
        assert_eq!(burn(&Data::default(), &Diet::default(), day(1)), Err(Missing::You));
        let mut d = me();
        d.weight.clear();
        assert_eq!(burn(&d, &d.diet, day(1)), Err(Missing::Weight));
        d.own_weight.insert(day(0), (1, 80.0));
        assert!(burn(&d, &d.diet, day(1)).is_ok_and(|b| !b.fat_known));
        d.diet.born = Some(2012);
        assert_eq!(budget(&d, &d.diet, day(1)), Err(Missing::Adult));
    }

    /// The 2023 National Academies equations for "inactive" adults, at 5,000 steps and no lifting.
    #[test]
    fn agrees_with_the_national_academies() {
        for (kg, cm, age, male) in [(80.0, 180.0, 26, true), (90.0, 185.0, 26, true), (65.0, 172.0, 40, true), (62.0, 168.0, 26, false), (75.0, 170.0, 40, false)] {
            let mut d = Data::default();
            (d.diet.born, d.diet.height, d.diet.male) = (Some(2026 - age), Some(cm), Some(male));
            d.own_weight.insert(day(0), (1, kg));
            let age = age as f64;
            let theirs = if male { 753.07 - 10.83 * age + 6.5 * cm + 14.1 * kg } else { 584.9 - 7.01 * age + 5.72 * cm + 11.71 * kg };
            let ours = burn(&d, &d.diet, day(1)).unwrap().total;
            assert!((ours / theirs - 1.0).abs() < 0.05, "{ours} against {theirs}");
        }
    }

    #[test]
    fn one_odd_weigh_in_changes_little() {
        let mut d = me();
        d.weight.insert(day(5), Weighing { kg: 80.4, fat: Some(18.0) });
        let before = burn(&d, &d.diet, day(9)).unwrap().total;
        d.weight.insert(day(8), Weighing { kg: 95.0, fat: Some(40.0) });
        assert!((burn(&d, &d.diet, day(9)).unwrap().total - before).abs() < 15.0);
    }

    #[test]
    fn steps_and_gym_days_count() {
        let mut d = me();
        let base = burn(&d, &d.diet, day(20)).unwrap();
        d.steps.extend((10..20).map(|n| (day(n), 10_000)));
        d.visits.extend([day(10), day(12)]);
        let more = burn(&d, &d.diet, day(20)).unwrap();
        assert!(!base.steps_known && more.steps_known && more.gym_days == 2);
        // 10,000 counted is about 11,400 walked, 6,400 more than the guess: 4.8 km, plus 40 kcal a day of lifting.
        assert_eq!((more.steps_counted, more.steps_a_day.round()), (10_000.0, 11_364.0));
        assert!((220.0..300.0).contains(&(more.total - base.total)), "{}", more.total - base.total);
    }

    #[test]
    fn a_phone_left_at_home_is_not_a_day_in_bed() {
        let mut d = me();
        d.steps.extend((10..20).map(|n| (day(n), 8000)));
        let before = burned(&d).steps_a_day;
        d.steps.extend([(day(20), 300), (day(21), 0)]);
        assert_eq!(burned(&d).steps_a_day, before);
        // A quiet day is still a day.
        d.steps.insert(day(22), 3000);
        assert!(burned(&d).steps_a_day < before);
    }

    #[test]
    fn a_first_week_of_training_is_not_spread_over_four() {
        let mut d = me();
        d.visits.extend([day(35), day(37), day(39)]);
        let new = burned(&d).lifting;
        assert!((new - 2.5 * 80.0 * 3.0 / 7.0).abs() < 1e-9);
        // Someone who has gone for longer simply went less.
        d.visits.insert(day(1));
        assert!((burned(&d).lifting - new / 4.0).abs() < 1e-9);
    }

    #[test]
    fn learns_from_a_steady_log() {
        // Holding weight on 3,300 kcal means burning 3,300, whatever the formula says.
        let d = logged(3300.0, 0.0, 1..42);
        let b = burn(&d, &d.diet, day(42)).unwrap();
        let l = b.learned.unwrap();
        assert!((l.total - 3300.0).abs() < 1.0 && l.weight > 0.7, "{l:?}");
        assert!(b.total > b.formula + 0.7 * (3300.0 - b.formula));
        // Losing weight on the same food means burning more.
        let losing = burned(&logged(2400.0, -0.05, 1..42)).learned.unwrap();
        assert!((losing.total - (2400.0 + 0.05 * per_kg(80.0 * 0.18))).abs() < 20.0);
    }

    #[test]
    fn missed_days_make_it_unsure_not_wrong() {
        let all = burned(&logged(3300.0, 0.0, 1..42)).learned.unwrap();
        let gaps = burned(&logged(3300.0, 0.0, (1..42).filter(|n| n % 3 == 0))).learned.unwrap();
        assert!((gaps.total - all.total).abs() < 1.0 && gaps.weight < all.weight, "{gaps:?} {all:?}");
        assert_eq!(burned(&logged(3300.0, 0.0, 1..8)).learned, None);
        // A day with only an apple on it isn't a day of eating an apple.
        let mut d = logged(3300.0, 0.0, 1..42);
        for n in [5, 6] {
            d.foods.values_mut().find(|f| f.date == day(n)).unwrap().items[0].kcal = 90.0;
        }
        assert_eq!(burn(&d, &d.diet, day(42)).unwrap().learned.unwrap().days, 39);
    }

    #[test]
    fn goals_move_the_budget() {
        let mut d = me();
        let mut get = |goal, pace: f64| { d.diet.goal = goal; d.diet.pace[goal as usize] = pace; budget(&d, &d.diet, day(1)).unwrap() };
        let (slow, fast, bulk, same) = (get(Goal::Cut, 0.25), get(Goal::Cut, 0.7), get(Goal::Bulk, 0.25), get(Goal::Recomp, 0.0));
        assert!(fast.kcal < slow.kcal && slow.kcal < same.kcal && same.kcal < bulk.kcal);
        assert!((same.change).abs() <= 5.0);
        // 0.7% of 80 kg.
        assert!((fast.kg_a_week + 0.56).abs() < 0.02, "{}", fast.kg_a_week);
        // A bulk of 5 to 20% over, and protein in the ranges for body weight.
        assert!((0.05..0.2).contains(&(bulk.change / bulk.burn.total)));
        assert!((1.6..2.2).contains(&(bulk.protein / 80.0)) && (1.9..3.2).contains(&(fast.protein / 80.0)));
        for b in [slow, fast, bulk, same] {
            assert!((b.protein * 4.0 + b.carbs * 4.0 + b.fat * 9.0 - b.kcal).abs() < 45.0, "macros add up to the budget");
        }
        assert_eq!(get(Goal::Cut, 40.0).kcal, get(Goal::Cut, 1.0).kcal, "a pace from a damaged file stays within the slider");
    }

    #[test]
    fn never_too_little() {
        let mut d = me();
        (d.diet.male, d.diet.height, d.diet.goal, d.diet.pace) = (Some(false), Some(155.0), Goal::Cut, [1.0; 3]);
        d.diet.born = Some(1956);
        d.weight.insert(day(0), Weighing { kg: 70.0, fat: Some(35.0) });
        let b = budget(&d, &d.diet, day(1)).unwrap();
        assert!(b.limited && b.kcal >= 70.0 * 0.65 * 30.0 - 5.0 && b.kcal < b.burn.total, "{b:?}");
        d.weight.insert(day(0), Weighing { kg: 43.0, fat: Some(20.0) });
        let b = budget(&d, &d.diet, day(1)).unwrap();
        assert!(b.limited && b.change.abs() <= 5.0, "no deficit when already underweight");
    }
}
