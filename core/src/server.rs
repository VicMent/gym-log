//! The server's own work, day and night: answers the devices, asks Claude and makes the backups.
use crate::claude::{self, Ask};
use crate::store::Store;
use crate::sync::{self, Server};
use crate::{now, today};
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::time::Duration;

/// Claude waits this long after an edit, so one-tap answers right after saving are in.
const SETTLED: i64 = 20_000;
/// And this long after food, so a few things typed in a row become one question.
const CLEARED: i64 = 8_000;

pub fn run(dir: PathBuf, address: SocketAddr) -> io::Result<()> {
    // Half a server is worse than none: systemd starts a stopped one again.
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| { usual(p); std::process::exit(1) }));
    let server = Server::new(Store::open(dir)?);
    let s = server.clone();
    std::thread::spawn(move || ask_claude(&s));
    // Only this address, such as the one in a VPN, so nobody else on the network can reach it. After a restart a VPN may come up later.
    let listener = loop {
        match TcpListener::bind(address) {
            Ok(l) => break l,
            Err(e) => eprintln!("can't listen on {address}, trying again: {e}"),
        }
        std::thread::sleep(Duration::from_secs(10));
    };
    println!("listening on {address}");
    sync::serve(server, listener);
    Ok(())
}

/// Also makes the daily backup.
fn ask_claude(server: &Server) {
    let store = &server.store;
    let tell = |what: Option<&str>| {
        if let Some(w) = what { println!("{w}") }
        server.said.lock().unwrap().claude = what.map(Into::into);
    };
    loop {
        std::thread::sleep(Duration::from_secs(3));
        if let Err(e) = store.lock().unwrap().back_up(today()) {
            eprintln!("backup: {e}");
        }
        let asked = store.lock().unwrap().data().clone();
        let Some(ask) = claude::next(&asked, today()) else { continue };
        if let Ask::Session(id) = &ask && now() - asked.sessions[id].edited < SETTLED {
            continue;
        }
        if let Ask::Food(ids) = &ask && ids.iter().any(|id| now() - asked.foods[id].edited < CLEARED) {
            continue;
        }
        let Some(program) = claude::program() else {
            tell(Some("Claude Code isn't installed on the server"));
            std::thread::sleep(Duration::from_secs(600));
            continue;
        };
        tell(Some("Claude is reading"));
        // An empty place to work, so no project's instructions get mixed in.
        let answer = claude::run(&program, &std::env::temp_dir(), &claude::prompt(&asked, &ask));
        let failed = match answer {
            Err(e) => Some(e),
            Ok(a) => {
                let mut s = store.lock().unwrap();
                let edited = matches!(&ask, Ask::Session(id) if s.data().sessions.get(id).map(|s| s.edited) != asked.sessions.get(id).map(|s| s.edited));
                match s.change(|d| claude::apply(d, &asked, &ask, a)) {
                    Ok(true) => None,
                    Ok(false) if edited => None,
                    Ok(false) => Some("the answer wasn't usable".into()),
                    Err(e) => Some(e.to_string()),
                }
            }
        };
        match failed {
            None => tell(None),
            Some(e) => {
                tell(Some(&format!("Claude isn't available, trying again in 10 minutes: {e}")));
                std::thread::sleep(Duration::from_secs(600));
            }
        }
    }
}
