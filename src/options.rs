//! The command line options. `bpaf` generates the parser and the help text
//! from the doc comments below, and follows the usual conventions: short
//! flags combine (`-wq`, `-vv`), and values attach either way (`-c FILE`,
//! `-cFILE`, `--configuration=FILE`).

use std::path::PathBuf;
use std::process::ExitCode;

use bpaf::Bpaf;

use crate::exit::Exit;

/// Sort Tailwind CSS classes in HTML and CSS files.
#[derive(Debug, Clone, Bpaf)]
#[bpaf(options, footer(FOOTER))]
pub struct Cli {
    /// Write changes to files (default: dry run)
    #[bpaf(short, long)]
    pub write: bool,

    /// Suppress output except errors and warnings
    #[bpaf(short, long)]
    pub quiet: bool,

    /// Increase output verbosity: -v for unchanged files and the summary,
    /// -vv for a diff of each file
    #[bpaf(short, long, req_flag(()), count)]
    pub verbose: usize,

    /// Load a configuration file, which overrides pyproject.toml settings
    #[bpaf(short, long, argument("FILE"))]
    pub configuration: Option<PathBuf>,

    /// Also process hidden files and files excluded by .gitignore when
    /// searching directories
    #[bpaf(long("no-ignore"))]
    pub no_ignore: bool,

    /// Show the version and exit
    #[bpaf(short('V'), long)]
    pub version: bool,

    /// Files, directories or glob patterns; omit to read from stdin.
    /// Directories are searched for HTML and CSS files, skipping hidden
    /// files and what .gitignore excludes
    #[bpaf(positional("PATH"))]
    pub paths: Vec<PathBuf>,
}

/// In bpaf's help markup, a line break followed by a space is kept as one,
/// with the rest of the indentation; a blank line would hide what follows.
const FOOTER: &str = "
 Examples:
   tailwhip index.html                       Check a single file (dry run)
   tailwhip src/templates/                   Check all HTML and CSS files below
   tailwhip src/ --write                     Sort them in place
   tailwhip index.html -vv                   Show a diff for each file
   echo '<p class=\"p-4 m-2\">' | tailwhip     Read stdin, write stdout
 
 Exit codes:
   0  Success: nothing to change, the changes were written, or stdin was sorted
   1  Invalid arguments, or no paths and nothing piped in
   2  Dry run: files would be rewritten
   3  Invalid configuration or class pattern
   4  The paths matched no files
   5  A file, stdin or stdout could not be read or written";

impl Cli {
    /// The options of this process, or the exit code once help, the
    /// version or a usage error was printed.
    pub fn parse() -> Result<Cli, ExitCode> {
        match cli().run_inner(bpaf::Args::current_args()) {
            Ok(cli) if cli.version => {
                println!("tailwhip {}", env!("CARGO_PKG_VERSION"));
                Err(ExitCode::SUCCESS)
            }
            Ok(cli) => Ok(cli),
            Err(failure) => {
                failure.print_message(100);
                if failure.exit_code() == 0 {
                    return Err(ExitCode::SUCCESS);
                }
                eprintln!("Run tailwhip --help for more information.");
                Err(Exit::Usage.into())
            }
        }
    }
}
