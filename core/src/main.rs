
use std::process::Command;

fn main() {
    println!("LazyRixa Core v{}", env!("CARGO_PKG_VERSION"));
    println!("Iniciando detección del sistema...\n");

    match Command::new("hyprctl")
        .arg("version")
        .output()
    {
        Ok(output) if output.status.success() => {
            let info = String::from_utf8_lossy(&output.stdout);

            if let Some(version) = info.lines().next() {
                println!("Hyprland detectado:");
                println!("{version}");
            }
        }

        Ok(output) => {
            eprintln!(
                "No se pudo consultar Hyprland: {}",
                output.status
            );
        }

        Err(error) => {
            eprintln!("Error ejecutando hyprctl: {error}");
        }
    }
}
