//! Which muscles an exercise trains, and ideas for each muscle.
use crate::{Custom, Data, Muscle, Muscle::*};

/// Every word of a rule must be in the name; the first rule that fits wins, so special cases come first.
const RULES: &[(&[&str], &[Muscle], &[Muscle])] = &[
    (&["calf"], &[Calves], &[]),
    (&["hamstring"], &[HamsGlutes], &[]),
    (&["glute"], &[HamsGlutes], &[]),
    (&["nordic"], &[HamsGlutes], &[]),
    (&["quad"], &[Quads], &[]),
    (&["front", "raise"], &[FrontDelts], &[]),
    (&["leg", "raise"], &[Abs], &[]),
    (&["knee", "raise"], &[Abs], &[]),
    (&["rear", "delt"], &[RearDelts], &[]),
    (&["reverse", "fly"], &[RearDelts], &[]),
    (&["face", "pull"], &[RearDelts], &[]),
    (&["lateral", "raise"], &[SideDelts], &[]),
    (&["side", "raise"], &[SideDelts], &[]),
    (&["upright", "row"], &[SideDelts], &[]),
    (&["leg", "curl"], &[HamsGlutes], &[]),
    (&["leg", "extension"], &[Quads], &[]),
    (&["leg", "press"], &[Quads], &[HamsGlutes]),
    (&["squat"], &[Quads], &[HamsGlutes]),
    (&["lunge"], &[Quads], &[HamsGlutes]),
    (&["hip", "thrust"], &[HamsGlutes], &[]),
    (&["romanian"], &[HamsGlutes], &[Back]),
    (&["rdl"], &[HamsGlutes], &[Back]),
    (&["deadlift"], &[Back], &[HamsGlutes]),
    (&["close", "grip", "bench"], &[Triceps], &[Chest]),
    (&["tricep"], &[Triceps], &[]),
    (&["pushdown"], &[Triceps], &[]),
    (&["skull", "crusher"], &[Triceps], &[]),
    (&["shoulder", "press"], &[FrontDelts], &[Triceps, SideDelts]),
    (&["overhead", "press"], &[FrontDelts], &[Triceps, SideDelts]),
    (&["military", "press"], &[FrontDelts], &[Triceps, SideDelts]),
    (&["arnold"], &[FrontDelts], &[Triceps, SideDelts]),
    (&["ohp"], &[FrontDelts], &[Triceps, SideDelts]),
    (&["bench"], &[Chest], &[Triceps, FrontDelts]),
    (&["chest", "press"], &[Chest], &[Triceps, FrontDelts]),
    (&["incline", "press"], &[Chest], &[Triceps, FrontDelts]),
    (&["push", "up"], &[Chest], &[Triceps, FrontDelts]),
    (&["pushup"], &[Chest], &[Triceps, FrontDelts]),
    (&["dip"], &[Chest], &[Triceps, FrontDelts]),
    (&["fly"], &[Chest], &[]),
    (&["pec", "deck"], &[Chest], &[]),
    (&["crossover"], &[Chest], &[]),
    (&["back", "extension"], &[Back], &[]),
    (&["shrug"], &[Back], &[]),
    (&["pulldown"], &[Back], &[Biceps, RearDelts]),
    (&["pull", "down"], &[Back], &[Biceps, RearDelts]),
    (&["pull", "up"], &[Back], &[Biceps, RearDelts]),
    (&["pullup"], &[Back], &[Biceps, RearDelts]),
    (&["chin", "up"], &[Back], &[Biceps, RearDelts]),
    (&["chinup"], &[Back], &[Biceps, RearDelts]),
    (&["row"], &[Back], &[Biceps, RearDelts]),
    (&["pullover"], &[Back], &[]),
    (&["bicep"], &[Biceps], &[]),
    (&["curl"], &[Biceps], &[]),
    (&["crunch"], &[Abs], &[]),
    (&["plank"], &[Abs], &[]),
    (&["sit", "up"], &[Abs], &[]),
    (&["situp"], &[Abs], &[]),
    (&["ab"], &[Abs], &[]),
];

fn word(w: &str) -> String {
    let w = w.to_lowercase();
    match w.as_str() {
        "flies" | "flyes" | "flys" | "flye" => "fly".into(),
        "calves" => "calf".into(),
        "abdominal" | "abdominals" => "ab".into(),
        _ if w.ends_with("sses") => w[..w.len() - 2].into(),
        _ if w.len() > 2 && w.ends_with('s') && !w.ends_with("ss") => w[..w.len() - 1].into(),
        _ => w,
    }
}

fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(word).collect()
}

/// The same for "Bench", "bench press" and "Barbell Bench".
pub fn key(name: &str) -> String {
    let mut w = words(name);
    if w.iter().any(|x| x == "bench") {
        w.retain(|x| x != "press" && x != "barbell");
    }
    w.join(" ")
}

pub fn find(name: &str, data: &Data) -> Option<Custom> {
    if let Some((_, c)) = data.exercises.get(&key(name)).filter(|(_, c)| !c.main.is_empty()) {
        return Some(c.clone());
    }
    let w = words(name);
    RULES.iter().find(|(need, ..)| need.iter().all(|n| w.iter().any(|x| x == n))).map(|(_, main, helps)| Custom { main: main.to_vec(), helps: helps.to_vec(), by_claude: false })
}

fn built_in(m: Muscle) -> &'static [&'static str] {
    match m {
        Chest => &["Bench press", "Incline dumbbell press", "Chest press machine", "Pec fly"],
        Back => &["Lat pulldown", "Chest-supported row", "Seated cable row", "Pull-ups"],
        SideDelts => &["Cable lateral raise", "Machine lateral raise", "Dumbbell lateral raise"],
        RearDelts => &["Reverse pec fly", "Cable face pull", "Rear delt cable fly"],
        FrontDelts => &["Shoulder press machine", "Cable front raise"],
        Biceps => &["Cable curl", "Incline dumbbell curl", "Preacher curl machine"],
        Triceps => &["Triceps pushdown", "Overhead cable extension for triceps", "Triceps dip machine"],
        Abs => &["Crunch machine", "Cable crunch", "Hanging leg raise"],
        Quads => &["Leg press", "Leg extension", "Hack squat"],
        HamsGlutes => &["Leg curl", "Romanian deadlift", "Hip thrust"],
        Calves => &["Calf raise", "Seated calf raise", "Calf press on the leg press"],
    }
}

/// Your own exercises first, newest first, then the built-in ones.
pub fn ideas(m: Muscle, data: &Data) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mine = data.live().into_iter().rev().flat_map(|s| &s.entries).filter(|e| find(&e.name, data).is_some_and(|c| c.main.contains(&m))).map(|e| e.name.clone());
    for name in mine.take(40).chain(built_in(m).iter().map(|s| s.to_string())) {
        if out.len() < 6 && !out.iter().any(|o| key(o) == key(&name)) {
            out.push(name);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_idea_trains_its_muscle() {
        for m in Muscle::ALL {
            for name in built_in(m) {
                assert_eq!(find(name, &Data::default()).map(|c| c.main), Some(vec![m]), "{name}");
            }
        }
    }

    #[test]
    fn leg_names_find_the_right_part() {
        for (name, m) in [("Single leg calf raises", Calves), ("Hamstring curl", HamsGlutes), ("Lying leg curls", HamsGlutes), ("Bulgarian split squat", Quads), ("Hanging leg raise", Abs)] {
            assert_eq!(find(name, &Data::default()).unwrap().main, [m], "{name}");
        }
    }

    #[test]
    fn names_for_the_same_exercise_match() {
        assert_eq!(key("Bench"), key("barbell bench press"));
        assert_eq!(key("Pec flies"), key("pec fly"));
        assert_ne!(key("Incline bench"), key("Bench"));
        assert!(find("Zercher something", &Data::default()).is_none());
    }
}
