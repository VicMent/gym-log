//! The gym app, the same on the laptop and the phone. Both keep all data themselves and swap it with gym-server.
mod art;
mod photo;
mod ui;

use art::{Art, FRAME, Pose};
use chrono::{Datelike, Days, NaiveDate};
use gym_core::energy::Goal;
use gym_core::food::{self, Food};
use gym_core::planner::{self, Plan};
use gym_core::store::{Shared, Store};
use gym_core::sync::{self, Status, SyncError};
use photo::Photo;
use gym_core::{Custom, Data, Muscle, Session, exercises, now, progress, today};
use rune::{App, AppSpec, TextEdit, Tx, Waker};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PHONE: bool = cfg!(target_os = "android");
const ID: &str = "local.gym";
const LOOKING: &str = "Looking for the server";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab { Today, Log, Food, Progress }

/// What the background work last had to say.
#[derive(Clone, Debug, Default, PartialEq)]
struct Info { synced: bool, sync: String, server: Status, steps: Option<String>, unpairing: Option<String> }

pub struct State {
    store: Option<Shared>,
    data: Data,
    today: NaiveDate,
    info: Arc<Mutex<Info>>,
    shown: Info,
    visible: Arc<AtomicBool>,
    nudge: Option<Sender<()>>,
    nudged: Option<Receiver<()>>,
    wake: Option<Waker>,
    /// A picture that came in, or why not.
    came: Arc<Mutex<Option<Result<String, String>>>>,
    problem: Option<String>,

    tab: Tab,
    settings: bool,
    muscle: Option<Muscle>,
    anyway: bool,
    draft: TextEdit,
    /// None is today, also after midnight.
    date: Option<NaiveDate>,
    twin: bool,
    open: Option<String>,
    editing: bool,
    edit: TextEdit,
    edit_date: NaiveDate,
    deleting: bool,
    picking: Option<String>,
    /// The session whose new record gets the trophy, until you look away.
    trophy: Option<String>,
    lift: Option<String>,
    point: Option<usize>,
    /// What you point at in the graphs of Progress: which graph, and where.
    seen: Option<(&'static str, usize)>,
    /// The weight graph shows the fat level instead.
    fat: bool,
    all_weeks: bool,
    address: TextEdit,
    pair_code: TextEdit,

    meal: TextEdit,
    photo: Option<Photo>,
    /// None is today.
    food_day: Option<NaiveDate>,
    food: Option<String>,
    fix: TextEdit,
    /// The slider while it moves.
    pace: Option<f64>,
    about: bool,
    how: bool,
    all_usual: bool,
    age: TextEdit,
    height: TextEdit,
    weight: TextEdit,

    art: Art,
    frame: usize,
    next_frame: f64,
    pose: Cell<Option<Pose>>,
    still: Cell<bool>,
}

impl State {
    fn new() -> State {
        match rune::dirs::AppDirs::new(ID) {
            Some(d) => State::open(d.data().to_path_buf()),
            None => State::with(Err("There is no folder to keep your notes in.".into())),
        }
    }

    fn open(dir: PathBuf) -> State {
        State::with(Store::open(dir).map_err(|e| format!("Your notes can't be read, so nothing is changed. {e}")))
    }

    fn with(store: Result<Store, String>) -> State {
        let (store, problem) = match store {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e)),
        };
        let local = store.as_ref().map(|s| s.local().clone()).unwrap_or_default();
        let data = store.as_ref().map(|s| s.data().clone()).unwrap_or_default();
        let (nudge, nudged) = channel();
        let photo = local.photo.as_deref().and_then(|p| Photo::open(p).ok());
        let address = local.server.clone();
        let shown = Info { sync: LOOKING.into(), ..Default::default() };
        State {
            store: store.map(|s| Arc::new(Mutex::new(s))),
            data,
            today: today(),
            info: Arc::new(Mutex::new(shown.clone())),
            shown,
            visible: Arc::new(AtomicBool::new(true)),
            nudge: Some(nudge),
            nudged: Some(nudged),
            wake: None,
            came: Arc::default(),
            problem,
            tab: Tab::Today,
            settings: false,
            muscle: None,
            anyway: false,
            draft: TextEdit::new(local.draft),
            date: None,
            twin: false,
            open: None,
            editing: false,
            edit: TextEdit::new(""),
            edit_date: today(),
            deleting: false,
            picking: None,
            trophy: None,
            lift: None,
            point: None,
            seen: None,
            fat: false,
            all_weeks: false,
            address: TextEdit::new(address),
            pair_code: TextEdit::new(""),
            meal: TextEdit::new(local.food),
            photo,
            food_day: None,
            food: None,
            fix: TextEdit::new(""),
            pace: None,
            about: false,
            how: false,
            all_usual: false,
            age: TextEdit::new(""),
            height: TextEdit::new(""),
            weight: TextEdit::new(""),
            art: Art::load(),
            frame: 0,
            next_frame: 0.0,
            pose: Cell::new(None),
            still: Cell::new(false),
        }
    }

    /// Every change goes to disk first; if that fails, nothing changes on screen but the message.
    fn change(&mut self, f: impl FnOnce(&mut Data)) -> bool {
        let Some(store) = &self.store else { return false };
        let mut s = store.lock().unwrap();
        match s.change(f) {
            Ok(()) => {
                self.data = s.data().clone();
                self.problem = None;
                if let Some(n) = &self.nudge {
                    let _ = n.send(());
                }
                true
            }
            Err(e) => {
                self.problem = Some(format!("Not saved: {e}"));
                false
            }
        }
    }

    fn keep_draft(&mut self) {
        let draft = (self.draft.text.to_string(), self.meal.text.to_string(), self.photo.as_ref().map(|p| p.jpeg.clone()));
        if let Some(s) = &self.store {
            let mut s = s.lock().unwrap();
            let l = s.local();
            if (&l.draft, &l.food, &l.photo) != (&draft.0, &draft.1, &draft.2) && let Err(e) = s.change_local(|l| (l.draft, l.food, l.photo) = draft) {
                self.problem = Some(format!("The note you're typing isn't saved yet: {e}"));
            }
        }
    }

    fn go(&mut self, tab: Tab) {
        self.tab = tab;
        self.settings = false;
        self.look_at(None);
        self.muscle = None;
        (self.point, self.seen) = (None, None);
        self.look_at_food(None);
        self.food_day = None;
        self.about = false;
    }

    fn seen_in(&self, graph: &str) -> Option<usize> {
        self.seen.filter(|x| x.0 == graph).map(|x| x.1)
    }

    fn look_at(&mut self, id: Option<String>) {
        if self.trophy != id {
            self.trophy = None;
        }
        self.open = id;
        self.editing = false;
        self.deleting = false;
        self.picking = None;
    }

    fn save_note(&mut self) {
        let note = self.draft.text.trim().to_string();
        if note.is_empty() {
            return;
        }
        let date = self.date.unwrap_or(self.today);
        if !self.twin && self.data.twin(&note, date).is_some() {
            self.twin = true;
            return;
        }
        let s = Session::new(&note, date, if PHONE { "phone" } else { "laptop" });
        let id = s.id.clone();
        if self.change(|d| { d.sessions.insert(s.id.clone(), s); }) {
            self.draft = TextEdit::new("");
            (self.date, self.twin, self.anyway) = (None, false, false);
            self.keep_draft();
            self.trophy = (!progress::records(&self.data, &id).is_empty()).then(|| id.clone());
            self.look_at(Some(id));
        }
    }

    fn start_edit(&mut self) {
        if let Some(s) = self.open.as_ref().and_then(|id| self.data.sessions.get(id)) {
            (self.edit, self.edit_date, self.editing) = (TextEdit::new(s.note.clone()), s.date, true);
        }
    }

    fn save_edit(&mut self) {
        let (note, date) = (self.edit.text.trim().to_string(), self.edit_date);
        let Some(id) = self.open.clone().filter(|_| !note.is_empty()) else { return };
        let ok = self.change(|d| {
            if let Some(s) = d.sessions.get_mut(&id) {
                if s.note != note {
                    (s.entries, s.comments) = gym_core::note::read(&note);
                    s.note = note;
                    s.feedback = None;
                }
                s.date = date;
                s.touch();
            }
        });
        self.editing = !ok;
    }

    fn delete(&mut self) {
        let Some(id) = self.open.clone() else { return };
        if self.change(|d| if let Some(s) = d.sessions.get_mut(&id) { s.deleted = true; s.touch(); }) {
            self.look_at(None);
        }
    }

    /// Answers "1 set maybe 2".
    fn answer(&mut self, entry: usize, count: u32) {
        let Some(id) = self.open.clone() else { return };
        self.change(|d| {
            if let Some(s) = d.sessions.get_mut(&id) && let Some(e) = s.entries.get_mut(entry) {
                (e.count, e.maybe) = (count, None);
                s.touch();
            }
        });
    }

    /// Takes back an exercise that Claude added.
    fn undo(&mut self, entry: usize) {
        let Some(id) = self.open.clone() else { return };
        self.change(|d| {
            if let Some(s) = d.sessions.get_mut(&id) && s.entries.get(entry).is_some_and(|e| e.by_claude) {
                s.entries.remove(entry);
                s.touch();
            }
        });
    }

    fn toggle(&mut self, exercise: &str, m: Muscle) {
        self.change(|d| {
            let mut c = exercises::find(exercise, d).unwrap_or_default();
            if c.main.contains(&m) {
                c.main.retain(|x| *x != m);
            } else {
                c.main.push(m);
                c.helps.retain(|x| *x != m);
            }
            let k = exercises::key(exercise);
            let at = d.exercises.get(&k).map_or(0, |e| e.0);
            d.exercises.insert(k, (now().max(at + 1), Custom { by_claude: false, ..c }));
        });
    }

    fn look_at_food(&mut self, id: Option<String>) {
        (self.food, self.fix, self.deleting) = (id, TextEdit::new(""), false);
    }

    fn save_food(&mut self) {
        let mut f = Food::new(&self.meal.text, self.food_day.unwrap_or(self.today), if PHONE { "phone" } else { "laptop" });
        f.photo = self.photo.as_ref().map(|p| p.jpeg.clone());
        if f.note.is_empty() && f.photo.is_none() {
            return;
        }
        food::fill(&self.data, &mut f);
        if self.change(|d| { d.foods.insert(f.id.clone(), f); }) {
            (self.meal, self.photo) = (TextEdit::new(""), None);
            self.keep_draft();
        }
    }

    /// Logs an earlier food once more, which needs no Claude.
    fn again(&mut self, id: &str) {
        let Some(old) = self.data.foods.get(id) else { return };
        let mut f = Food::new(&old.note, self.food_day.unwrap_or(self.today), if PHONE { "phone" } else { "laptop" });
        (f.items, f.assumed, f.times, f.read) = (old.items.clone(), old.assumed.clone(), old.times, true);
        self.change(|d| { d.foods.insert(f.id.clone(), f); });
    }

    fn change_food(&mut self, f: impl FnOnce(&mut Food)) -> bool {
        let Some(id) = self.food.clone() else { return false };
        self.change(|d| if let Some(x) = d.foods.get_mut(&id) { f(x); x.touch(); })
    }

    fn correct(&mut self) {
        let fix = self.fix.text.trim().to_string();
        if !fix.is_empty() && self.change_food(|f| (f.fix, f.read) = (Some(fix), false)) {
            self.fix = TextEdit::new("");
        }
    }

    fn remove_food(&mut self) {
        // The picture goes too.
        if self.change_food(|f| (f.deleted, f.photo) = (true, None)) {
            self.look_at_food(None);
        }
    }

    fn ate_more(&mut self, day: NaiveDate) {
        self.change(|d| { let (at, on) = d.ate_more.get(&day).copied().unwrap_or_default(); d.ate_more.insert(day, (now().max(at + 1), !on)); });
    }

    fn set_goal(&mut self, goal: Goal) {
        self.pace = None;
        self.change(|d| { d.diet.goal = goal; d.diet.touch(); });
    }

    fn set_pace(&mut self, pace: f64) {
        self.pace = None;
        self.change(|d| { d.diet.pace[d.diet.goal as usize] = pace; d.diet.touch(); });
    }

    fn open_about(&mut self) {
        let d = &self.data.diet;
        self.age = TextEdit::new(d.born.map_or(String::new(), |b| (self.today.year() - b).to_string()));
        self.height = TextEdit::new(d.height.map_or(String::new(), |h| h.to_string()));
        self.weight = TextEdit::new("");
        self.about = true;
    }

    fn save_about(&mut self) {
        let number = |t: &TextEdit, lo: f64, hi: f64| t.text.trim().replace(',', ".").parse::<f64>().ok().filter(|n| (lo..=hi).contains(n));
        let (Some(age), Some(height)) = (number(&self.age, 10.0, 110.0), number(&self.height, 120.0, 230.0)) else {
            self.problem = Some("Fill in your age in years and your height in centimetres.".into());
            return;
        };
        if self.data.diet.male.is_none() {
            self.problem = Some("Pick male or female, the formulas need it.".into());
            return;
        }
        let weight = number(&self.weight, 30.0, 350.0);
        if weight.is_none() && !self.weight.text.trim().is_empty() {
            self.problem = Some("That weight isn't in kilos.".into());
            return;
        }
        let today = self.today;
        self.about = !self.change(|d| {
            (d.diet.born, d.diet.height) = (Some(today.year() - age as i32), Some(height));
            d.diet.touch();
            if let Some(kg) = weight {
                let at = d.own_weight.get(&today).map_or(0, |w| w.0);
                d.own_weight.insert(today, (now().max(at + 1), kg));
            }
        });
    }

    fn take(&mut self, photo: Result<String, String>) {
        match photo.and_then(|p| Photo::open(&p)) {
            Ok(p) => (self.photo, self.problem) = (Some(p), None),
            Err(e) => self.problem = Some(e),
        }
        self.keep_draft();
    }

    /// Phone: GymActivity.kt opens the camera or the gallery, and leaves a small picture.
    fn ask_photo(&mut self, from: &str) {
        self.keep_draft();
        if let Some(files) = files() && let Err(e) = std::fs::write(files.join("photo.ask"), from) {
            self.problem = Some(format!("The camera can't be opened: {e}"));
        }
    }

    /// Laptop: a picture file you chose or dropped.
    fn load_photo(&mut self, path: PathBuf) {
        let (came, wake) = (self.came.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let p = std::fs::read(path).map_err(|e| format!("That picture can't be read: {e}")).and_then(|b| photo::shrink(&b));
            *came.lock().unwrap() = Some(p);
            if let Some(w) = wake { w() }
        });
    }

    fn ask_ideas(&mut self, m: Muscle) {
        self.change(|d| { let i = d.ideas.entry(m).or_default(); i.asked = now().max(i.answered + 1); });
    }

    fn pair(&mut self) {
        let (Some(store), Some(addr)) = (self.store.clone(), sync::address(&self.address.text)) else {
            self.problem = Some("That isn't an address. It looks like 100.1.2.3.".into());
            return;
        };
        let (typed, code) = (self.address.text.trim().to_string(), self.pair_code.text.to_string());
        let (info, wake, nudge) = (self.info.clone(), self.wake.clone(), self.nudge.clone());
        self.pair_code = TextEdit::new("");
        self.problem = None;
        info.lock().unwrap().sync = "Pairing".into();
        std::thread::spawn(move || {
            let said = match sync::pair(addr, &code) {
                Ok(token) => match store.lock().unwrap().change_local(|l| (l.server, l.token) = (typed, Some(token))) {
                    Ok(()) => "Paired".into(),
                    Err(e) => format!("Pairing wasn't saved: {e}"),
                },
                Err(SyncError::Refused) => "That code isn't right. Check it again, it may have changed.".into(),
                Err(SyncError::Offline) => "The server can't be reached. Is it on, and is this device in the same network?".into(),
                Err(SyncError::Broken(e)) => format!("Pairing didn't work: {e}"),
            };
            info.lock().unwrap().sync = said;
            if let Some(w) = wake { w() }
            if let Some(n) = nudge { let _ = n.send(()); }
        });
    }

    /// Asks the server something apart from the swaps, once.
    fn tell_server(&mut self, failed: &'static str, f: impl FnOnce(SocketAddr, &str) -> Result<(), SyncError> + Send + 'static) {
        let Some(local) = self.store.as_ref().map(|s| s.lock().unwrap().local().clone()) else { return };
        let (Some(addr), Some(token)) = (sync::address(&local.server), local.token) else { return };
        let (info, wake, nudge) = (self.info.clone(), self.wake.clone(), self.nudge.clone());
        std::thread::spawn(move || {
            match f(addr, &token) {
                Ok(()) => if let Some(n) = nudge { let _ = n.send(()); },
                Err(_) => info.lock().unwrap().unpairing = Some(failed.into()),
            }
            if let Some(w) = wake { w() }
        });
    }

    fn unpair_others(&mut self) {
        self.tell_server("The other devices are still paired: the server can't be reached", sync::unpair_others);
    }

    fn paired(&self) -> bool {
        self.store.as_ref().is_some_and(|s| s.lock().unwrap().local().token.is_some())
    }

    /// Today's plan, or tomorrow's once you've trained today.
    fn plan(&self) -> (bool, Plan) {
        let trained = self.data.live().iter().any(|s| s.date >= self.today && !s.entries.is_empty());
        (trained, planner::plan(&self.data, if trained { self.today + Days::new(1) } else { self.today }, self.anyway))
    }
}

fn setup(s: &mut State, wake: Waker) {
    s.wake = Some(wake.clone());
    // Drawing a picture or running a test must not listen, sync or ask Claude.
    if !PHONE && std::env::args().len() > 1 {
        return;
    }
    let (Some(store), Some(nudged)) = (s.store.clone(), s.nudged.take()) else { return };
    let (info, visible, came) = (s.info.clone(), s.visible.clone(), s.came.clone());
    std::thread::spawn(move || keep_synced(store, info, came, visible, nudged, wake));
}

fn say(info: &Mutex<Info>, synced: bool, what: &str) {
    let mut i = info.lock().unwrap();
    (i.synced, i.sync) = (synced, what.into());
    if !synced {
        i.server.claude = None;
    }
}

fn keep_synced(store: Shared, info: Arc<Mutex<Info>>, came: Arc<Mutex<Option<Result<String, String>>>>, visible: Arc<AtomicBool>, nudged: Receiver<()>, wake: Waker) {
    let mut changed = false;
    loop {
        if PHONE {
            read_steps(&store, &info, &wake);
            // It is there before the app is back on screen, which also starts this round.
            if let Some(p) = files().and_then(|f| photo::collect(&f)) {
                *came.lock().unwrap() = Some(p);
                wake();
            }
        }
        if changed || visible.load(Ordering::Relaxed) {
            let local = store.lock().unwrap().local().clone();
            if let (Some(token), Some(addr)) = (&local.token, sync::address(&local.server)) {
                match sync::swap(&store, addr, token) {
                    Ok(status) => {
                        info.lock().unwrap().server = status;
                        say(&info, true, "Synced with the server");
                    }
                    Err(SyncError::Offline) => say(&info, false, "The server can't be reached. Your notes are safe here"),
                    Err(SyncError::Refused) => say(&info, false, "Not paired any more. Pair again in Settings"),
                    Err(SyncError::Broken(e)) => say(&info, false, &format!("Sync didn't work: {e}")),
                }
                wake();
            }
        }
        // After a change at once, otherwise every few seconds.
        changed = nudged.recv_timeout(Duration::from_secs(4)).is_ok();
        while nudged.try_recv().is_ok() {}
    }
}

/// Where GymActivity.kt and this side leave things for each other: `files`, our data is in `files/data/local.gym`.
fn files() -> Option<PathBuf> {
    Some(rune::dirs::AppDirs::new(ID)?.data().ancestors().nth(2)?.into())
}

/// What GymActivity.kt found in Health Connect.
fn read_steps(store: &Shared, info: &Mutex<Info>, wake: &Waker) {
    let Some(file) = files().map(|f| f.join("steps.json")) else { return };
    // Not there until Android has asked you.
    let Ok(text) = std::fs::read_to_string(file) else { return };
    let problem = match steps(&text) {
        Ok(new) => store.lock().unwrap().change(|d| d.add_steps(&new)).err().map(|e| format!("Steps weren't saved: {e}")),
        Err(e) => Some(e),
    };
    let mut i = info.lock().unwrap();
    if i.steps != problem {
        i.steps = problem;
        wake();
    }
}

fn steps(text: &str) -> Result<BTreeMap<NaiveDate, u32>, String> {
    #[derive(serde::Deserialize)]
    struct Found { #[serde(default)] steps: BTreeMap<NaiveDate, u32>, problem: Option<String> }
    let f: Found = serde_json::from_str(text).map_err(|e| format!("Steps can't be read: {e}"))?;
    f.problem.map_or(Ok(f.steps), Err)
}

fn poll(s: &mut State, time: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let mut set = |old: &mut dyn FnMut() -> bool| changed |= old();
    let info = s.info.lock().unwrap().clone();
    set(&mut || std::mem::replace(&mut s.shown, info.clone()) != info);
    let day = today();
    set(&mut || std::mem::replace(&mut s.today, day) != day);
    let came = s.came.lock().unwrap().take();
    if let Some(p) = came {
        s.take(p);
        changed = true;
    }
    if let Some(store) = &s.store {
        let store = store.lock().unwrap();
        if *store.data() != s.data {
            s.data = store.data().clone();
            changed = true;
        }
    }
    if let Some(pose) = s.pose.get().filter(|_| !s.still.get() && tx.window_visible()) {
        if time >= s.next_frame {
            s.frame = (s.frame + 1) % art::FRAMES;
            s.next_frame = time + FRAME;
            s.art.pose(pose, s.frame);
        }
        tx.wake_at(s.next_frame);
    }
    changed
}

fn visibility(s: &mut State, on: bool, tx: &mut Tx) {
    s.visible.store(on, Ordering::Relaxed);
    if on {
        if let Some(n) = &s.nudge {
            let _ = n.send(());
        }
        tx.wake_after(Duration::ZERO);
    } else {
        s.keep_draft();
    }
}

/// Screens to draw to a picture with `gym --scene <name> --snap out.png`.
const SCENES: &[(&str, fn(&mut State))] = &[
    ("log", |s| s.go(Tab::Log)),
    ("long", |s| { s.go(Tab::Log); s.draft = TextEdit::new(include_str!("../../core/src/sample-note.txt")) }),
    ("session", |s| { s.go(Tab::Log); let last = s.data.live().last().map(|x| x.id.clone()); s.trophy = last.clone(); s.look_at(last) }),
    ("progress", |s| s.go(Tab::Progress)),
    ("body", |s| {
        // Example numbers: without the store they can't be saved, or be replaced by yours.
        s.store = None;
        let t = s.today;
        // One day the phone stayed at home.
        s.data.steps = (0..28).map(|i| (t - Days::new(i), if i == 9 { 700 } else { 9000 - i as u32 % 7 * 921 })).collect();
        s.data.visits = (0..30).map(|i| t - Days::new(i * 3 + i % 2)).collect();
        s.data.weight = (0..20).map(|i| (t - Days::new(i * 11), gym_core::Weighing { kg: 80.4 + (i as f64 * 0.7).sin(), fat: Some(15.0 + (i % 3) as f64) })).collect();
        s.go(Tab::Progress);
        (s.fat, s.seen) = (true, Some(("weight", 12)));
    }),
    ("food", |s| s.go(Tab::Food)),
    ("eaten", |s| { example_food(s); s.go(Tab::Food); }),
    ("cut", |s| { example_food(s); s.go(Tab::Food); (s.data.diet.goal, s.how) = (Goal::Cut, true); s.data.diet.pace[0] = 0.9; s.food = s.data.foods.keys().next_back().cloned(); }),
    ("settings", |s| s.settings = true),
];

/// Made-up numbers, never saved.
fn example_food(s: &mut State) {
    s.store = None;
    let t = s.today;
    (s.data.diet.born, s.data.diet.height, s.data.diet.male) = (Some(t.year() - 28), Some(182.0), Some(true));
    s.data.weight = (0..6).map(|i| (t - Days::new(i * 7), gym_core::Weighing { kg: 84.0 + i as f64 * 0.1, fat: Some(18.0) })).collect();
    s.data.steps = (0..14).map(|i| (t - Days::new(i), 8200)).collect();
    s.data.visits = (0..9).map(|i| t - Days::new(i * 3)).collect();
    let mut add = |ago: u64, n: &str, kcal: f64, protein: f64, carbs: f64, fat: f64| {
        let mut f = Food::new(n, t - Days::new(ago), &format!("{:03}", s.data.foods.len()));
        f.read = kcal > 0.0;
        if f.read {
            (f.items, f.assumed) = (vec![food::Item { name: n.into(), kcal, protein, carbs, fat }], "1 tbsp olive oil".into());
        }
        s.data.foods.insert(f.id.clone(), f);
    };
    for (ago, kcal) in [(6, 2710.0), (5, 2480.0), (3, 2890.0), (2, 640.0), (1, 2550.0)] {
        add(ago, "A day of food", kcal, kcal * 0.07, kcal * 0.11, kcal * 0.03);
    }
    add(0, "500 g kwark with oats and a banana", 588.0, 68.0, 62.0, 5.0);
    add(0, "Lasagne at mum's, big plate", 0.0, 0.0, 0.0, 0.0);
    add(0, "Chicken, 250 g rice and broccoli", 664.0, 53.0, 71.0, 18.0);
}

pub fn start() {
    // Drawing to a picture takes arguments and may run beside the open window.
    if !PHONE && std::env::args().len() == 1 && !rune::single_instance(ID) {
        return;
    }
    let spec = AppSpec::<State> {
        min_size: Some((380.0, 560.0)),
        setup: Some(setup),
        poll: Some(poll),
        scenes: SCENES,
        fonts: ui::FONTS,
        families: ("Barlow", "Barlow"),
        ..AppSpec::new("Gym", (1180.0, 860.0), State::new, ui::view)
    };
    App::new(spec).on_visibility(visibility).on_close(|s, _| s.keep_draft()).run();
}

rune::android_main!(start);

#[cfg(test)]
mod tests;
