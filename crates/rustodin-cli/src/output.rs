//! Text output shared by the commands.

use std::io::{IsTerminal, Write, stderr};
use std::sync::{Arc, Mutex, OnceLock};

use rustodin_app::{App, Event, OperationReport, ProgressUpdate, StepOutcome};
use rustodin_core::{AppState, FirmwareFact, Lang, Sanitizer, format};
use rustodin_diagnostics::Diagnosis;
use rustodin_validator::{Outcome, Report, Verdict};

/// Prints `label: value` lines with the values aligned.
pub(crate) fn pairs(rows: &[(&str, String)]) {
    let width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0);
    for (label, value) in rows {
        let gap = width - label.chars().count();
        out!("  {label}:{:gap$} {value}", "");
    }
}

/// Prints rows in columns. The last column is not padded.
pub(crate) fn columns(rows: &[Vec<String>]) {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..count)
        .map(|i| {
            rows.iter()
                .filter_map(|r| r.get(i))
                .map(|c| c.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    for row in rows {
        let mut line = String::from(" ");
        for (index, cell) in row.iter().enumerate() {
            line.push(' ');
            line.push_str(cell);
            if index + 1 < row.len() {
                line.push_str(&" ".repeat(widths[index] - cell.chars().count() + 1));
            }
        }
        out!("{}", line.trim_end());
    }
}

/// What happened while a command ran, gathered from the events.
#[derive(Debug, Default)]
pub(crate) struct Outcomes {
    pub problems: Vec<Diagnosis>,
}

/// Creates the application with a sink that shows progress on standard error,
/// so that standard output only carries the result.
pub(crate) fn open(lang: Option<Lang>, verbose: bool) -> (App, Arc<Mutex<Outcomes>>) {
    let outcomes = Arc::new(Mutex::new(Outcomes::default()));
    let shared = Arc::clone(&outcomes);
    let mut progress = ProgressLine::default();
    let mut waited = false;
    // Known only after the settings are read, which happens below.
    let language = Arc::new(OnceLock::new());
    let known = Arc::clone(&language);
    let mut app = App::for_user(Box::new(move |event| match event {
        Event::Progress(update) => {
            progress.show(&update, known.get().copied().unwrap_or_default());
        }
        Event::Problem(diagnosis) => {
            progress.clear();
            if let Ok(mut outcomes) = shared.lock() {
                outcomes.problems.push(diagnosis);
            }
        }
        Event::Finished(_) => progress.clear(),
        Event::Changed(snapshot) => {
            let waiting = snapshot.state == AppState::Waiting;
            if waiting && !waited {
                let lang = known.get().copied().unwrap_or_default();
                err!("{}…", lang.t("log.sideload_wait"));
            }
            waited = waiting;
        }
    }));
    app.adjust(|settings| {
        settings.language = lang.or(settings.language);
        settings.technical_log |= verbose;
    });
    language.get_or_init(|| app.settings().lang());
    (app, outcomes)
}

#[derive(Debug, Default)]
struct ProgressLine {
    width: usize,
    last: Option<u32>,
}

impl ProgressLine {
    fn show(&mut self, update: &ProgressUpdate, lang: Lang) {
        let Some(fraction) = update.fraction().filter(|_| stderr().is_terminal()) else {
            return;
        };
        let step = (fraction * 1000.0) as u32;
        if self.last == Some(step) {
            return;
        }
        self.last = Some(step);
        let about = if update.approximate { "~" } else { "" };
        let mut line = format!(
            "{about}{:5.1}%  {}",
            fraction * 100.0,
            format::clock(update.elapsed)
        );
        if let Some(speed) = update.bytes_per_second {
            line.push_str(&format!("  {}/s", lang.bytes(speed as u64)));
        }
        if let Some(item) = &update.item {
            line.push_str(&format!("  {item}"));
        }
        let width = line.chars().count();
        let blank = " ".repeat(self.width.saturating_sub(width));
        let mut screen = stderr();
        let _ = write!(screen, "\r{line}{blank}").and_then(|()| screen.flush());
        self.width = width;
    }

    fn clear(&mut self) {
        if self.width > 0 {
            let _ = write!(stderr(), "\r{}\r", " ".repeat(self.width));
            self.width = 0;
        }
        self.last = None;
    }
}

pub(crate) const fn verdict_icon(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Compatible => "🟢",
        Verdict::Attention => "🟡",
        Verdict::Incompatible => "🔴",
        Verdict::NotVerified => "⚪",
    }
}

pub(crate) fn compatibility(report: &Report, lang: Lang) {
    out!(
        "{} {}",
        verdict_icon(report.verdict),
        lang.t(report.verdict.key())
    );
    out!("{}\n", lang.t(report.verdict.meaning_key()));
    for check in &report.checks {
        let mark = match check.outcome {
            Outcome::Pass => "✔",
            Outcome::Attention => "!",
            Outcome::Fail => "✘",
            Outcome::Unknown => "?",
        };
        let code = check.code.map(|c| format!(" [{c}]")).unwrap_or_default();
        out!(
            "  {mark} {}: {}{code}",
            check.title(lang),
            check.explanation(lang)
        );
    }
}

pub(crate) fn firmware(app: &App, lang: Lang) {
    let snapshot = app.snapshot();
    out!("{}", lang.t("cli.files"));
    let mut rows = Vec::new();
    for (slot, package) in snapshot.firmware.packages() {
        rows.push(vec![
            slot.to_string(),
            package.kind.value.to_string(),
            lang.bytes(package.len),
            package
                .version
                .as_ref()
                .map(|v| v.value.raw.clone())
                .unwrap_or_default(),
            package.file_name(),
        ]);
    }
    columns(&rows);
    let facts: Vec<(&str, String)> = FirmwareFact::ALL
        .iter()
        .filter_map(|fact| {
            let value = snapshot.firmware_fact(*fact)?;
            let origin = format!(
                "{}, {}",
                lang.t(value.source.key()),
                lang.t(value.confidence.key())
            );
            Some((lang.t(fact.key()), format!("{} ({origin})", value.value)))
        })
        .collect();
    out!("\n{}", lang.t("cli.firmware"));
    pairs(&facts);
    out!();
}

pub(crate) fn operation(report: &OperationReport, lang: Lang) {
    for step in &report.steps {
        let mark = match step.outcome {
            StepOutcome::Passed => "✔",
            StepOutcome::Attention => "!",
            StepOutcome::Failed => "✘",
            StepOutcome::NeedsHardware => "…",
        };
        out!("  {mark} {}", step.text(lang));
    }
    if !report.partitions.is_empty() {
        out!(
            "\n  {}: {}",
            lang.t("cli.partitions"),
            report.partitions.join(", ")
        );
    }
    let result = match (report.success, report.confirmed) {
        (true, true) => "PASS",
        (true, false) => "SENT",
        (false, _) => "FAIL",
    };
    out!(
        "\n{result}: {} · {} · {}",
        lang.t(report.operation.key()),
        lang.bytes(report.bytes),
        format::clock(report.elapsed)
    );
}

/// Prints everything that went wrong, once per code.
pub(crate) fn problems(outcomes: &Mutex<Outcomes>, lang: Lang, sanitizer: &Sanitizer) -> bool {
    let Ok(outcomes) = outcomes.lock() else {
        return true;
    };
    let mut seen = Vec::new();
    for diagnosis in &outcomes.problems {
        if !seen.contains(&diagnosis.code) {
            seen.push(diagnosis.code);
            err!("{}", diagnosis.render(lang, sanitizer));
            err!("rustodin-cli guide {}\n", diagnosis.code.guide());
        }
    }
    !seen.is_empty()
}
