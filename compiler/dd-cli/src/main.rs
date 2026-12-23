use clap::{Parser, Subcommand};
use device_driver_core::CompileOptions;
use device_driver_diagnostics::{DynError, Metadata, ResultExt};
use std::{io::Write, path::PathBuf, process::ExitCode};

mod decode;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None, bin_name("ddc"))]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Compile DDSL to the target output
    Build(BuildArgs),
    /// Generate docs about the compiler
    #[cfg(feature = "gen-docs")]
    GenDocs(GenDocsArgs),
    #[cfg(feature = "_converter")]
    Convert(ConverterArgs),
    #[cfg(feature = "lsp")]
    /// Run the lsp server
    Lsp,
    /// Decode trace events to human readable output
    Decode(DecodeArgs),
}

#[derive(Parser, Debug)]
#[command(no_binary_name = true, bin_name = "")]
struct BuildArgs {
    /// Path to the input file.
    #[arg(short = 's', long = "source", value_name = "FILE", global = true)]
    source_path: Option<PathBuf>,
    /// Path to output location. Any existing file is overwritten. If not provided, the output is written to stdout.
    #[arg(short = 'o', long = "output", value_name = "FILE", global = true)]
    output_path: Option<PathBuf>,
    #[command(flatten)]
    options: CompileOptions,
}

#[derive(Parser, Debug)]
#[command(no_binary_name = true, bin_name = "")]
struct GenDocsArgs {
    /// Path to output folder location
    #[arg(short = 'o', long = "output", value_name = "DIR")]
    output_path: PathBuf,
}

#[cfg(feature = "_converter")]
#[derive(Parser, Debug)]
#[command(no_binary_name = true, bin_name = "")]
struct ConverterArgs {
    /// Path to the input file.
    #[arg(short = 's', long = "source", value_name = "FILE", global = true)]
    source_path: Option<PathBuf>,
    /// Path to output location. Any existing file is overwritten. If not provided, the output is written to stdout.
    #[arg(short = 'o', long = "output", value_name = "FILE", global = true)]
    output_path: Option<PathBuf>,
    /// The format to convert from
    #[command(subcommand)]
    source_format: device_driver_converter::SourceFormat,
}

#[derive(Parser, Debug)]
#[command(no_binary_name = true, bin_name = "")]
struct DecodeArgs {
    #[command(subcommand)]
    input: DecodeIngest,
    /// The behavior for when end-of-file is reached
    #[arg(global = true, long, default_value = "exit")]
    eof: EofBehavior,
    /// The manifests the decoder uses to decode the trace events.
    /// When not specified, the current working directory will be scanned for all `.ddsl` files.
    #[arg(long, global = true)]
    manifests: Option<Vec<PathBuf>>,
    /// Specify how the trace is rendered
    #[arg(long, global = true, default_value = "fancy")]
    style: device_driver_trace::correlator::DisplayStyle,
}

#[derive(Debug, Clone, clap::Subcommand)]
enum DecodeIngest {
    /// Take the trace bytes from stdin
    Stdin,
    /// Take the trace bytes from a file
    File { path: PathBuf },
}

#[derive(Debug, Clone, clap::ValueEnum)]
enum EofBehavior {
    /// Keep reading the stream. This can be used for live data streaming
    Retry,
    /// Exit the program when the end of stream is reached
    Exit,
}

fn main() -> ExitCode {
    match run() {
        Ok(exit) => exit,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, DynError> {
    let args = Args::parse();

    match args.command {
        Command::Build(args) => build(args),
        #[cfg(feature = "gen-docs")]
        Command::GenDocs(args) => gen_docs(args),
        #[cfg(feature = "_converter")]
        Command::Convert(args) => convert(args),
        #[cfg(feature = "lsp")]
        Command::Lsp => {
            let result = std::panic::catch_unwind(|| {
                device_driver_lsp::Backend::run();
            });
            std::thread::sleep(std::time::Duration::from_mins(1));
            if result.is_ok() {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Command::Decode(decode_args) => decode::decode(decode_args),
    }
}

fn build(args: BuildArgs) -> Result<ExitCode, DynError> {
    let Some(source_path) = args.source_path else {
        return Err(DynError::new("no source path provided"));
    };

    let source = std::fs::read_to_string(&source_path)
        .with_message(|| format!("Failed to open input file at: {:?}", source_path.display()))?;

    let (output, diagnostics) = device_driver_core::compile(&source, args.options)
        .with_message(|| "internal compilation error")?;

    let diagnostics_has_error = diagnostics.has_error();

    let metadata = Metadata {
        source: &source,
        source_path: &source_path.display().to_string(),
        term_width: None,
        ansi: true,
        unicode: true,
        anonymized_line_numbers: false,
    };

    let diagnostics_summary = diagnostics.summary();
    diagnostics
        .print_to(std::io::stderr().lock(), &metadata)
        .into_dyn_result()?;

    if diagnostics_has_error {
        diagnostics_summary
            .print_to(std::io::stderr().lock(), &metadata)
            .into_dyn_result()?;
        return Ok(ExitCode::FAILURE);
    }

    let output_writer: &mut dyn Write = match &args.output_path {
        Some(path) => &mut std::fs::File::create(path).with_message(|| {
            format!(
                "could not create the output file at: {:?}. Does its directory exist?",
                path.display()
            )
        })?,
        None => &mut std::io::stdout().lock(),
    };

    let mut output_writer = std::io::BufWriter::new(output_writer);
    output_writer
        .write_all(output.as_bytes())
        .with_message(|| {
            format!(
                "could not write output to {}",
                args.output_path
                    .map_or_else(|| "stdout".into(), |path| format!("{:?}", path.display()))
            )
        })?;
    output_writer.flush().into_dyn_result()?;

    diagnostics_summary
        .print_to(std::io::stderr().lock(), &metadata)
        .into_dyn_result()?;

    Ok(ExitCode::SUCCESS)
}

#[cfg(feature = "gen-docs")]
fn gen_docs(args: GenDocsArgs) -> Result<ExitCode, DynError> {
    use clap::CommandFactory;

    let cli_folder = args.output_path.join("options");
    std::fs::create_dir_all(&cli_folder).with_message(|| "creating options folder")?;
    std::fs::write(
        cli_folder.join("cli-help.txt"),
        Args::command().render_long_help().to_string(),
    )
    .with_message(|| "writing cli-help file")?;
    std::fs::write(
        cli_folder.join("cli-build-help.txt"),
        BuildArgs::command().render_long_help().to_string(),
    )
    .with_message(|| "writing cli-gen_docs-help")?;
    std::fs::write(
        cli_folder.join("cli-converter-help.txt"),
        ConverterArgs::command().render_long_help().to_string(),
    )
    .with_message(|| "writing cli-gen_docs-help")?;
    std::fs::write(
        cli_folder.join("cli-gen_docs-help.txt"),
        GenDocsArgs::command().render_long_help().to_string(),
    )
    .with_message(|| "writing cli-gen_docs-help")?;
    std::fs::write(
        cli_folder.join("cli-decode-help.txt"),
        DecodeArgs::command().render_long_help().to_string(),
    )
    .with_message(|| "writing cli-decode-help")?;
    std::fs::write(
        cli_folder.join("compile-help.txt"),
        device_driver_core::CompileOptions::command()
            .render_long_help()
            .to_string(),
    )
    .with_message(|| "writing compile-help")?;
    std::fs::write(
        cli_folder.join("rust-help.txt"),
        device_driver_core::RustCodegenOptions::command()
            .render_long_help()
            .to_string(),
    )
    .with_message(|| "writing rust-help")?;

    device_driver_core::gen_docs(&args.output_path).map(|()| ExitCode::SUCCESS)
}

#[cfg(feature = "_converter")]
fn convert(args: ConverterArgs) -> Result<ExitCode, DynError> {
    let Some(source_path) = args.source_path else {
        return Err(DynError::new("no source path provided"));
    };

    let source = std::fs::read_to_string(&source_path)
        .with_message(|| format!("Failed to open input file at: {:?}", source_path.display()))?;

    let ddsl = device_driver_converter::convert(&source, args.source_format)
        .with_message(|| "converting source")?;

    let output_writer: &mut dyn Write = match &args.output_path {
        Some(path) => &mut std::fs::File::create(path).with_message(|| {
            format!(
                "could not create the output file at: {:?}. Does its directory exist?",
                path.display()
            )
        })?,
        None => &mut std::io::stdout().lock(),
    };

    let mut output_writer = std::io::BufWriter::new(output_writer);
    output_writer.write_all(ddsl.as_bytes()).with_message(|| {
        format!(
            "could not write output to {}",
            args.output_path
                .map_or_else(|| "stdout".into(), |path| format!("{:?}", path.display()))
        )
    })?;

    Ok(ExitCode::SUCCESS)
}

#[derive(clap::ValueEnum, Debug, Clone)]
pub enum TargetKind {
    Rust,
}
