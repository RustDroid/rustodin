use std::path::Path;

use rustodin_app::{App, scan_devices};
use rustodin_core::Lang;
use rustodin_diagnostics::ErrorCode;
use rustodin_guides::{Block, Category, Guide, NoteKind, Span, Target, all, find, search};
use rustodin_storage::OperationResult;

use super::Exit;
use crate::output;

pub(super) fn explain(code: &str, lang: Lang) -> Exit {
    let Some(code) = ErrorCode::parse(code) else {
        eprintln!("{}", lang.tf("cli.unknown_code", &[("code", code)]));
        return Exit::Failure;
    };
    let text = code.text(lang);
    println!("{code}: {}\n\n{}", text.name, text.what);
    for (title, items) in [
        ("diagnosis.causes", &text.causes),
        ("diagnosis.fixes", &text.fixes),
    ] {
        println!("\n{}", lang.t(title));
        for item in items {
            println!("  • {item}");
        }
    }
    println!();
    output::pairs(&[
        (
            lang.t("diagnosis.severity"),
            lang.t(code.severity().key()).to_owned(),
        ),
        (
            lang.t("diagnosis.retry"),
            lang.t(code.retry().key()).to_owned(),
        ),
        (
            lang.t("cli.guide"),
            format!("rustodin-cli guide {}", code.guide()),
        ),
    ]);
    Exit::Success
}

pub(super) fn guide(name: Option<&str>, query: Option<&str>, lang: Lang) -> Exit {
    if let Some(name) = name {
        let Some(guide) = find(lang, name) else {
            eprintln!("{}", lang.tf("cli.unknown_guide", &[("name", name)]));
            return Exit::Failure;
        };
        print_guide(guide);
        return Exit::Success;
    }
    let list = |guides: &mut dyn Iterator<Item = &Guide>| {
        output::columns(
            &guides
                .map(|g| vec![g.slug.to_owned(), g.title.clone()])
                .collect::<Vec<_>>(),
        );
    };
    if let Some(query) = query {
        let found = search(lang, query);
        if found.is_empty() {
            println!("{}", lang.t("cli.nothing_found"));
        }
        list(&mut found.into_iter());
        return Exit::Success;
    }
    for category in Category::ALL {
        println!("{}", lang.t(category.key()));
        list(&mut all(lang).iter().filter(|g| g.category == category));
        println!();
    }
    Exit::Success
}

fn print_guide(guide: &Guide) {
    let line = |spans: &[Span]| {
        spans
            .iter()
            .map(|span| match span {
                Span::Link(text, Target::Guide(slug)) => format!("{text} [{slug}]"),
                Span::Link(text, Target::Web(url)) => format!("{text} <{url}>"),
                other => other.text().to_owned(),
            })
            .collect::<String>()
    };
    println!(
        "{}\n{}\n",
        guide.title,
        "=".repeat(guide.title.chars().count())
    );
    for block in &guide.blocks {
        match block {
            Block::Heading(_, title) => println!("{title}\n{}", "-".repeat(title.chars().count())),
            Block::Paragraph(spans) => println!("{}", line(spans)),
            Block::Bullets(items) => items.iter().for_each(|i| println!("  • {}", line(i))),
            Block::Steps(items) => {
                items
                    .iter()
                    .enumerate()
                    .for_each(|(n, i)| println!("  {}. {}", n + 1, line(i)));
            }
            Block::Note(kind, spans) => {
                let mark = match kind {
                    NoteKind::Note => "ℹ",
                    NoteKind::Tip => "💡",
                    NoteKind::Warning => "⚠",
                    NoteKind::Caution => "⛔",
                };
                println!("{mark} {}", line(spans));
            }
            Block::Table(rows) => {
                output::columns(
                    &rows
                        .iter()
                        .map(|r| r.iter().map(|c| line(c)).collect())
                        .collect::<Vec<_>>(),
                );
            }
            Block::Code(text) => println!("{text}"),
            Block::Diagram(diagram) => {
                for edge in &diagram.edges {
                    let label = edge
                        .label
                        .as_ref()
                        .map(|l| format!(" ({l})"))
                        .unwrap_or_default();
                    println!(
                        "  {} →{label} {}",
                        diagram.nodes[edge.from], diagram.nodes[edge.to]
                    );
                }
            }
        }
        println!();
    }
}

pub(super) fn history(app: &App, as_json: bool, lang: Lang) -> Exit {
    let entries = app.storage().history();
    if as_json {
        println!("{:#}", serde_json::json!(entries));
        return Exit::Success;
    }
    if entries.is_empty() {
        println!("{}", lang.t("cli.no_history"));
    }
    let rows: Vec<Vec<String>> = entries
        .iter()
        .map(|entry| {
            let result = match entry.result {
                OperationResult::Success => "PASS",
                OperationResult::Unconfirmed => "SENT",
                OperationResult::Failure => "FAIL",
            };
            vec![
                entry.at.format("%Y-%m-%d %H:%M").to_string(),
                result.to_owned(),
                lang.t(entry.operation.key()).to_owned(),
                entry.model.clone().unwrap_or_else(|| "-".to_owned()),
                lang.bytes(entry.bytes),
                entry.code.map(|c| c.to_string()).unwrap_or_default(),
            ]
        })
        .collect();
    output::columns(&rows);
    Exit::Success
}

pub(super) fn report(app: &mut App, path: &Path, lang: Lang) -> Exit {
    app.observe(&scan_devices(&app.adb()));
    match std::fs::write(path, app.support_report()) {
        Ok(()) => {
            println!(
                "{}",
                lang.tf("cli.report_saved", &[("file", &path.display().to_string())])
            );
            Exit::Success
        }
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            Exit::Failure
        }
    }
}
