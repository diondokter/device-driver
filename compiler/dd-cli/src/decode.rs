use std::{borrow::Cow, collections::HashMap, io::Read, path::PathBuf, process::ExitCode};

use clap::Parser;
use device_driver_diagnostics::{DynError, ResultExt};
use device_driver_trace::{
    correlator::{DisplayStyle, RenderTarget},
    decoder::{DecodeError, StreamingDecoder},
};

#[derive(Parser, Debug)]
#[command(no_binary_name = true, bin_name = "")]
pub struct DecodeArgs {
    /// Where to take the input from
    #[arg(long, short)]
    input: Input,
    /// The behavior for when end-of-file is reached
    #[arg(long, default_value = "exit")]
    eof: EofBehavior,
    /// The manifests the decoder uses to decode the trace events.
    /// When not specified, the current working directory will be scanned for all `.ddsl` files.
    #[arg(long, short)]
    manifests: Option<Vec<PathBuf>>,
    /// Specify how the trace is rendered
    #[arg(long, short, default_value = "fancy")]
    style: device_driver_trace::correlator::DisplayStyle,

    // File configs
    /// The path to the trace file (required when input is `file`)
    #[arg(
        long,
        required_if_eq("input", "file"),
        help_heading = "FILE CONFIGURATION"
    )]
    file_path: Option<PathBuf>,

    // Serial configs
    #[cfg(feature = "serial")]
    /// The serial port to use (required when input is `serial`)
    #[arg(
        long,
        required_if_eq("input", "serial"),
        help_heading = "SERIAL CONFIGURATION"
    )]
    serial_port: Option<String>,
    #[cfg(feature = "serial")]
    /// The baudrate to use for the serial port connection
    #[arg(long, default_value = "115200", help_heading = "SERIAL CONFIGURATION")]
    serial_baud: u32,
    #[cfg(feature = "serial")]
    /// The parity to use for the serial port connection
    #[arg(long, default_value = "none", help_heading = "SERIAL CONFIGURATION")]
    serial_parity: Parity,
    #[cfg(feature = "serial")]
    /// The stop bits to use for the serial port connection
    #[arg(long, default_value = "one", help_heading = "SERIAL CONFIGURATION")]
    serial_stop_bits: StopBits,
}

#[derive(Debug, Clone, clap::ValueEnum)]
enum Input {
    /// Take the trace bytes from stdin
    Stdin,
    /// Take the trace bytes from a file
    File,
    #[cfg(feature = "serial")]
    /// Take the trace bytes from a serial port
    Serial,
}

#[derive(Debug, Clone, clap::ValueEnum)]
enum EofBehavior {
    /// Keep reading the stream. This can be used for live data streaming
    Retry,
    /// Exit the program when the end of stream is reached
    Exit,
}

#[derive(Debug, Clone, clap::ValueEnum)]
enum Parity {
    /// No parity bit.
    None,
    /// Parity bit sets odd number of 1 bits.
    Odd,
    /// Parity bit sets even number of 1 bits.
    Even,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum StopBits {
    /// One stop bit.
    One,
    /// Two stop bits.
    Two,
}

pub fn decode(args: DecodeArgs) -> Result<ExitCode, DynError> {
    let manifest_paths = match args.manifests {
        Some(manifests) => manifests,
        None => std::fs::read_dir(
            std::env::current_dir().with_message(|| "determining current directory")?,
        )
        .with_message(|| "reading current dir")?
        .filter_map(|entry| {
            entry
                .map(|entry| {
                    let path = entry.path();
                    (path.extension().map(|ext| ext.to_string_lossy())
                        == Some(Cow::Borrowed("ddsl")))
                    .then_some(path)
                })
                .transpose()
        })
        .collect::<Result<Vec<_>, _>>()
        .with_message(|| "collecting ddsl files from current dir")?,
    };

    if manifest_paths.is_empty() {
        return Err(DynError::new(
            "no manifests were specified or found in current working directory",
        ));
    }

    let mut manifests = HashMap::new();
    for path in manifest_paths {
        let source = std::fs::read_to_string(&path)
            .with_message(|| format!("reading ddsl file: {}", path.display()))?;

        let mut diagnostics = Default::default();
        let tokens = device_driver_lexer::lex(&source);
        let ast = device_driver_parser::parse(&tokens, &mut diagnostics);
        let (manifest, _) =
            device_driver_mir::lower_ast(&ast, &Default::default(), &mut diagnostics).unwrap();
        if diagnostics.has_error() {
            return Err(DynError::new(format!(
                "manifest at {} compiles with {} errors",
                path.display(),
                diagnostics.summary().errors
            )));
        }

        eprintln!(
            "using manifest {} @ {}",
            manifest.name.original(),
            path.display()
        );

        if manifests
            .insert(device_driver_trace::crc32(&source), manifest)
            .is_some()
        {
            return Err(DynError::new(format!(
                "manifest {} is included multiple times",
                path.display()
            )));
        }
    }

    let mut source: Box<dyn Read> = match args.input {
        Input::Stdin => Box::new(std::io::stdin().lock()),
        Input::File => {
            let path = args
                .file_path
                .as_ref()
                .expect("path must be specified and clap should have checked this");
            Box::new(
                std::fs::File::open(path)
                    .with_message(|| format!("opening trace file {}", path.display()))?,
            )
        }
        #[cfg(feature = "serial")]
        Input::Serial => {
            use std::time::Duration;
            let port = args
                .serial_port
                .as_deref()
                .expect("port must be specified and clap should have checked this");
            let serial = serialport::new(port, args.serial_baud)
                .parity(match args.serial_parity {
                    Parity::None => serialport::Parity::None,
                    Parity::Odd => serialport::Parity::Odd,
                    Parity::Even => serialport::Parity::Even,
                })
                .stop_bits(match args.serial_stop_bits {
                    StopBits::One => serialport::StopBits::One,
                    StopBits::Two => serialport::StopBits::Two,
                })
                .timeout(Duration::from_hours(24))
                .open();

            if serial.is_err()
                && let Ok(available_ports) = serialport::available_ports()
            {
                eprintln!("port cannot be opened. Available ports:");
                for port in available_ports {
                    eprintln!("- {}", port.port_name);
                }
            }

            Box::new(serial.with_message(|| format!("opening serial port \"{port}\""))?)
        }
    };

    let mut decoder = StreamingDecoder::new();

    let mut buffer = [0; 1024];
    loop {
        let buf_len = source
            .read(&mut buffer)
            .with_message(|| "reading data source")?;

        if matches!(args.eof, EofBehavior::Exit) && buf_len == 0 {
            break;
        }

        for event in decoder.push_bytes(&buffer[..buf_len]) {
            match event {
                Ok(event) => {
                    if let Err(e) = device_driver_trace::correlator::render_event_into(
                        &mut RenderTarget::new_auto_width(&mut std::io::stdout().lock()),
                        DisplayStyle::Fancy,
                        &manifests,
                        event,
                    ) {
                        println!("event correlation error: {e}");
                    }
                }
                Err(DecodeError::Incomplete) => println!("received incomplete event"),
                Err(DecodeError::WrongVersion) => println!("received format of wrong version"),
                Err(DecodeError::Malformed) => println!("received malformed event"),
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
