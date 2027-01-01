//! `gym-server <folder> [address]`: runs until stopped, see server/deploy.sh. Without an address only this computer can reach it.
fn main() -> std::io::Result<()> {
    let dir = std::env::args_os().nth(1).ok_or_else(|| std::io::Error::other("say which folder keeps the data"))?;
    let address = std::env::args().nth(2).unwrap_or_else(|| "127.0.0.1".into());
    let address = gym_core::sync::address(&address).ok_or_else(|| std::io::Error::other(format!("{address} isn't an IP address")))?;
    gym_core::server::run(dir.into(), address)
}
