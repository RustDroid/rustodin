//! The small part of Markdown the guides use.

use crate::Diagram;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Another guide, by slug.
    Guide(String),
    Web(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    Text(String),
    Strong(String),
    Code(String),
    Link(String, Target),
}

impl Span {
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Text(t) | Self::Strong(t) | Self::Code(t) | Self::Link(t, _) => t,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    Note,
    Tip,
    Warning,
    Caution,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(u8, String),
    Paragraph(Vec<Span>),
    Bullets(Vec<Vec<Span>>),
    Steps(Vec<Vec<Span>>),
    Note(NoteKind, Vec<Span>),
    /// The first row is the header.
    Table(Vec<Vec<Vec<Span>>>),
    Code(String),
    Diagram(Diagram),
}

pub(crate) fn plain(spans: &[Span]) -> String {
    spans.iter().map(Span::text).collect()
}

impl Block {
    /// All the words, without markup.
    #[must_use]
    pub fn text(&self) -> String {
        let many = |items: &[Vec<Span>]| {
            items
                .iter()
                .map(|i| plain(i))
                .collect::<Vec<_>>()
                .join("\n")
        };
        match self {
            Self::Heading(_, text) | Self::Code(text) => text.clone(),
            Self::Paragraph(spans) | Self::Note(_, spans) => plain(spans),
            Self::Bullets(items) | Self::Steps(items) => many(items),
            Self::Table(rows) => rows.iter().map(|r| many(r)).collect::<Vec<_>>().join("\n"),
            Self::Diagram(diagram) => diagram.nodes.join("\n"),
        }
    }

    /// Every link in the block.
    #[must_use]
    pub fn links(&self) -> Vec<&Target> {
        let spans: Vec<&Span> = match self {
            Self::Paragraph(spans) | Self::Note(_, spans) => spans.iter().collect(),
            Self::Bullets(items) | Self::Steps(items) => items.iter().flatten().collect(),
            Self::Table(rows) => rows.iter().flatten().flatten().collect(),
            _ => Vec::new(),
        };
        spans
            .into_iter()
            .filter_map(|s| match s {
                Span::Link(_, target) => Some(target),
                _ => None,
            })
            .collect()
    }
}

pub(crate) fn parse(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            continue;
        }
        // Takes the following lines while `keep` accepts them.
        let mut more = |keep: &dyn Fn(&str) -> bool| {
            let mut taken = vec![trimmed.to_owned()];
            while let Some(next) = lines.next_if(|l| keep(l)) {
                taken.push(next.trim_end().to_owned());
            }
            taken
        };
        if let Some(kind) = trimmed.strip_prefix("```") {
            let kind = kind.to_owned();
            let body: Vec<String> = more(&|l| !l.starts_with("```")).split_off(1);
            lines.next();
            blocks.push(match Diagram::parse(&body).filter(|_| kind == "mermaid") {
                Some(diagram) => Block::Diagram(diagram),
                None => Block::Code(body.join("\n")),
            });
        } else if trimmed.starts_with('#') {
            let level = trimmed.bytes().take_while(|b| *b == b'#').count();
            let title = trimmed[level..].trim().to_owned();
            blocks.push(Block::Heading(u8::try_from(level).unwrap_or(6), title));
        } else if trimmed.starts_with("> [!") {
            let taken = more(&|l| l.starts_with('>'));
            let kind = match taken[0].as_str() {
                "> [!TIP]" => NoteKind::Tip,
                "> [!WARNING]" => NoteKind::Warning,
                "> [!CAUTION]" => NoteKind::Caution,
                _ => NoteKind::Note,
            };
            let body: Vec<&str> = taken[1..]
                .iter()
                .map(|l| l.trim_start_matches('>').trim())
                .collect();
            blocks.push(Block::Note(kind, spans(&body.join(" "))));
        } else if trimmed.starts_with('|') {
            let rows = more(&|l| l.starts_with('|'));
            let rows = rows
                .iter()
                .filter(|r| !r.trim_matches(['|', '-', ' ', ':']).is_empty())
                .map(|r| {
                    r.trim_matches('|')
                        .split('|')
                        .map(|c| spans(c.trim()))
                        .collect()
                })
                .collect();
            blocks.push(Block::Table(rows));
        } else if is_bullet(trimmed) || step(trimmed).is_some() {
            let ordered = step(trimmed).is_some();
            let taken = more(&|l| is_bullet(l) || step(l).is_some() || l.starts_with("  "));
            let mut items: Vec<String> = Vec::new();
            for line in &taken {
                match step(line).or_else(|| line.strip_prefix("- ")) {
                    Some(start) => items.push(start.to_owned()),
                    None => {
                        if let Some(last) = items.last_mut() {
                            last.push(' ');
                            last.push_str(line.trim());
                        }
                    }
                }
            }
            let items = items.iter().map(|i| spans(i)).collect();
            blocks.push(if ordered {
                Block::Steps(items)
            } else {
                Block::Bullets(items)
            });
        } else {
            let taken = more(&|l| {
                !l.trim().is_empty()
                    && !l.starts_with(['#', '>', '|', '`'])
                    && !is_bullet(l)
                    && step(l).is_none()
            });
            blocks.push(Block::Paragraph(spans(&taken.join(" "))));
        }
    }
    blocks
}

fn is_bullet(line: &str) -> bool {
    line.starts_with("- ")
}

/// The text of a numbered item such as `2. Connect the cable`.
fn step(line: &str) -> Option<&str> {
    let (number, rest) = line.split_once(". ")?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(rest)
}

fn spans(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut pending = String::new();
    while !rest.is_empty() {
        let found = if let Some(tail) = rest.strip_prefix("**") {
            tail.split_once("**")
                .map(|(t, r)| (Span::Strong(t.to_owned()), r))
        } else if let Some(tail) = rest.strip_prefix('`') {
            tail.split_once('`')
                .map(|(t, r)| (Span::Code(t.to_owned()), r))
        } else if let Some(tail) = rest.strip_prefix('[') {
            tail.split_once("](").and_then(|(label, tail)| {
                let (target, r) = tail.split_once(')')?;
                Some((Span::Link(label.to_owned(), link(target)), r))
            })
        } else {
            None
        };
        match found {
            Some((span, tail)) => {
                if !pending.is_empty() {
                    out.push(Span::Text(std::mem::take(&mut pending)));
                }
                out.push(span);
                rest = tail;
            }
            None => {
                let mut chars = rest.chars();
                pending.extend(chars.next());
                rest = chars.as_str();
            }
        }
    }
    if !pending.is_empty() {
        out.push(Span::Text(pending));
    }
    out
}

fn link(target: &str) -> Target {
    match target.strip_suffix(".md") {
        Some(slug) if !target.contains('/') => Target::Guide(slug.to_owned()),
        _ => Target::Web(target.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_block() {
        let blocks = parse(
            "# Title\n\nFirst **bold** `code`\ncontinues [here](other.md).\n\n- one\n  more\n- two\n\n1. a\n2. b\n\n> [!WARNING]\n> Careful\n> now.\n\n| A | B |\n|---|---|\n| 1 | [w](https://e.org) |\n\n```\nraw\n```\n",
        );
        assert_eq!(blocks[0], Block::Heading(1, "Title".into()));
        let Block::Paragraph(spans) = &blocks[1] else {
            unreachable!("{:?}", blocks[1])
        };
        assert_eq!(plain(spans), "First bold code continues here.");
        assert_eq!(blocks[1].links(), [&Target::Guide("other".into())]);
        assert!(
            matches!(&blocks[2], Block::Bullets(i) if i.len() == 2 && plain(&i[0]) == "one more")
        );
        assert!(matches!(&blocks[3], Block::Steps(i) if i.len() == 2));
        assert_eq!(
            blocks[4],
            Block::Note(NoteKind::Warning, vec![Span::Text("Careful now.".into())])
        );
        assert!(matches!(&blocks[5], Block::Table(rows) if rows.len() == 2));
        assert_eq!(blocks[5].links(), [&Target::Web("https://e.org".into())]);
        assert_eq!(blocks[6], Block::Code("raw".into()));
    }

    #[test]
    fn unfinished_markup_stays_as_text() {
        assert_eq!(spans("a ** b ` c [d"), [Span::Text("a ** b ` c [d".into())]);
    }
}
