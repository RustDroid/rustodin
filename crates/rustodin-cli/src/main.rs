//! Rustodin without a window. It follows the same rules as the interface,
//! because both only call `rustodin-app`.

#[macro_use]
mod say;
mod args;
mod commands;
mod output;

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let args = args::Args::parse();
    commands::run(args).into()
}
