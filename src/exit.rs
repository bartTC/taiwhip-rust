//! The exit codes of the command line tool. Success is 0: there was
//! nothing to change, the changes were written, or stdin was sorted.

use std::process::ExitCode;

/// Why a run did not end in plain success.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// 1: the command line is invalid, or there are no paths and nothing is
    /// piped in.
    Usage = 1,
    /// 2: a dry run found files whose classes would be sorted. Stdin mode
    /// never uses it: an editor takes any code but 0 for a failure.
    WouldRewrite = 2,
    /// 3: a configuration file is missing or invalid, or so is a class
    /// pattern.
    Config = 3,
    /// 4: the paths matched no files.
    NoFiles = 4,
    /// 5: a file, stdin or stdout could not be read or written, including
    /// input that is not UTF-8. Takes precedence over `WouldRewrite`.
    Io = 5,
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> ExitCode {
        ExitCode::from(exit as u8)
    }
}
