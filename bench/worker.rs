use std::io;
use std::process::{Command, ExitCode};

fn main() -> io::Result<ExitCode> {
    match std::env::args().nth(1).as_deref() {
        Some("--ready") => Ok(ExitCode::SUCCESS),
        Some(_) => Ok(ExitCode::FAILURE),
        None => {
            // Inherit the supervisor's group and progress pipe, including on cancellation.
            let status = Command::new("ffmpeg")
                .args(include_str!("ffmpeg.args").split_ascii_whitespace())
                .status()?;
            Ok(if status.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
    }
}
