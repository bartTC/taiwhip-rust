//! The tailwhip command line interface.

mod exit;
mod options;

use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;
use std::time::Instant;

use tailwhip::config::{Config, find_pyproject, verbosity};
use tailwhip::console::{Console, style};
use tailwhip::files::{Options, apply_changes, common_dir};
use tailwhip::process::Processor;

use crate::exit::Exit;
use crate::options::Cli;

fn main() -> ExitCode {
    let cli = match Cli::parse() {
        Ok(cli) => cli,
        Err(code) => return code,
    };

    // Setup configuration values ---------------------------------------------

    if let Some(file) = &cli.configuration
        && !file.exists()
    {
        eprintln!("Custom configuration file {} not found.", file.display());
        return Exit::Config.into();
    }

    let mut config = Config::default();

    // 1. The nearest pyproject.toml overrides the defaults: nearest to the
    //    paths being processed, so that running against another project
    //    uses its settings, or to the current directory for stdin
    let cwd = std::env::current_dir().unwrap_or_default();
    let search_from = if cli.paths.is_empty() {
        cwd.clone()
    } else {
        common_dir(&cli.paths, &cwd)
    };
    if let Some(pyproject) = find_pyproject(&search_from)
        && let Err(error) = config.apply_pyproject(&pyproject)
    {
        eprintln!("{error}");
        return Exit::Config.into();
    }

    // 2. A custom configuration file overrides pyproject.toml
    if let Some(file) = &cli.configuration
        && let Err(error) = config.apply_file(file)
    {
        eprintln!("{error}");
        return Exit::Config.into();
    }

    // 3. Command line options override everything
    if cli.write {
        config.write_mode = true;
    }
    if cli.quiet {
        config.verbosity = verbosity::QUIET;
    } else if cli.verbose > 0 {
        config.verbosity = u8::try_from(cli.verbose)
            .unwrap_or(u8::MAX)
            .saturating_add(1);
    }

    let processor = match Processor::new(&config) {
        Ok(processor) => processor,
        Err(error) => {
            eprintln!("{error}");
            return Exit::Config.into();
        }
    };

    // Handle stdin mode -------------------------------------------------------

    // Without paths and with stdin being piped (not a TTY), process stdin to stdout
    if cli.paths.is_empty() && !io::stdin().is_terminal() {
        return run_stdin(&processor);
    }

    let console = Console::new(cli.quiet);

    if cli.paths.is_empty() {
        console.error(console.style(
            style::RED,
            "Error: No paths provided. Provide file paths or pipe content to stdin.",
        ));
        return Exit::Usage.into();
    }

    // Handle file mode --------------------------------------------------------

    configure_thread_pool();
    let start = Instant::now();
    let summary = apply_changes(
        &cli.paths,
        &Options {
            processor: &processor,
            console: &console,
            default_globs: &config.default_globs,
            skip_ignored: !cli.no_ignore,
            write_mode: config.write_mode,
            verbosity: config.verbosity,
        },
    );
    let duration = start.elapsed();

    if !summary.found_any {
        console.error(console.style(style::RED, "Error: No files found"));
        return Exit::NoFiles.into();
    }

    if config.verbosity >= verbosity::VERBOSE {
        if !config.write_mode {
            console.print(format_args!(
                "\n⚠ Dry Run. No files were actually written. Use {} to write changes.",
                console.style(style::IMPORTANT, " --write ")
            ));
        }
        console.print(format_args!(
            "⏱ Completed in {} for {} files. {}",
            console.style(
                style::HIGHLIGHT,
                &format_args!("{:.3}s", duration.as_secs_f64())
            ),
            summary.changed,
            console.style(style::DIM, &format_args!("({} skipped)", summary.skipped)),
        ));
    }

    if summary.failed > 0 {
        Exit::Io.into()
    } else if summary.changed > 0 && !config.write_mode {
        Exit::WouldRewrite.into()
    } else {
        ExitCode::SUCCESS
    }
}

/// Threads for file mode, unless `RAYON_NUM_THREADS` says otherwise. Most
/// of the work in a real project is reading directories and files, and on
/// macOS that got slower with more threads: 250 templates in a tree of
/// 5,000 files took 7 ms on six threads and 12 ms on sixteen. Sorting the
/// classes of a large file keeps using every core: stdin mode leaves the
/// pool alone.
const MAX_FILE_THREADS: usize = 6;

fn configure_thread_pool() {
    if std::env::var_os("RAYON_NUM_THREADS").is_some() {
        return;
    }
    let threads = std::thread::available_parallelism()
        .map_or(1, |cores| cores.get())
        .min(MAX_FILE_THREADS);
    // Fails only if the pool already exists, which leaves it as it is
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global();
}

/// Read all of stdin, sort its classes and write the result to stdout.
/// Input that is not valid UTF-8 is passed through unchanged.
fn run_stdin(processor: &Processor) -> ExitCode {
    let mut input = Vec::new();
    if let Err(error) = io::stdin().lock().read_to_end(&mut input) {
        eprintln!("Unable to read stdin: {error}");
        return Exit::Io.into();
    }

    let (output, status) = match std::str::from_utf8(&input) {
        Ok(text) => (
            processor.process_text(text).into_owned().into_bytes(),
            ExitCode::SUCCESS,
        ),
        Err(_) => {
            eprintln!("Error: stdin is not valid UTF-8; passing it through unchanged.");
            (input, Exit::Io.into())
        }
    };

    let mut stdout = io::stdout().lock();
    if stdout
        .write_all(&output)
        .and_then(|_| stdout.flush())
        .is_err()
    {
        return Exit::Io.into();
    }
    status
}
