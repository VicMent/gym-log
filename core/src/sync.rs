//! The phone and laptop swap all data with the server, one JSON line each way, over a VPN such as Tailscale (which encrypts it).
use crate::{Data, store::{Shared, Store}};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const PORT: u16 = 47822;
/// shortcut: a change sends everything, which is fine for years of notes and food. Pictures waiting for Claude
/// are about 100 kB each, so a holiday's worth fits too.
const LIMIT: u64 = 64 << 20;
const WRONG_CODES: u32 = 5;

#[derive(Debug, PartialEq)]
pub enum SyncError {
    /// The server is off, or the VPN is.
    Offline,
    /// Wrong code, or no longer paired.
    Refused,
    Broken(String),
}

impl From<io::Error> for SyncError {
    fn from(e: io::Error) -> SyncError {
        use io::ErrorKind::*;
        match e.kind() {
            ConnectionRefused | TimedOut | WouldBlock | NetworkUnreachable | HostUnreachable | NetworkDown | ConnectionReset | ConnectionAborted | NotConnected | AddrNotAvailable => SyncError::Offline,
            _ => SyncError::Broken(e.to_string()),
        }
    }
}

#[derive(Serialize, Deserialize)]
enum Question {
    Pair(String),
    Same { token: String, digest: String },
    Swap { token: String, data: Data },
    /// Every device but the one that asks.
    UnpairOthers { token: String },
}

/// What the server has to say on every screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub claude: Option<String>,
    /// Pairs the next device.
    pub code: String,
}

#[derive(Serialize, Deserialize)]
enum Answer { Paired(String), Same { same: bool, status: Status }, Data(Data), Done, Refused, Failed(String) }

fn send(mut to: &TcpStream, v: &impl Serialize) -> io::Result<()> {
    let mut b = serde_json::to_vec(v)?;
    b.push(b'\n');
    to.write_all(&b)
}

fn receive<T: for<'a> Deserialize<'a>>(from: &TcpStream) -> io::Result<T> {
    let mut line = String::new();
    BufReader::new(from.take(LIMIT)).read_line(&mut line)?;
    if line.is_empty() {
        return Err(io::ErrorKind::ConnectionReset.into());
    }
    Ok(serde_json::from_str(&line)?)
}

fn limit(s: &TcpStream) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(8)))?;
    s.set_write_timeout(Some(Duration::from_secs(8)))
}

/// The answers that mean the same whatever was asked are errors here.
fn ask(server: SocketAddr, q: &Question) -> Result<Answer, SyncError> {
    let s = TcpStream::connect_timeout(&server, Duration::from_secs(3))?;
    limit(&s)?;
    send(&s, q)?;
    match receive(&s)? {
        Answer::Refused => Err(SyncError::Refused),
        Answer::Failed(e) => Err(SyncError::Broken(e)),
        a => Ok(a),
    }
}

/// "100.1.2.3" or "100.1.2.3:4000".
pub fn address(s: &str) -> Option<SocketAddr> {
    let s = s.trim();
    s.parse().ok().or_else(|| s.parse::<IpAddr>().ok().map(|ip| (ip, PORT).into()))
}

fn unexpected<T>() -> Result<T, SyncError> {
    Err(SyncError::Broken("Unexpected answer".into()))
}

/// Trades the server's code for a key.
pub fn pair(server: SocketAddr, code: &str) -> Result<String, SyncError> {
    match ask(server, &Question::Pair(code.trim().into()))? {
        Answer::Paired(token) => Ok(token),
        _ => unexpected(),
    }
}

pub fn unpair_others(server: SocketAddr, token: &str) -> Result<(), SyncError> {
    ask(server, &Question::UnpairOthers { token: token.into() }).map(|_| ())
}

fn digest(d: &Data) -> String {
    Sha256::digest(serde_json::to_vec(d).unwrap_or_default()).iter().map(|b| format!("{b:02x}")).collect()
}

/// One full swap, unless both already have the same, which is nearly always.
pub fn swap(store: &Shared, server: SocketAddr, token: &str) -> Result<Status, SyncError> {
    let data = store.lock().unwrap().data().clone();
    let Answer::Same { same, status } = ask(server, &Question::Same { token: token.into(), digest: digest(&data) })? else { return unexpected() };
    if !same {
        let Answer::Data(theirs) = ask(server, &Question::Swap { token: token.into(), data })? else { return unexpected() };
        store.lock().unwrap().change(|d| { d.merge(&theirs); })?;
    }
    Ok(status)
}

/// Server: the code to type into a new device. It changes once used, or after five wrong tries.
pub struct Code { pub now: String, wrong: u32 }

pub type SharedCode = Arc<Mutex<Code>>;

impl Code {
    pub fn new() -> Code {
        let mut b = [0; 8];
        getrandom::fill(&mut b).expect("the system has random numbers");
        let now = format!("{:06}", u64::from_le_bytes(b) % 1_000_000);
        // The first device has no other place to read it than the server's log.
        println!("code to pair: {now}");
        Code { now, wrong: 0 }
    }
}

impl Default for Code {
    fn default() -> Code {
        Code::new()
    }
}

fn token() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("the system has random numbers");
    b.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Server {
    pub store: Shared,
    pub code: SharedCode,
    /// `claude` of it; the code is filled in when asked.
    pub said: Mutex<Status>,
}

impl Server {
    pub fn new(store: Store) -> Arc<Server> {
        Arc::new(Server { store: Arc::new(Mutex::new(store)), code: SharedCode::default(), said: Mutex::default() })
    }

    fn reply(&self, q: Question) -> Answer {
        let failed = |e: io::Error| Answer::Failed(e.to_string());
        let token = match &q {
            Question::Pair(typed) => {
                let mut c = self.code.lock().unwrap();
                if *typed != c.now {
                    c.wrong += 1;
                    if c.wrong >= WRONG_CODES {
                        *c = Code::new();
                    }
                    return Answer::Refused;
                }
                let t = token();
                return match self.store.lock().unwrap().change_local(|l| l.paired.push(t.clone())) {
                    Ok(()) => { *c = Code::new(); Answer::Paired(t) }
                    Err(e) => failed(e),
                };
            }
            Question::Same { token, .. } | Question::Swap { token, .. } | Question::UnpairOthers { token } => token.clone(),
        };
        let code = self.code.lock().unwrap().now.clone();
        let mut s = self.store.lock().unwrap();
        if !s.local().paired.contains(&token) {
            return Answer::Refused;
        }
        match q {
            Question::Pair(_) => Answer::Refused,
            Question::Same { digest: theirs, .. } => Answer::Same { same: digest(s.data()) == theirs, status: Status { code, ..self.said.lock().unwrap().clone() } },
            Question::Swap { data, .. } => match s.change(|d| { d.merge(&data); }) {
                Ok(()) => Answer::Data(s.data().clone()),
                Err(e) => failed(e),
            },
            Question::UnpairOthers { token } => s.change_local(|l| l.paired = vec![token]).map_or_else(failed, |()| Answer::Done),
        }
    }
}

/// Answers every device on its own thread, so one that falls asleep halfway doesn't hold up the other.
pub fn serve(server: Arc<Server>, l: TcpListener) {
    for s in l.incoming().flatten() {
        let server = server.clone();
        std::thread::spawn(move || -> io::Result<()> {
            limit(&s)?;
            send(&s, &server.reply(receive(&s)?))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Session, store::temp, today};

    fn store(name: &str) -> Shared {
        Arc::new(Mutex::new(Store::open(temp(name)).unwrap()))
    }

    fn add(s: &Shared, note: &str, device: &str) {
        s.lock().unwrap().change(|d| { let n = Session::new(note, today(), device); d.sessions.insert(n.id.clone(), n); }).unwrap();
    }

    fn laptop(name: &str) -> (Shared, SharedCode, SocketAddr) {
        let (s, addr) = server(name);
        (s.store.clone(), s.code.clone(), addr)
    }

    fn server(name: &str) -> (Arc<Server>, SocketAddr) {
        let s = Server::new(Store::open(temp(name)).unwrap());
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let a = s.clone();
        std::thread::spawn(move || serve(a, l));
        (s, addr)
    }

    fn data(s: &Shared) -> Data {
        s.lock().unwrap().data().clone()
    }

    #[test]
    fn two_devices_end_up_equal() {
        let (lap, code, addr) = laptop("eq-laptop");
        let phone = store("eq-phone");
        let c = code.lock().unwrap().now.clone();
        let key = pair(addr, &c).unwrap();
        assert_ne!(code.lock().unwrap().now, c, "a code works once");
        add(&phone, "Bench\n80 x 7", "phone");
        add(&lap, "Row\n3 sets", "laptop");
        swap(&phone, addr, &key).unwrap();
        // Apart, the phone deletes one and the laptop edits the other.
        phone.lock().unwrap().change(|d| { let s = d.sessions.values_mut().find(|s| s.note.contains("Row")).unwrap(); s.deleted = true; s.touch(); }).unwrap();
        lap.lock().unwrap().change(|d| { let s = d.sessions.values_mut().find(|s| s.note.contains("Bench")).unwrap(); s.note = "Bench\n80 x 8".into(); s.touch(); }).unwrap();
        swap(&phone, addr, &key).unwrap();
        assert_eq!(data(&phone), data(&lap));
        assert_eq!(data(&lap).live().iter().map(|s| s.note.as_str()).collect::<Vec<_>>(), ["Bench\n80 x 8"]);
    }

    #[test]
    fn equal_devices_send_nothing_again() {
        let (lap, code, addr) = laptop("same-laptop");
        let phone = store("same-phone");
        let key = { let c = code.lock().unwrap().now.clone(); pair(addr, &c).unwrap() };
        // Numbers that JSON easily gets wrong in the last digit.
        phone.lock().unwrap().change(|d| d.weight.extend((0..200).map(|i| (today() - chrono::Days::new(i), crate::Weighing { kg: 80.0 + (i as f64).sin() / 3.0, fat: None })))).unwrap();
        let same = |p: &Shared| matches!(ask(addr, &Question::Same { token: key.clone(), digest: digest(&data(p)) }), Ok(Answer::Same { same: true, .. }));
        assert!(!same(&phone));
        swap(&phone, addr, &key).unwrap();
        assert!(same(&phone));
        add(&lap, "Row\n3 sets", "laptop");
        assert!(!same(&phone));
        swap(&phone, addr, &key).unwrap();
        assert_eq!(data(&phone), data(&lap));
    }

    #[test]
    fn unpaired_device_gets_and_adds_nothing() {
        let (lap, _, addr) = laptop("un-laptop");
        add(&lap, "Row\n3 sets", "laptop");
        let (before, stranger) = (data(&lap), store("un-phone"));
        add(&stranger, "Bench\n80 x 7", "x");
        let mine = data(&stranger);
        for key in ["", "0", "00000000000000000000000000000000"] {
            assert_eq!(swap(&stranger, addr, key), Err(SyncError::Refused));
        }
        assert_eq!((data(&lap), data(&stranger)), (before, mine));
    }

    #[test]
    fn the_server_tells_its_status_and_can_unpair_others() {
        let (s, addr) = server("status-server");
        let new = || { let c = s.code.lock().unwrap().now.clone(); pair(addr, &c).unwrap() };
        let (laptop, phone) = (new(), new());
        let mine = store("status-laptop");
        s.said.lock().unwrap().claude = Some("Claude is reading".into());
        let status = swap(&mine, addr, &laptop).unwrap();
        assert_eq!(status, Status { claude: Some("Claude is reading".into()), code: s.code.lock().unwrap().now.clone() });
        assert_eq!(unpair_others(addr, "stranger"), Err(SyncError::Refused));
        unpair_others(addr, &laptop).unwrap();
        assert_eq!(swap(&mine, addr, &phone), Err(SyncError::Refused));
        assert!(swap(&mine, addr, &laptop).is_ok());
    }

    #[test]
    fn a_device_that_hangs_does_not_hold_up_the_other() {
        let (_, code, addr) = laptop("hang-server");
        let _asleep = TcpStream::connect(addr).unwrap();
        let since = std::time::Instant::now();
        let c = code.lock().unwrap().now.clone();
        assert!(pair(addr, &c).is_ok() && since.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn five_wrong_codes_change_the_code() {
        let (_, code, addr) = laptop("code-laptop");
        let first = code.lock().unwrap().now.clone();
        for _ in 0..5 {
            assert_eq!(pair(addr, "nope"), Err(SyncError::Refused));
        }
        assert_ne!(code.lock().unwrap().now, first);
    }

    #[test]
    fn junk_does_not_stop_the_server() {
        let (lap, code, addr) = laptop("junk-laptop");
        for junk in ["hello\n", "\n", "{\"Swap\":{}}\n", ""] {
            TcpStream::connect(addr).unwrap().write_all(junk.as_bytes()).unwrap();
        }
        let c = code.lock().unwrap().now.clone();
        assert!(pair(addr, &c).is_ok());
        assert_eq!(data(&lap), Data::default());
    }

    #[test]
    fn a_server_that_is_off_is_just_offline() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        assert_eq!(swap(&store("off"), addr, "k"), Err(SyncError::Offline));
        assert_eq!(address("100.1.2.3").unwrap().port(), PORT);
        assert!(address("my laptop").is_none());
    }
}
