//! `tetera-kit`: makes, packs and installs extensions. Run it as `cargo xtask ext`.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use tetera_kit::{Installed, Language, Packed, Server, Start, Tools, create, pack};

/// How long a server may take to be back.
const BACK: Duration = Duration::from_secs(90);

/// Makes, packs and installs extensions of Tetera.
#[derive(Parser)]
#[command(name = "tetera-kit", bin_name = "cargo xtask ext", version)]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Makes a new extension from a template
    New {
        /// What it is written in
        language: Language,
        /// Its ID, such as `org.example.mine`
        id: String,
        /// The folder to make its folder in
        #[arg(long, default_value = ".")]
        into: PathBuf,
    },
    /// Builds extensions, and packs each into a `.tetx`
    Pack {
        /// Their folders
        #[arg(required = true)]
        folders: Vec<PathBuf>,
        /// The folder to write the packages to: by default, each extension's own `dist`
        #[arg(long)]
        into: Option<PathBuf>,
    },
    /// Installs a package on a server
    Install {
        /// The package, a `.tetx`
        package: PathBuf,
        /// The server
        #[arg(long, default_value = "http://127.0.0.1:8310")]
        server: String,
        /// Restart the server's service, and wait until it is back
        #[arg(long)]
        restart: bool,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse().task) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn run(task: Task) -> Result<(), String> {
    match task {
        Task::New { language, id, into } => {
            let folder = create(language, &id, &into)?;
            let test = match language {
                Language::Rust => "cargo test",
                Language::Python => "uv run pytest",
            };
            println!("Made {id} in {}", folder.display());
            println!("Test it there:   {test}");
            println!("Pack it here:    cargo xtask ext pack {}", folder.display());
        }
        Task::Pack { folders, into } => {
            for folder in folders {
                let packed = pack(&folder, into.as_deref(), &Tools::default())
                    .map_err(|why| format!("{}: {why}", folder.display()))?;
                show(&packed);
            }
        }
        Task::Install {
            package,
            server,
            restart,
        } => {
            let server = Server::at(&server)?;
            let installed = server.install(&package)?;
            let Installed { id, version, .. } = &installed;
            let there = if installed.changed { "" } else { ", as it was" };
            println!("Installed {id} {version}{there}");
            let mut start = server.start_of(&installed)?;
            if start == Start::Before && restart {
                println!("Restarting the server...");
                start = server.restart(&installed, BACK)?;
            }
            match start {
                Start::Before => println!("It is used from the server's next start"),
                Start::Loaded => println!("The server has loaded it"),
                Start::Not(why) => return Err(format!("the server hasn't loaded it: {why}")),
            }
        }
    }
    Ok(())
}

fn show(packed: &Packed) {
    println!("Packed {} {}:", packed.id, packed.version);
    for (name, bytes) in &packed.files {
        println!("  {name}: {bytes} bytes");
    }
    println!("  SHA-256 {}", packed.sha256);
    println!("  {}: {} bytes", packed.path.display(), packed.bytes);
}
