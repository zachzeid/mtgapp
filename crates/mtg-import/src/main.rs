mod cache;
mod llm_parser;
pub(crate) mod oracle_parser;
mod parser;
mod sqlite;

use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mtg-import", about = "Import MTG card data from MTGJSON")]
struct Cli {
    /// Path to AllPrintings.json
    #[arg(long)]
    source: PathBuf,

    /// Path to output SQLite database
    #[arg(long, default_value = "data/cards.db")]
    db: PathBuf,

    /// Path to output binary cache
    #[arg(long, default_value = "data/cards.bin")]
    cache: PathBuf,

    /// Run LLM parsing on cards without abilities (requires AWS credentials)
    #[arg(long)]
    llm_parse: bool,

    /// Maximum number of cards to parse with LLM (default: 100)
    #[arg(long, default_value = "100")]
    llm_limit: usize,

    /// Bedrock model ID for LLM parsing
    #[arg(long, default_value = "us.anthropic.claude-sonnet-4-20250514-v1:0")]
    llm_model: String,

    /// AWS region for Bedrock
    #[arg(long, default_value = "us-east-1")]
    llm_region: String,
}

fn main() {
    let cli = Cli::parse();

    println!("MTG Card Importer");
    println!("=================");
    println!("Source: {}", cli.source.display());
    println!("Database: {}", cli.db.display());
    println!("Cache: {}", cli.cache.display());

    // Parse AllPrintings.json
    println!("\nParsing {}...", cli.source.display());
    let (cards, metadata) =
        parser::parse_all_printings(&cli.source).expect("Failed to parse AllPrintings.json");
    println!(
        "Parsed {} unique cards, {} printings",
        cards.len(),
        metadata.len()
    );

    // Write to SQLite
    println!("\nWriting to SQLite: {}...", cli.db.display());
    if let Some(parent) = cli.db.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    sqlite::write_to_sqlite(&cli.db, &cards, &metadata).expect("Failed to write SQLite database");
    println!("SQLite database written.");

    // Write binary cache
    println!("\nWriting binary cache: {}...", cli.cache.display());
    if let Some(parent) = cli.cache.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    cache::write_cache(&cli.cache, &cards, &metadata).expect("Failed to write binary cache");
    println!("Binary cache written.");

    println!("\nImport complete!");

    if cli.llm_parse {
        println!("\nRunning LLM parser on unparsed cards...");
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            crate::llm_parser::run_llm_batch_parse(
                &cli.cache,
                &cli.llm_model,
                &cli.llm_region,
                cli.llm_limit,
            )
            .await
        })
        .expect("LLM parsing failed");
    }
}
