//! CLI `sigma-ports` — ports tree index manager.

use clap::{Parser, Subcommand};
use sigmaos_ports_tree::{Move, Port, PortsTree};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "sigma-ports", about = "SigmaOS ports tree index")]
struct Cli {
    /// Index JSON path (default: ~/.local/share/sigmaos/ports-tree.json).
    #[arg(long, global = true)]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List categories.
    Categories,
    /// List ports in a category.
    List { category: String },
    /// Show a port's metadata.
    Show { category: String, name: String },
    /// Search ports by name/description/comment.
    Search { query: String },
    /// Add a port (JSON file with a Port record).
    Add { file: PathBuf },
    /// Record a port relocation (MOVES entry).
    Move {
        category: String,
        name: String,
        from: String,
        #[arg(long)]
        note: Option<String>,
    },
    /// Show move history for a port.
    History { category: String, name: String },
    /// List port names duplicated across categories.
    Duplicates,
}

fn db_path(cli: &Option<PathBuf>) -> PathBuf {
    cli.clone()
        .or_else(PortsTree::default_path)
        .unwrap_or_else(|| PathBuf::from("ports-tree.json"))
}

fn load(cli: &Option<PathBuf>) -> Result<PortsTree, Box<dyn std::error::Error>> {
    Ok(PortsTree::load(&db_path(cli))?)
}

fn save(cli: &Option<PathBuf>, t: &PortsTree) -> Result<(), Box<dyn std::error::Error>> {
    Ok(t.save(&db_path(cli))?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let cli = Cli::parse();
    match cli.command {
        Commands::Categories => {
            for c in load(&cli.db)?.categories() {
                println!("{}", c);
            }
        }
        Commands::List { category } => {
            for p in load(&cli.db)?.category(&category) {
                println!("{:<20} {:<12} {}", p.name, p.version, p.description);
            }
        }
        Commands::Show { category, name } => {
            let t = load(&cli.db)?;
            match t.get(&category, &name) {
                Some(p) => println!("{}", serde_json::to_string_pretty(p)?),
                None => {
                    eprintln!("{}/{}: not found", category, name);
                    std::process::exit(1);
                }
            }
        }
        Commands::Search { query } => {
            for p in load(&cli.db)?.search(&query) {
                println!(
                    "{}/{} ({}) — {}",
                    p.category, p.name, p.version, p.description
                );
            }
        }
        Commands::Add { file } => {
            let p: Port = serde_json::from_str(&std::fs::read_to_string(&file)?)?;
            let mut t = load(&cli.db)?;
            t.add(p)?;
            save(&cli.db, &t)?;
            println!("added port");
        }
        Commands::Move {
            category,
            name,
            from,
            note,
        } => {
            let mut t = load(&cli.db)?;
            t.record_move(
                &category,
                &name,
                Move {
                    from,
                    to: format!("{}/{}", category, name),
                    unix: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0),
                    note: note.unwrap_or_default(),
                },
            )?;
            save(&cli.db, &t)?;
            println!("move recorded");
        }
        Commands::History { category, name } => {
            for m in load(&cli.db)?.history(&category, &name) {
                println!("{} -> {} ({}) {}", m.from, m.to, m.unix, m.note);
            }
        }
        Commands::Duplicates => {
            for (name, cats) in load(&cli.db)?.duplicates() {
                println!("{}: {}", name, cats.join(", "));
            }
        }
    }
    Ok(())
}
