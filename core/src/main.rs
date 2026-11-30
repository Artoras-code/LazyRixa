mod adapters;
mod ipc;
mod projects;
mod system;

use adapters::hyprland;
use ipc::protocol::PROTOCOL_VERSION;
use ipc::server;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("================================");
    println!("          LAZYRIXA CORE");
    println!("================================");

    println!("Version: {}", env!("CARGO_PKG_VERSION"));

    println!("IPC Protocol: v{PROTOCOL_VERSION}");

    server::run(hyprland::probe_hyprland)?;

    Ok(())
}
