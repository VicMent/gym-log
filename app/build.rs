fn main() {
    println!("cargo:rerun-if-changed=assets/gym.ico");
    // This script runs on Windows also when it builds for the phone.
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new().set_icon("assets/gym.ico").compile().expect("add the app icon");
    }
}
