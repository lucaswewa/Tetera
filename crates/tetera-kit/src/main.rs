//! `tetera-kit`: makes and packs extensions. Run it as `cargo xtask ext`.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use tetera_kit::{Language, Packed, Tools, create, pack};

/// Makes and packs extensions of Tetera.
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
