//! Standalone AI-vs-AI game runner.

use clap::Parser;

#[derive(Parser)]
#[command(name = "mtg-ai", about = "MTG Arena — AI Player")]
struct Cli {
    /// Bedrock model ID
    #[arg(long, default_value = "us.anthropic.claude-sonnet-4-20250514-v1:0")]
    model: String,

    /// AWS region
    #[arg(long, default_value = "us-east-1")]
    region: String,

    /// Show AI thinking/reasoning
    #[arg(long)]
    show_thoughts: bool,

    /// RNG seed for deterministic games
    #[arg(short, long, default_value = "42")]
    seed: u64,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    println!("MTG Arena — AI Game");
    println!("===================");
    println!("Model: {}", cli.model);
    println!("Region: {}", cli.region);
    println!("\nAI game runner not yet implemented.");
}
