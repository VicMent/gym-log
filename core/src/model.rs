use crate::{energy::Diet, food::Food};
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Muscle {
    Chest, Back, SideDelts, RearDelts, FrontDelts, Biceps, Triceps, Abs,
    /// Legs were one muscle until 28 December 2026.
    #[serde(alias = "Legs")]
    Quads,
    HamsGlutes, Calves,
}

impl Muscle {
    pub const ALL: [Muscle; 11] = [Muscle::Chest, Muscle::Back, Muscle::SideDelts, Muscle::RearDelts, Muscle::FrontDelts, Muscle::Biceps, Muscle::Triceps, Muscle::Abs, Muscle::Quads, Muscle::HamsGlutes, Muscle::Calves];
    pub const LEGS: [Muscle; 3] = [Muscle::Quads, Muscle::HamsGlutes, Muscle::Calves];

    pub fn name(self) -> &'static str {
        match self {
            Muscle::Chest => "Chest",
            Muscle::Back => "Back",
            Muscle::SideDelts => "Side delts",
            Muscle::RearDelts => "Rear delts",
            Muscle::FrontDelts => "Front delts",
            Muscle::Biceps => "Biceps",
            Muscle::Triceps => "Triceps",
            Muscle::Abs => "Abs",
            Muscle::Quads => "Quads",
            Muscle::HamsGlutes => "Hams & glutes",
            Muscle::Calves => "Calves",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority { Off, Low, Normal, High }

impl Priority {
    pub const ALL: [Priority; 4] = [Priority::Off, Priority::Low, Priority::Normal, Priority::High];

    pub fn name(self) -> &'static str {
        ["Off", "Low", "Normal", "High"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Split { PushPullLegs, UpperLower, FullBody }

impl Split {
    pub const ALL: [Split; 3] = [Split::PushPullLegs, Split::UpperLower, Split::FullBody];

    pub fn name(self) -> &'static str {
        ["Push / Pull / Legs", "Upper / Lower", "Full body"][self as usize]
    }
}

/// `kg` is 0 for bodyweight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Set { pub kg: f64, pub reps: u32 }

impl std::fmt::Display for Set {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.kg == 0.0 { write!(f, "bodyweight × {}", self.reps) } else { write!(f, "{} × {}", self.kg, self.reps) }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    #[serde(default)]
    pub sets: Vec<Set>,
    /// How many sets, when no weights were noted.
    #[serde(default)]
    pub count: u32,
    /// The other number in "1 set maybe 2", until it is answered.
    #[serde(default)]
    pub maybe: Option<u32>,
    /// "I remember doing 90 x 7": never history.
    #[serde(default)]
    pub remembered: Vec<Set>,
    #[serde(default)]
    pub by_claude: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub date: NaiveDate,
    /// Milliseconds since 1970, as is `edited`.
    pub created: i64,
    pub edited: i64,
    #[serde(default)]
    pub deleted: bool,
    pub note: String,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub comments: Vec<String>,
    #[serde(default)]
    pub feedback: Option<String>,
}

impl Session {
    pub fn new(note: &str, date: NaiveDate, device: &str) -> Session {
        let now = now();
        let (entries, comments) = crate::note::read(note);
        Session { id: format!("{now}-{device}"), date, created: now, edited: now, deleted: false, note: note.trim().into(), entries, comments, feedback: None }
    }

    /// Later than any change either device has seen, even if this clock runs behind.
    pub fn touch(&mut self) {
        self.edited = now().max(self.edited + 1);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    pub main: Vec<Muscle>,
    #[serde(default)]
    pub helps: Vec<Muscle>,
    #[serde(default)]
    pub by_claude: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub edited: i64,
    pub split: Split,
    #[serde(deserialize_with = "priorities")]
    pub priority: BTreeMap<Muscle, Priority>,
    /// Sets a week for Off, Low, Normal and High.
    pub goals: [u32; 4],
}

/// Settings from before legs were split have one priority for them, which all three get.
fn priorities<'a, D: Deserializer<'a>>(d: D) -> Result<BTreeMap<Muscle, Priority>, D::Error> {
    let mut all = BTreeMap::<Muscle, Priority>::deserialize(d)?;
    if let Some(legs) = all.get(&Muscle::Quads).copied() {
        for m in Muscle::LEGS {
            all.entry(m).or_insert(legs);
        }
    }
    Ok(all)
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { edited: 0, split: Split::PushPullLegs, priority: Muscle::LEGS.map(|m| (m, Priority::Low)).into(), goals: [0, 5, 10, 14] }
    }
}

impl Settings {
    pub fn priority(&self, m: Muscle) -> Priority {
        self.priority.get(&m).copied().unwrap_or(Priority::Normal)
    }

    pub fn goal(&self, m: Muscle) -> u32 {
        self.goals[self.priority(m) as usize]
    }

    pub fn touch(&mut self) {
        self.edited = now().max(self.edited + 1);
    }
}

/// Exercise ideas from Claude. A device asks, the server answers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ideas { pub asked: i64, pub answered: i64, pub list: Vec<String> }

/// `fat` is a percentage.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Weighing { pub kg: f64, #[serde(default)] pub fat: Option<f64> }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Data {
    pub sessions: BTreeMap<String, Session>,
    #[serde(default)]
    pub settings: Settings,
    /// Muscles of exercises the built-in list doesn't know, by `exercises::key`.
    #[serde(default)]
    pub exercises: BTreeMap<String, (i64, Custom)>,
    /// Claude's words on a finished week, by its Monday.
    #[serde(default)]
    pub summaries: BTreeMap<NaiveDate, String>,
    #[serde(default)]
    pub ideas: BTreeMap<Muscle, Ideas>,
    /// From the phone.
    #[serde(default)]
    pub steps: BTreeMap<NaiveDate, u32>,
    /// Measured at a gym, as are `visits`. For an importer to fill in; this repository has none.
    #[serde(default)]
    pub weight: BTreeMap<NaiveDate, Weighing>,
    #[serde(default)]
    pub visits: BTreeSet<NaiveDate>,
    /// Weigh-ins you typed, with when you did.
    #[serde(default)]
    pub own_weight: BTreeMap<NaiveDate, (i64, f64)>,
    #[serde(default)]
    pub diet: Diet,
    #[serde(default)]
    pub foods: BTreeMap<String, Food>,
    /// Days you ate more than is logged, with when you said so.
    #[serde(default)]
    pub ate_more: BTreeMap<NaiveDate, (i64, bool)>,
}

/// Keeps the newer of two versions. On a tie both devices must pick the same one, so the text decides.
fn newer<T: Clone + Serialize>(mine: &mut T, other: &T, stamp: impl Fn(&T) -> i64) {
    let rank = |t: &T| (stamp(t), serde_json::to_string(t).unwrap_or_default());
    if rank(other) > rank(mine) {
        *mine = other.clone();
    }
}

impl Data {
    /// Joins another device's data into this. True if anything changed.
    pub fn merge(&mut self, other: &Data) -> bool {
        let before = self.clone();
        for (id, s) in &other.sessions {
            newer(self.sessions.entry(id.clone()).or_insert_with(|| s.clone()), s, |s| s.edited);
        }
        newer(&mut self.settings, &other.settings, |s| s.edited);
        for (k, c) in &other.exercises {
            newer(self.exercises.entry(k.clone()).or_insert_with(|| c.clone()), c, |c| c.0);
        }
        for (k, t) in &other.summaries {
            newer(self.summaries.entry(*k).or_insert_with(|| t.clone()), t, |_| 0);
        }
        for (k, i) in &other.ideas {
            newer(self.ideas.entry(*k).or_insert_with(|| i.clone()), i, |i| i.asked.max(i.answered));
        }
        self.add_steps(&other.steps);
        for (k, w) in &other.weight {
            newer(self.weight.entry(*k).or_insert(*w), w, |_| 0);
        }
        self.visits.extend(&other.visits);
        newer(&mut self.diet, &other.diet, |d| d.edited);
        for (id, f) in &other.foods {
            newer(self.foods.entry(id.clone()).or_insert_with(|| f.clone()), f, |f| f.edited);
        }
        for (k, w) in &other.own_weight {
            newer(self.own_weight.entry(*k).or_insert(*w), w, |w| w.0);
        }
        for (k, m) in &other.ate_more {
            newer(self.ate_more.entry(*k).or_insert(*m), m, |m| m.0);
        }
        *self != before
    }

    /// A day's count only goes up.
    pub fn add_steps(&mut self, steps: &BTreeMap<NaiveDate, u32>) {
        for (day, n) in steps {
            let mine = self.steps.entry(*day).or_default();
            *mine = (*mine).max(*n);
        }
    }

    /// Sessions that weren't deleted, oldest first.
    pub fn live(&self) -> Vec<&Session> {
        let mut v: Vec<_> = self.sessions.values().filter(|s| !s.deleted).collect();
        v.sort_by_key(|s| (s.date, s.created));
        v
    }

    /// A session that day with the very same note.
    pub fn twin(&self, note: &str, date: NaiveDate) -> Option<&Session> {
        self.live().into_iter().find(|s| s.date == date && s.note.trim() == note.trim())
    }
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_edit_wins_and_deletes_stay() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        let mut a = Data::default();
        let s = Session::new("Bench\n80 x 7", day, "phone");
        a.sessions.insert(s.id.clone(), s.clone());
        let mut b = a.clone();
        // The laptop edits, then the phone, whose clock runs an hour behind, deletes what it got from the laptop.
        let edit = b.sessions.get_mut(&s.id).unwrap();
        edit.note = "Bench\n80 x 8".into();
        edit.edited += 3_600_000;
        assert!(a.merge(&b));
        let gone = a.sessions.get_mut(&s.id).unwrap();
        gone.deleted = true;
        gone.touch();
        b.settings.priority.insert(Muscle::Chest, Priority::High);
        b.settings.touch();
        let (mut ab, mut ba) = (a.clone(), b.clone());
        ab.merge(&b);
        ba.merge(&a);
        assert_eq!(ab, ba);
        assert!(ab.live().is_empty());
        assert_eq!(ab.settings.priority(Muscle::Chest), Priority::High);
        assert!(!ab.merge(&ba), "nothing left to change");
    }

    #[test]
    fn steps_weight_and_visits_reach_both_devices() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        let (mut phone, mut laptop) = (Data::default(), Data::default());
        phone.steps.insert(day, 9000);
        laptop.steps.insert(day, 4000);
        laptop.weight.insert(day, Weighing { kg: 80.4, fat: None });
        laptop.visits.insert(day);
        assert!(phone.merge(&laptop) && laptop.merge(&phone));
        assert_eq!(phone, laptop);
        assert_eq!((phone.steps[&day], phone.weight[&day].kg, phone.visits.len()), (9000, 80.4, 1));
    }

    #[test]
    fn food_and_goal_reach_both_devices() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        let mut phone = Data::default();
        let mut f = Food::new("Soup", day, "phone");
        f.photo = Some("abc".into());
        phone.foods.insert(f.id.clone(), f.clone());
        phone.own_weight.insert(day, (5, 80.0));
        let mut laptop = phone.clone();
        // The laptop reads it, which also drops the picture, on both.
        let g = laptop.foods.get_mut(&f.id).unwrap();
        (g.photo, g.read) = (None, true);
        g.touch();
        laptop.own_weight.insert(day, (6, 79.0));
        laptop.diet.height = Some(180.0);
        laptop.diet.touch();
        phone.ate_more.insert(day, (1, true));
        assert!(phone.merge(&laptop) && laptop.merge(&phone));
        assert_eq!(phone, laptop);
        assert!(phone.foods[&f.id].read && phone.foods[&f.id].photo.is_none() && phone.own_weight[&day].1 == 79.0);
    }

    #[test]
    fn data_from_before_legs_were_split_still_loads() {
        let old = r#"{"sessions": {}, "settings": {"edited": 5, "split": "PushPullLegs", "priority": {"Chest": "High", "Legs": "Off"}, "goals": [0, 5, 10, 14]},
            "exercises": {"zercher thing": [1, {"main": ["Legs"], "helps": ["Back"]}]}, "ideas": {"Legs": {"asked": 1, "answered": 2, "list": ["Hack squat"]}}}"#;
        let mut d: Data = serde_json::from_str(old).unwrap();
        assert!(Muscle::LEGS.iter().all(|m| d.settings.priority(*m) == Priority::Off));
        assert_eq!((d.settings.priority(Muscle::Chest), d.settings.priority(Muscle::Back)), (Priority::High, Priority::Normal));
        assert_eq!(d.exercises["zercher thing"].1.main, [Muscle::Quads]);
        // Each keeps its own priority from then on.
        d.settings.priority.insert(Muscle::Quads, Priority::High);
        let again: Data = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(again, d);
    }

    #[test]
    fn same_note_same_day_is_noticed() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        let mut d = Data::default();
        let s = Session::new("Bench\n80 x 7", day, "phone");
        d.sessions.insert(s.id.clone(), s);
        assert!(d.twin("Bench\n80 x 7\n", day).is_some());
        assert!(d.twin("Bench\n80 x 7", day.succ_opt().unwrap()).is_none());
    }
}
