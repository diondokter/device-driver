use std::{
    borrow::Cow,
    error::Error,
    fmt::{Debug, Display, Write},
    ops::Deref,
    panic::Location,
};

use annotate_snippets::{Group, Level, Renderer, Title, renderer::DecorStyle};
use device_driver_common::span::Span;

pub mod errors;

#[derive(Debug)]
pub struct Diagnostics {
    diagnostics: Vec<Box<dyn Diagnostic>>,
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self::new()
    }
}

impl Diagnostics {
    #[must_use]
    pub fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
        }
    }

    pub fn add(&mut self, diagnostic: impl Diagnostic + 'static) {
        self.diagnostics.push(Box::new(diagnostic));
    }

    #[must_use]
    pub fn has_error(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity() == Severity::Error)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn Diagnostic> {
        self.diagnostics.iter().map(Box::deref)
    }

    pub fn render_for_each<E>(
        &self,
        metadata: &Metadata<'_>,
        mut f: impl FnMut(&dyn Diagnostic, String) -> Result<(), E>,
    ) -> Result<(), E> {
        let renderer = metadata.get_renderer();

        for diagnostic in self.iter() {
            let mut rendered =
                renderer.render(&diagnostic.as_report(metadata.source, metadata.source_path));

            if !metadata.ansi {
                rendered = strip_ansi_urls(&rendered);
            }

            f(diagnostic, rendered)?;
        }

        Ok(())
    }

    pub fn print_to<W: std::io::Write>(
        self,
        mut writer: W,
        metadata: &Metadata<'_>,
    ) -> std::io::Result<()> {
        self.render_for_each(metadata, |_, rendered| writeln!(writer, "{rendered}\n"))
    }

    pub fn print_to_fmt<W: std::fmt::Write>(
        self,
        mut writer: W,
        metadata: &Metadata<'_>,
    ) -> std::fmt::Result {
        self.render_for_each(metadata, |_, rendered| writeln!(writer, "{rendered}\n"))
    }

    pub fn summary(&self) -> Summary {
        self.diagnostics
            .iter()
            .fold(Summary::default(), |prev, diag| match diag.severity() {
                Severity::Error => Summary {
                    errors: prev.errors + 1,
                    ..prev
                },
                Severity::Warning => Summary {
                    warnings: prev.warnings + 1,
                    ..prev
                },
                Severity::Info => Summary {
                    infos: prev.infos + 1,
                    ..prev
                },
                Severity::Note => Summary {
                    notes: prev.notes + 1,
                    ..prev
                },
                Severity::Help => Summary {
                    helps: prev.helps + 1,
                    ..prev
                },
            })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
    pub notes: u32,
    pub helps: u32,
}

impl Summary {
    pub fn print_to<W: std::io::Write>(
        self,
        mut writer: W,
        metadata: &Metadata<'_>,
    ) -> std::io::Result<()> {
        let highest_severity = match self {
            Summary { errors: 1.., .. } => Severity::Error,
            Summary { warnings: 1.., .. } => Severity::Warning,
            Summary { infos: 1.., .. } => Severity::Info,
            Summary { notes: 1.., .. } => Severity::Note,
            Summary { helps: 1.., .. } => Severity::Help,
            _ => return Ok(()),
        };

        let file_name = metadata
            .source_path
            .split(['\\', '/'])
            .next_back()
            .unwrap_or(metadata.source_path);

        let report_string = match highest_severity {
            Severity::Error => format!("could not compile `{file_name}` due to "),
            _ => format!("`{file_name}` generated ",),
        };

        let mut stats = Vec::new();
        if self.errors > 0 {
            stats.push(format!(
                "{} error{}",
                self.errors,
                if self.errors > 1 { "s" } else { "" }
            ));
        }
        if self.warnings > 0 {
            stats.push(format!(
                "{} warning{}",
                self.warnings,
                if self.warnings > 1 { "s" } else { "" }
            ));
        }
        if self.infos > 0 {
            stats.push(format!(
                "{} info{}",
                self.infos,
                if self.infos > 1 { "s" } else { "" }
            ));
        }
        if self.notes > 0 {
            stats.push(format!(
                "{} note{}",
                self.notes,
                if self.notes > 1 { "s" } else { "" }
            ));
        }
        if self.helps > 0 {
            stats.push(format!(
                "{} help{}",
                self.helps,
                if self.helps > 1 { "s" } else { "" }
            ));
        }

        let diagnostic = SimpleReport(
            highest_severity,
            format!("{report_string}{}", stats.join("; ")),
        );
        let renderer = metadata.get_renderer();

        let mut rendered =
            renderer.render(&diagnostic.as_report(metadata.source, metadata.source_path));

        if !metadata.ansi {
            rendered = strip_ansi_urls(&rendered);
        }

        writeln!(writer, "{rendered}")
    }
}

pub struct Metadata<'s> {
    /// The source code
    pub source: &'s str,
    /// The path to the source code
    pub source_path: &'s str,
    /// When Some, the specified width is used as the terminal width. If None, a reasonable default value is used.
    pub term_width: Option<usize>,
    /// When true, ansi escape codes are used to add color and OSC8 url links
    pub ansi: bool,
    /// When true, unicode styling is used. When false everything is plain ascii
    pub unicode: bool,
    /// When true, the line numbers will not be shown. This can be great for UI tests
    pub anonymized_line_numbers: bool,
}

impl Metadata<'_> {
    fn get_renderer(&self) -> Renderer {
        if self.ansi {
            Renderer::styled()
        } else {
            Renderer::plain()
        }
        .term_width(
            self.term_width
                .unwrap_or(annotate_snippets::renderer::DEFAULT_TERM_WIDTH),
        )
        .decor_style(if self.unicode {
            DecorStyle::Unicode
        } else {
            DecorStyle::Ascii
        })
        .anonymized_snippet_line_numbers(self.anonymized_line_numbers)
        .anonymized_origin_line_numbers(self.anonymized_line_numbers)
    }
}

/// Encode links using OSC8: <https://github.com/Alhadis/OSC8-Adoption>
pub fn encode_ansi_url(link: &str, name: &str) -> String {
    format!("\x1b]8;;{link}\x1b\\{name}\x1b]8;;\x1b\\")
}

/// Probably not fully compliant, but will work for links generated from [`encode_ansi_url`]
fn strip_ansi_urls(text: &str) -> String {
    enum UrlStage {
        None,
        Start,
        End,
    }

    let mut output = String::new();

    let mut url_stage = UrlStage::None;

    for split in text.split("\x1b]8;;") {
        match url_stage {
            UrlStage::None => {
                output += split;
                url_stage = UrlStage::Start;
            }
            UrlStage::Start => {
                // Split contains <link>\x1b\\<name>
                if let Some((link, name)) = split.split_once("\x1b\\") {
                    output += name;
                    let _ = write!(output, " ({link})");
                    url_stage = UrlStage::End;
                } else {
                    // Something is unexpected!
                    // TODO: Trace a warning
                    return text.into();
                }
            }
            UrlStage::End => {
                // Same as None, but we have a \x1b\\ left
                output += split.trim_start_matches("\x1b\\");
                url_stage = UrlStage::Start;
            }
        }
    }

    output
}

pub trait Diagnostic: Debug + Send {
    fn severity(&self) -> Severity;
    fn as_report<'a>(&'a self, source: &'a str, path: &'a str) -> Vec<Group<'a>>;

    fn primary_span(&self) -> Span;
    fn title(&self) -> Cow<'static, str>;

    fn title_snippet(&self) -> Title<'static> {
        Level::from(self.severity()).primary_title(self.title())
    }
}

#[derive(Debug)]
struct SimpleReport(pub Severity, pub String);

impl Diagnostic for SimpleReport {
    fn severity(&self) -> Severity {
        self.0
    }

    fn as_report<'a>(&'a self, _source: &'a str, _path: &'a str) -> Vec<Group<'a>> {
        [Group::with_title(self.title_snippet())].into()
    }

    fn primary_span(&self) -> Span {
        Span::dummy()
    }

    fn title(&self) -> Cow<'static, str> {
        self.1.clone().into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Note,
    Help,
}

impl From<Severity> for Level<'_> {
    fn from(value: Severity) -> Self {
        match value {
            Severity::Error => Level::ERROR,
            Severity::Warning => Level::WARNING,
            Severity::Info => Level::INFO,
            Severity::Note => Level::NOTE,
            Severity::Help => Level::HELP,
        }
    }
}

#[derive(Debug)]
pub struct DynError {
    source: Option<Box<dyn Error + Send + 'static>>,
    message: String,
    location: &'static Location<'static>,
}

impl DynError {
    #[track_caller]
    pub fn new(message: impl Display) -> Self {
        Self {
            source: None,
            message: message.to_string(),
            location: Location::caller(),
        }
    }
}

impl Display for DynError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if f.alternate() {
            let mut infos = Vec::new();

            let mut source: Option<&dyn Error> = Some(self);

            while let Some(current) = source {
                infos.push((
                    current.to_string(),
                    current.downcast_ref::<DynError>().map(|e| e.location),
                ));
                source = current.source();
            }

            for (i, (message, location)) in infos.iter().enumerate() {
                let last = i == infos.len() - 1;

                writeln!(f, "● {message}")?;
                if let Some(location) = location {
                    if last {
                        writeln!(f, "╰ {location}")?;
                    } else {
                        writeln!(f, "├ {location}")?;
                    }
                }
                if !last {
                    writeln!(f, "│")?;
                }
            }
            Ok(())
        } else {
            write!(f, "{}", self.message)
        }
    }
}

impl Error for DynError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_ref().map(|e| {
            let x: &(dyn Error + Send) = Box::as_ref(e);
            let y: &dyn Error = x;
            y
        })
    }
}

pub trait ErrorExt: Error + Sized + Send + 'static {
    #[track_caller]
    fn with_context<D: Display>(self, f: impl FnOnce() -> D) -> DynError {
        DynError {
            source: Some(Box::new(self)),
            message: f().to_string(),
            location: Location::caller(),
        }
    }

    #[track_caller]
    fn context(self, message: impl Display) -> DynError {
        DynError {
            source: Some(Box::new(self)),
            message: message.to_string(),
            location: Location::caller(),
        }
    }

    #[track_caller]
    fn into_dyn_error(self) -> DynError {
        DynError {
            source: Some(Box::new(self)),
            message: String::new(),
            location: Location::caller(),
        }
    }
}

impl<E: Error + Send + Sized + 'static> ErrorExt for E {}

pub trait ResultExt<T, E: ErrorExt> {
    fn with_context<D: Display>(self, f: impl FnOnce() -> D) -> Result<T, DynError>;
    fn context<D: Display>(self, context: D) -> Result<T, DynError>;
    fn into_dyn_result(self) -> Result<T, DynError>;
}

impl<T, E: ErrorExt> ResultExt<T, E> for Result<T, E> {
    fn with_context<D: Display>(self, f: impl FnOnce() -> D) -> Result<T, DynError> {
        self.map_err(|e| e.with_context(f))
    }

    fn context<D: Display>(self, context: D) -> Result<T, DynError> {
        self.map_err(|e| e.context(context))
    }

    fn into_dyn_result(self) -> Result<T, DynError> {
        self.map_err(ErrorExt::into_dyn_error)
    }
}
