use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "primarena", about = "Compare token usage between JSON and Prim format")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compare token counts between a JSON file and a Prim file.
    Compare {
        /// Model preset or HF repo id (e.g. gpt4, gpt4o, llama3, mistral)
        #[arg(
            short = 'm',
            long,
            default_value = "gpt4",
            help = "Model to tokenize with. Can be a preset name or a path to tokenizer.json"
        )]
        model: String,

        /// Path to the JSON input file.
        #[arg(short = 'j', long, help = "Path to .json file")]
        input: PathBuf,

        /// Path to the Prim input file.
        #[arg(short = 'p', long, help = "Path to .prim file")]
        prim: PathBuf,
    },

    /// List available model presets.
    List,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Compare { model, input, prim } => {
            validate_file(&input, "json")?;
            validate_file(&prim, "prim")?;

            let result = primarena::compare_files(&model, &input, &prim)?;
            println!("{}", result.format_report());
        }
        Command::List => {
            println!("Available model presets:");
            for name in primarena::list_presets() {
                println!("  {name}");
            }
            println!("\nEach preset maps to a HuggingFace tokenizer. On first use the");
            println!("tokenizer.json is downloaded and cached in ~/.cache/primarena/.");
            println!("\nYou can also pass:");
            println!("  - A HuggingFace repo id directly (e.g. 'NousResearch/Meta-Llama-3.1-8B-Instruct')");
            println!("  - A local path to a tokenizer.json file");
        }
    }

    Ok(())
}

fn validate_file(path: &Path, label: &str) -> anyhow::Result<()> {
    if !path.exists() {
        anyhow::bail!("{label} file not found: {}", path.display());
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let expected = match label {
        "json" => "json",
        "prim" => "prim",
        _ => return Ok(()),
    };
    if ext != expected {
        anyhow::bail!(
            "{label} file has wrong extension: expected .{expected}, got .{ext} — {}",
            path.display()
        );
    }
    Ok(())
}
