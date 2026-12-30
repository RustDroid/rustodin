use std::path::PathBuf;

use clap::{Args as ClapArgs, Parser, Subcommand, ValueEnum};
use rustodin_adb::RebootTarget;
use rustodin_core::{Lang, ModelNumber, catalog};
use rustodin_simulator::Scenario;

/// Inspect, check and install firmware on Samsung Galaxy devices.
///
/// Exit status: 0 success, 1 failure, 2 wrong usage, 3 incompatible firmware or
/// firmware that could not be verified.
#[derive(Debug, Parser)]
#[command(name = "rustodin-cli", version, max_term_width = 100)]
pub(crate) struct Args {
    /// Language of the messages: pt-BR or en-US.
    #[arg(long, global = true, value_parser = parse_lang)]
    pub lang: Option<Lang>,
    /// Show the technical log.
    #[arg(short, long, global = true)]
    pub verbose: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// List connected Samsung devices.
    Devices {
        /// Print JSON.
        #[arg(long)]
        json: bool,
        /// Ask a device in Download Mode for its model, even if that is off in
        /// the settings.
        #[arg(long)]
        query: bool,
        /// Show the serial number, which is hidden by default.
        #[arg(long)]
        show_serial: bool,
    },
    /// Check files, folders or ZIPs and compare them with the device.
    Analyze {
        #[command(flatten)]
        firmware: Firmware,
        /// Print JSON.
        #[arg(long)]
        json: bool,
        /// Save the compatibility report as text.
        #[arg(long, value_name = "FILE")]
        save_report: Option<PathBuf>,
        /// Save the comparison between the device and the firmware as text.
        #[arg(long, value_name = "FILE")]
        save_comparison: Option<PathBuf>,
    },
    /// Do everything a flash does, except writing.
    DryRun {
        #[command(flatten)]
        firmware: Firmware,
        /// Partition table to check the destinations with.
        #[arg(long, value_name = "FILE")]
        pit: Option<PathBuf>,
    },
    /// Write firmware to the simulator, or to a device with the experimental flag.
    Flash {
        #[command(flatten)]
        firmware: Firmware,
        /// Allow writing to a physical device. It worked on a single model so far.
        #[arg(long, requires = "confirm", conflicts_with = "simulate")]
        experimental_hardware: bool,
        /// Model of the device, typed as the confirmation that you want to write.
        #[arg(long, value_name = "MODEL", value_parser = parse_model)]
        confirm: Option<ModelNumber>,
        /// Leave the device in Download Mode at the end.
        #[arg(long)]
        no_reboot: bool,
    },
    /// Install a package through the recovery, with ADB Sideload.
    ///
    /// Restarts the device into the sideload, sends the package and copies the
    /// installation logs. Without --confirm it only shows what would be sent.
    Sideload {
        /// The .zip made for the recovery.
        file: PathBuf,
        /// Install it on the connected device.
        #[arg(long)]
        confirm: bool,
        /// Do not copy the installation logs.
        #[arg(long)]
        no_logs: bool,
    },
    /// Show what is inside a firmware file.
    Inspect {
        file: PathBuf,
        /// Decode every image to the end to find damage.
        #[arg(long)]
        check: bool,
    },
    /// Show a partition table, from a file or from the device.
    Pit {
        /// PIT file, or a CSC package that contains one. Without it, the device
        /// in Download Mode is read.
        file: Option<PathBuf>,
        /// Save the table read from the device.
        #[arg(short, long, value_name = "FILE", conflicts_with = "file")]
        output: Option<PathBuf>,
    },
    /// Calculate MD5 and SHA-256.
    Hash {
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Restart a device with USB debugging.
    Reboot { target: Reboot },
    /// Explain an error code, such as FW-BOOT-002.
    Explain { code: String },
    /// Read the offline guides.
    Guide {
        /// Name of the guide. Without it, all of them are listed.
        name: Option<String>,
        #[arg(short, long, conflicts_with = "name")]
        search: Option<String>,
    },
    /// Show past operations.
    History {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Write a report for asking for help, without personal data.
    Report { output: PathBuf },
    /// Create the small firmware set the simulator uses.
    Samples {
        folder: PathBuf,
        /// Damage one byte, to see how it is reported.
        #[arg(long)]
        corrupt: bool,
    },
}

#[derive(Debug, ClapArgs)]
pub(crate) struct Firmware {
    /// Files, folders or ZIPs.
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,
    /// Model or codename to compare with when the device does not report it.
    #[arg(long, value_parser = parse_device)]
    pub model: Option<String>,
    /// Ask a device in Download Mode for its model first, even if that is off
    /// in the settings.
    #[arg(long, conflicts_with = "simulate")]
    pub query: bool,
    /// Use the simulated device: success, incompatible-firmware,
    /// unlocked-bootloader, disconnect, timeout, corrupt-file, transfer-error
    /// or verification-failure.
    #[arg(long, value_name = "SCENARIO", value_parser = parse_scenario, num_args = 0..=1, default_missing_value = "success")]
    pub simulate: Option<Scenario>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Reboot {
    System,
    Recovery,
    Download,
    Sideload,
}

impl From<Reboot> for RebootTarget {
    fn from(target: Reboot) -> Self {
        match target {
            Reboot::System => Self::System,
            Reboot::Recovery => Self::Recovery,
            Reboot::Download => Self::Download,
            Reboot::Sideload => Self::Sideload,
        }
    }
}

fn parse_lang(text: &str) -> Result<Lang, String> {
    Lang::from_tag(text).ok_or_else(|| "use pt-BR or en-US".to_owned())
}

fn parse_model(text: &str) -> Result<ModelNumber, String> {
    ModelNumber::parse(text).ok_or_else(|| "expected a model such as SM-S918B".to_owned())
}

/// A model, or a codename such as `r8q`.
fn parse_device(text: &str) -> Result<String, String> {
    let known = catalog::by_codename(text).next().is_some();
    if known || ModelNumber::parse(text).is_some() {
        Ok(text.to_owned())
    } else {
        Err("expected a model such as SM-S918B or a codename such as dm3q".to_owned())
    }
}

fn parse_scenario(text: &str) -> Result<Scenario, String> {
    Scenario::from_name(text).ok_or_else(|| {
        let names: Vec<&str> = Scenario::ALL.iter().map(|s| s.name()).collect();
        format!("expected one of: {}", names.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_command_line_is_consistent() {
        Args::command().debug_assert();
    }

    #[test]
    fn a_codename_is_enough_to_compare_and_not_to_confirm() {
        let parse = |line: &str| Args::try_parse_from(line.split(' '));
        for model in ["SM-G781B", "r8q", "R8Q"] {
            let line = format!("rustodin-cli analyze fw --model {model}");
            assert!(parse(&line).is_ok(), "{model}");
        }
        assert!(parse("rustodin-cli analyze fw --model nothing").is_err());
        assert!(parse("rustodin-cli flash fw --experimental-hardware --confirm r8q").is_err());
    }

    #[test]
    fn writing_to_hardware_needs_both_flags() {
        let parse = |line: &str| Args::try_parse_from(line.split(' '));
        assert!(parse("rustodin-cli flash fw --experimental-hardware").is_err());
        assert!(parse("rustodin-cli flash fw --experimental-hardware --confirm SM-S918B").is_ok());
        assert!(
            parse("rustodin-cli flash fw --simulate success --experimental-hardware --confirm SM-S918B").is_err()
        );
    }
}
