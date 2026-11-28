//! CLI `sigma-gen` — immutable system generation manager.

use clap::{Parser, Subcommand};
use sigmaos_generations::{GenError, GenerationDb};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "sigma-gen", about = "SigmaOS system generation manager")]
struct Cli {
    /// Database path (default: ~/.local/share/sigmaos/generations.json).
    #[arg(long, global = true)]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all generations (newest first).
    List,
    /// Create a new generation.
    Create {
        /// Human label.
        label: String,
        /// State hash / closure id.
        hash: String,
        /// Optional note.
        #[arg(long)]
        note: Option<String>,
    },
    /// Activate a generation (atomic rollback when pointing backwards).
    Activate { number: u64 },
    /// Roll back to a generation (alias for activate, NixOS-style).
    Rollback { number: u64 },
    /// Show full details of one generation.
    Show { number: u64 },
    /// Remove a non-active generation.
    Remove { number: u64 },
    /// Garbage-collect old non-active generations.
    Gc,
    /// Show the active generation.
    Status,
    /// Set max_keep for gc.
    SetMaxKeep { n: usize },
}

fn db_path(cli: &Option<PathBuf>) -> PathBuf {
    cli.clone()
        .or_else(GenerationDb::default_path)
        .unwrap_or_else(|| PathBuf::from("generations.json"))
}

fn load(cli: &Option<PathBuf>) -> Result<GenerationDb, GenError> {
    GenerationDb::load(&db_path(cli))
}

fn save(cli: &Option<PathBuf>, db: &GenerationDb) -> Result<(), GenError> {
    db.save(&db_path(cli))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let cli = Cli::parse();
    match cli.command {
        Commands::List => {
            let db = load(&cli.db)?;
            if db.generations.is_empty() {
                println!("no generations");
            }
            for g in db.list() {
                let mark = if g.number == db.active { "*" } else { " " };
                let note = if g.note.is_empty() {
                    String::new()
                } else {
                    format!("  {}", g.note)
                };
                println!(
                    "{} gen {:>3}  {:<24} {:<16} {}{}",
                    mark, g.number, g.label, g.state_hash, g.created_unix, note
                );
            }
        }
        Commands::Create { label, hash, note } => {
            let mut db = load(&cli.db)?;
            let n = db.create(&label, &hash, unix_now())?;
            if let Some(note) = note {
                if let Some(g) = db.generations.get_mut(&n) {
                    g.note = note;
                }
            }
            save(&cli.db, &db)?;
            println!("created generation {} ({})", n, label);
        }
        Commands::Activate { number } | Commands::Rollback { number } => {
            let mut db = load(&cli.db)?;
            let was = db.active;
            db.activate(number)?;
            save(&cli.db, &db)?;
            if number < was {
                println!("rolled back to generation {} (was {})", number, was);
            } else {
                println!("activated generation {}", number);
            }
        }
        Commands::Show { number } => {
            let db = load(&cli.db)?;
            match db.generations.get(&number) {
                Some(g) => println!("{}", serde_json::to_string_pretty(g)?),
                None => {
                    eprintln!("generation {} not found", number);
                    std::process::exit(1);
                }
            }
        }
        Commands::Remove { number } => {
            let mut db = load(&cli.db)?;
            db.remove(number)?;
            save(&cli.db, &db)?;
            println!("removed generation {}", number);
        }
        Commands::Gc => {
            let mut db = load(&cli.db)?;
            let removed = db.gc();
            save(&cli.db, &db)?;
            if removed.is_empty() {
                println!("nothing to collect");
            } else {
                println!("removed: {:?}", removed);
            }
        }
        Commands::Status => {
            let db = load(&cli.db)?;
            match db.active_generation() {
                Some(g) => println!(
                    "active: gen {} ({}) hash {} since {}",
                    g.number, g.label, g.state_hash, g.created_unix
                ),
                None => println!("no active generation"),
            }
            println!("total: {}  max_keep: {}", db.generations.len(), db.max_keep);
        }
        Commands::SetMaxKeep { n } => {
            let mut db = load(&cli.db)?;
            db.max_keep = n;
            save(&cli.db, &db)?;
            println!("max_keep = {}", n);
        }
    }
    Ok(())
}
