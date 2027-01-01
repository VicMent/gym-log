//! Strength and volume over time.
use crate::{Data, Session, Set, exercises::key, planner};
use chrono::{Days, NaiveDate};

/// Estimated one-rep max. Above 10 reps the estimate means little, and bodyweight isn't known.
pub fn one_rm(s: &Set) -> Option<f64> {
    (s.kg > 0.0 && (1..=10).contains(&s.reps)).then(|| s.kg * (1.0 + s.reps as f64 / 30.0))
}

fn best(sets: &[Set]) -> Option<(f64, Set)> {
    sets.iter().filter_map(|s| Some((one_rm(s)?, *s))).max_by(|a, b| a.0.total_cmp(&b.0))
}

fn best_in(s: &Session, k: &str) -> Option<(f64, Set)> {
    s.entries.iter().filter(|e| key(&e.name) == k).filter_map(|e| best(&e.sets)).max_by(|a, b| a.0.total_cmp(&b.0))
}

/// The best estimate of each session, oldest first.
pub fn history(data: &Data, exercise: &str) -> Vec<(NaiveDate, f64, Set)> {
    let k = key(exercise);
    data.live().into_iter().filter_map(|s| best_in(s, &k).map(|(v, set)| (s.date, v, set))).collect()
}

/// Exercises with weights, the most often done first.
pub fn lifts(data: &Data) -> Vec<String> {
    let mut out: Vec<(String, String, usize)> = Vec::new();
    for e in data.live().into_iter().flat_map(|s| &s.entries).filter(|e| best(&e.sets).is_some()) {
        let k = key(&e.name);
        match out.iter_mut().find(|o| o.0 == k) {
            Some(o) => o.2 += 1,
            None => out.push((k, e.name.clone(), 1)),
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.2));
    out.into_iter().map(|o| o.1).collect()
}

/// Best estimate for each exercise before session `id`, with the set.
fn before(data: &Data, s: &Session, k: &str) -> Vec<(f64, Set)> {
    data.live().into_iter().filter(|o| (o.date, o.created) < (s.date, s.created)).filter_map(|o| best_in(o, k)).collect()
}

/// New bests in this session. The first time is no record.
pub fn records(data: &Data, id: &str) -> Vec<(String, Set)> {
    let Some(s) = data.sessions.get(id).filter(|s| !s.deleted) else { return vec![] };
    let mut out: Vec<(String, Set)> = Vec::new();
    for e in &s.entries {
        let k = key(&e.name);
        let old = before(data, s, &k);
        if let Some((v, set)) = best_in(s, &k)
            && !old.is_empty()
            && old.iter().all(|o| v > o.0 + 1e-9)
            && !out.iter().any(|o| key(&o.0) == k)
        {
            out.push((e.name.clone(), set));
        }
    }
    out
}

/// Sets per muscle for the last `n` weeks, oldest first; the last one ends today.
pub fn weeks(data: &Data, today: NaiveDate, n: u64) -> Vec<(NaiveDate, planner::Sets)> {
    (0..n).rev().map(|i| today - Days::new(7 * i)).map(|end| (end, planner::sets(data, today, end, 7))).collect()
}

/// One plain sentence on the session, from the numbers alone.
pub fn remark(data: &Data, id: &str) -> Option<String> {
    let s = data.sessions.get(id).filter(|s| !s.deleted)?;
    if let Some((name, set)) = records(data, id).first() {
        return Some(format!("New best on {}: {set}.", name.to_lowercase()));
    }
    s.entries.iter().find_map(|e| {
        let (v, set) = best(&e.sets)?;
        let (name, old) = (&e.name, before(data, s, &key(&e.name)));
        if let Some((r, was)) = best(&e.remembered) {
            let how = if v < r - 1e-9 { "down" } else { "up" };
            return Some(format!("{name} was {how}: you got {set} and remember doing {was}."));
        }
        let (last, was) = old.last()?;
        let how = if v < last - 1e-9 { "down from" } else if v > last + 1e-9 { "up from" } else { "level with" };
        Some(format!("{name} was {how} last time: {set}, against {was}."))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note;

    fn data(notes: &[&str]) -> Data {
        let mut d = Data::default();
        for (i, n) in notes.iter().enumerate() {
            let mut s = Session::new(n, NaiveDate::from_ymd_opt(2026, 12, 1 + i as u32).unwrap(), "t");
            s.id = i.to_string();
            d.sessions.insert(s.id.clone(), s);
        }
        d
    }

    #[test]
    fn epley_up_to_ten_reps() {
        assert_eq!(one_rm(&Set { kg: 90.0, reps: 3 }).map(f64::round), Some(99.0));
        assert_eq!(one_rm(&Set { kg: 60.0, reps: 18 }), None);
        assert_eq!(one_rm(&Set { kg: 0.0, reps: 8 }), None);
    }

    #[test]
    fn first_time_is_no_record_and_a_better_set_is() {
        let d = data(&["Bench\n80 x 7", "Bench press\n80 x 7", "Bench\n85 x 7"]);
        assert!(records(&d, "0").is_empty() && records(&d, "1").is_empty());
        assert_eq!(records(&d, "2"), [("Bench".to_string(), Set { kg: 85.0, reps: 7 })]);
        assert_eq!(history(&d, "bench").len(), 3);
        assert_eq!(lifts(&d), ["Bench"]);
    }

    #[test]
    fn remembered_sets_are_not_history() {
        let d = data(&[note::TODAY]);
        assert_eq!(history(&d, "Bench").iter().map(|h| h.2).collect::<Vec<_>>(), [Set { kg: 90.0, reps: 3 }]);
        assert_eq!(remark(&d, "0").unwrap(), "Bench was down: you got 90 × 3 and remember doing 90 × 7.");
        assert_eq!(lifts(&d), ["Bench"]);
    }

    #[test]
    fn weeks_do_not_overlap() {
        let d = data(&["Bench\n3 sets"]);
        let w = weeks(&d, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(), 3);
        assert_eq!(w.iter().map(|w| w.1.get(&crate::Muscle::Chest).copied().unwrap_or(0.0)).collect::<Vec<_>>(), [0.0, 3.0, 0.0]);
    }
}
