mod device;
mod files;
mod firmware;
mod reading;
mod sideload;

use std::process::ExitCode;

use crate::args::{Args, Command};
use crate::output;

/// Exit status, documented in the help text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Exit {
    Success,
    Failure,
    NotCompatible,
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        match exit {
            Exit::Success => Self::SUCCESS,
            Exit::Failure => Self::from(1),
            Exit::NotCompatible => Self::from(3),
        }
    }
}

pub(crate) fn run(args: Args) -> Exit {
    let (mut app, outcomes) = output::open(args.lang, args.verbose);
    let lang = app.settings().lang();
    let app = &mut app;
    let exit = match args.command {
        Command::Devices {
            json,
            query,
            show_serial,
        } => device::list(app, json, query, show_serial),
        Command::Reboot { target } => device::reboot(app, target.into()),
        Command::Analyze {
            firmware,
            json,
            save_report,
            save_comparison,
        } => {
            let exit = firmware::analyze(app, &firmware, json);
            if let Some(path) = save_report {
                app.save_compatibility(&path);
            }
            if let Some(path) = save_comparison {
                app.save_comparison(&path);
            }
            exit
        }
        Command::DryRun { firmware, pit } => firmware::dry_run(app, &firmware, pit),
        Command::Flash {
            firmware,
            experimental_hardware,
            confirm,
            no_reboot,
        } => {
            let hardware = confirm.filter(|_| experimental_hardware);
            firmware::flash(app, &firmware, hardware, !no_reboot)
        }
        Command::Sideload {
            file,
            confirm,
            no_logs,
        } => sideload::run(app, &file, confirm, !no_logs),
        Command::Inspect { file, check } => files::inspect(&file, check, lang),
        Command::Pit { file, output } => files::pit(app, file.as_deref(), output.as_deref(), lang),
        Command::Hash { files } => files::hash(&files, lang),
        Command::Samples { folder, corrupt } => files::samples(&folder, corrupt),
        Command::Explain { code } => reading::explain(&code, lang),
        Command::Guide { name, search } => reading::guide(name.as_deref(), search.as_deref(), lang),
        Command::History { json } => reading::history(app, json, lang),
        Command::Report { output } => reading::report(app, &output, lang),
    };
    let sanitizer = app.log().sanitizer();
    if args.verbose {
        for record in app.log().view().records {
            eprintln!("{}", record.line(lang, true));
        }
    }
    let failed = output::problems(&outcomes, lang, &sanitizer);
    if failed && exit == Exit::Success {
        Exit::Failure
    } else {
        exit
    }
}
