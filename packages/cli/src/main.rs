use anyhow::Context;
use clap::Parser;
use primto::Format;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "prim", about = "Convert between JSON and Prim format")]
struct Cli {
    #[arg(short = 'i', long, help = "Input file (.json or .prim)")]
    input: PathBuf,

    #[arg(short = 'o', long, help = "Output file (format inferred from extension; stdout if omitted)")]
    output: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let input_format = Format::from_path(&cli.input)
        .with_context(|| format!("cannot detect format from input: {}", cli.input.display()))?;

    let output_format = match &cli.output {
        Some(path) => Format::from_path(path)
            .with_context(|| format!("cannot detect format from output: {}", path.display()))?,
        None => match input_format {
            Format::Json => Format::Prim,
            Format::Prim => Format::Json,
        },
    };

    eprintln!("IN .{} --> .{} OUT", input_format, output_format);

    let input_text = std::fs::read_to_string(&cli.input)
        .with_context(|| format!("failed to read {}", cli.input.display()))?;

    let output_text = primto::convert(&input_text, input_format, output_format)
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    match &cli.output {
        Some(path) => {
            std::fs::write(path, &output_text)
                .with_context(|| format!("failed to write {}", path.display()))?;
        }
        None => {
            print!("{output_text}");
        }
    }

    Ok(())
}
