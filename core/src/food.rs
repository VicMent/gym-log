//! What you ate. Whatever can be known without Claude is.
use crate::Data;
use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Grams, for the amount eaten.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item { pub name: String, pub kcal: f64, pub protein: f64, pub carbs: f64, pub fat: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Food {
    pub id: String,
    pub date: NaiveDate,
    /// Milliseconds since 1970, as is `edited`.
    pub created: i64,
    pub edited: i64,
    #[serde(default)]
    pub deleted: bool,
    pub note: String,
    /// A small JPEG in base64, only until it is read.
    #[serde(default)]
    pub photo: Option<String>,
    /// Nothing left to ask Claude.
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub items: Vec<Item>,
    /// What Claude had to guess.
    #[serde(default)]
    pub assumed: String,
    /// Your correction, until Claude has used it.
    #[serde(default)]
    pub fix: Option<String>,
    /// Half of it, or two of them.
    #[serde(default = "once")]
    pub times: f64,
}

fn once() -> f64 {
    1.0
}

impl Food {
    pub fn new(note: &str, date: NaiveDate, device: &str) -> Food {
        let now = crate::now();
        Food { id: format!("{now}-{device}"), date, created: now, edited: now, deleted: false, note: note.trim().into(), photo: None, read: false, items: vec![], assumed: String::new(), fix: None, times: 1.0 }
    }

    pub fn touch(&mut self) {
        self.edited = crate::now().max(self.edited + 1);
    }

    pub fn title(&self) -> String {
        let names = self.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ");
        match (self.note.is_empty(), names.is_empty()) {
            (false, _) => self.note.split_whitespace().collect::<Vec<_>>().join(" "),
            (_, false) => names,
            _ => "Picture".into(),
        }
    }

    pub fn total(&self) -> Item {
        self.items.iter().fold(Item::default(), |a, i| Item { name: String::new(), kcal: a.kcal + i.kcal * self.times, protein: a.protein + i.protein * self.times, carbs: a.carbs + i.carbs * self.times, fat: a.fat + i.fat * self.times })
    }
}

/// One day's food.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eaten { pub kcal: f64, pub protein: f64, pub carbs: f64, pub fat: f64, pub waiting: usize, pub more: bool }

impl Eaten {
    /// Whether it can stand for a whole day of eating.
    pub fn complete(&self, burned: f64) -> bool {
        !self.more && self.waiting == 0 && self.kcal >= burned / 2.0
    }
}

/// Every day that has food on it, oldest first.
pub fn days(d: &Data, from: NaiveDate, to: NaiveDate) -> BTreeMap<NaiveDate, Eaten> {
    let mut out: BTreeMap<NaiveDate, Eaten> = BTreeMap::new();
    for f in d.foods.values().filter(|f| !f.deleted && f.date >= from && f.date <= to) {
        let (e, t) = (out.entry(f.date).or_default(), f.total());
        *e = Eaten { kcal: e.kcal + t.kcal, protein: e.protein + t.protein, carbs: e.carbs + t.carbs, fat: e.fat + t.fat, waiting: e.waiting + !f.read as usize, more: d.ate_more.get(&f.date).is_some_and(|m| m.1) };
    }
    out
}

/// That day's food, oldest first.
pub fn on(d: &Data, day: NaiveDate) -> Vec<&Food> {
    let mut v: Vec<_> = d.foods.values().filter(|f| !f.deleted && f.date == day).collect();
    v.sort_by_key(|f| f.created);
    v
}

fn key(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The last two months' foods to log again with one tap, most eaten first.
pub fn usual(d: &Data, today: NaiveDate) -> Vec<&Food> {
    let mut by: BTreeMap<String, (usize, &Food)> = BTreeMap::new();
    for f in d.foods.values().filter(|f| !f.deleted && f.read && !f.items.is_empty() && f.date + Days::new(60) > today) {
        let e = by.entry(key(&f.title())).or_insert((0, f));
        e.0 += 1;
        if f.edited > e.1.edited {
            e.1 = f;
        }
    }
    let mut v: Vec<_> = by.into_values().collect();
    v.sort_by_key(|(n, f)| std::cmp::Reverse((*n, f.created)));
    v.into_iter().map(|x| x.1).collect()
}

/// Fills in a new food without Claude if that is possible: you gave the numbers, or ate the very same before.
pub fn fill(d: &Data, f: &mut Food) {
    if f.photo.is_some() || f.note.is_empty() {
        return;
    }
    if let Some(i) = numbers(&f.note) {
        f.assumed = if i.carbs == 0.0 && i.fat == 0.0 { "Your own numbers, without carbs and fat".into() } else { "Your own numbers".into() };
        (f.items, f.read) = (vec![i], true);
    } else if let Some(same) = d.foods.values().filter(|o| !o.deleted && o.read && !o.items.is_empty() && key(&o.note) == key(&f.note)).max_by_key(|o| o.edited) {
        (f.items, f.assumed, f.read) = (same.items.clone(), same.assumed.clone(), true);
    }
}

/// "Protein bar 217 kcal 21 protein": only when it says both, once. Anything less clear is for Claude.
fn numbers(note: &str) -> Option<Item> {
    let text = note.to_lowercase().replace(',', ".");
    let mut words: Vec<String> = vec![];
    // "21g" and "217kcal" are a number and a word.
    for w in text.split(|c: char| c.is_whitespace() || c == ':' || c == ';' || c == '/') {
        let at = w.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(w.len());
        words.extend([&w[..at], w[at..].trim_matches(|c: char| !c.is_alphanumeric())].into_iter().filter(|w| !w.is_empty()).map(String::from));
    }
    words.retain(|w| !matches!(w.as_str(), "g" | "gr" | "gram" | "grams" | "of"));
    if words.iter().any(|w| matches!(w.as_str(), "each" | "per" | "stuk")) {
        return None;
    }
    // Either every number stands before its word, or every number after it. None: not there. Some(Err): there twice.
    let find = |names: &[&str], after: bool| -> Option<Result<f64, ()>> {
        let mut found = (0..words.len()).filter(|i| names.contains(&words[*i].as_str())).filter_map(|i| words.get(if after { i + 1 } else { i.checked_sub(1)? })?.parse::<f64>().ok());
        let n = found.next()?;
        Some(if found.next().is_some() { Err(()) } else { Ok(n) })
    };
    [false, true].into_iter().find_map(|after| {
        let kcal = find(&["kcal", "cal", "calories", "calorieën"], after)?.ok()?;
        let protein = find(&["protein", "proteins", "eiwit", "eiwitten"], after)?.ok()?;
        let carbs = find(&["carbs", "carb", "koolhydraten"], after).unwrap_or(Ok(0.0)).ok()?;
        let fat = find(&["fat", "vet", "vetten"], after).unwrap_or(Ok(0.0)).ok()?;
        let fits = (1.0..=5000.0).contains(&kcal) && protein * 4.0 + carbs * 4.0 + fat * 9.0 <= kcal * 1.25 + 20.0;
        fits.then(|| Item { name: note.trim().chars().take(80).collect(), kcal, protein, carbs, fat })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn item(kcal: f64) -> Item {
        Item { name: "Oats".into(), kcal, protein: 10.0, ..Default::default() }
    }

    fn add(data: &mut Data, note: &str, day: u32, kcal: Option<f64>) -> String {
        let mut f = Food::new(note, d(day), &data.foods.len().to_string());
        if let Some(k) = kcal {
            (f.items, f.read) = (vec![item(k)], true);
        }
        let id = f.id.clone();
        data.foods.insert(id.clone(), f);
        id
    }

    #[test]
    fn your_own_numbers_need_no_claude() {
        for (note, want) in [
            ("Protein bar 217 kcal 21 protein", (217.0, 21.0, 0.0, 0.0)),
            ("Reep: 217kcal, 21g eiwit, 17g koolhydraten, 7,5g vet", (217.0, 21.0, 17.0, 7.5)),
            ("Shake kcal 120 protein 24", (120.0, 24.0, 0.0, 0.0)),
        ] {
            let i = numbers(note).unwrap_or_else(|| panic!("{note}"));
            assert_eq!((i.kcal, i.protein, i.carbs, i.fat), want, "{note}");
        }
        for unclear in ["2 eggs and bread", "Bar 217 kcal", "Bar 217 kcal 21 protein and shake 120 kcal 24 protein", "Bar 100 kcal 90 protein", "2 bars 217 kcal 21 protein each", "protein bar", "kcal protein"] {
            assert_eq!(numbers(unclear), None, "{unclear}");
        }
    }

    #[test]
    fn the_same_note_is_only_asked_once() {
        let mut data = Data::default();
        add(&mut data, "Oats with milk", 26, Some(400.0));
        let mut f = Food::new(" oats  with MILK\n", d(27), "t");
        fill(&data, &mut f);
        assert!(f.read && f.items == [item(400.0)]);
        let mut other = Food::new("Oats with water", d(27), "t");
        fill(&data, &mut other);
        assert!(!other.read);
        // A picture shows something the note doesn't say.
        let mut pic = Food::new("Oats with milk", d(27), "t");
        pic.photo = Some("x".into());
        fill(&data, &mut pic);
        assert!(!pic.read);
    }

    #[test]
    fn adds_up_a_day() {
        let mut data = Data::default();
        let half = add(&mut data, "Oats", 27, Some(400.0));
        data.foods.get_mut(&half).unwrap().times = 0.5;
        add(&mut data, "Soup", 27, Some(1300.0));
        let gone = add(&mut data, "Cake", 27, Some(900.0));
        data.foods.get_mut(&gone).unwrap().deleted = true;
        let e = days(&data, d(27), d(27))[&d(27)];
        assert_eq!((e.kcal, e.protein, e.waiting), (1500.0, 15.0, 0));
        assert!(e.complete(3000.0) && !e.complete(3100.0));
        data.ate_more.insert(d(27), (1, true));
        assert!(!days(&data, d(27), d(27))[&d(27)].complete(3000.0));
        data.ate_more.clear();
        add(&mut data, "Something", 27, None);
        assert!(!days(&data, d(27), d(27))[&d(27)].complete(3000.0), "not while something is unread");
    }

    #[test]
    fn what_you_eat_most_comes_first() {
        let mut data = Data::default();
        for (note, day) in [("Oats", 20), ("Soup", 21), ("oats", 22), ("Old", 1)] {
            add(&mut data, note, day, Some(400.0));
        }
        let u: Vec<String> = usual(&data, d(28)).iter().map(|f| f.title().to_lowercase()).collect();
        assert_eq!((u[0].as_str(), u.len()), ("oats", 3));
        assert_eq!(usual(&data, d(28) + Days::new(60)).len(), 0);
    }
}
