use std::sync::OnceLock;

use rustodin_core::Lang;

use crate::Block;
use crate::markdown::{parse, plain};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Basics,
    StockRom,
    CustomRecovery,
    Diagnosis,
}

impl Category {
    pub const ALL: [Self; 4] = [
        Self::Basics,
        Self::StockRom,
        Self::CustomRecovery,
        Self::Diagnosis,
    ];

    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Basics => "guide.basics",
            Self::StockRom => "guide.stock_rom",
            Self::CustomRecovery => "guide.custom_recovery",
            Self::Diagnosis => "guide.diagnosis",
        }
    }
}

#[derive(Debug)]
pub struct Guide {
    pub slug: &'static str,
    pub category: Category,
    pub title: String,
    /// First paragraph, shown in the list.
    pub summary: String,
    pub blocks: Vec<Block>,
    /// Lower-case text without accents, for searching.
    haystack: String,
}

macro_rules! catalog {
    ($($category:ident { $($slug:literal),+ $(,)? })+) => {
        const ENTRIES: &[(&str, Category, &str, &str)] = &[$($((
            $slug,
            Category::$category,
            include_str!(concat!("../../../guides/en-US/", $slug, ".md")),
            include_str!(concat!("../../../guides/pt-BR/", $slug, ".md")),
        ),)+)+];
    };
}

catalog! {
    Basics {
        "what-is-firmware",
        "download-mode",
        "recovery-mode",
        "adb-and-download-mode",
        "usb-debugging",
        "check-model",
        "bootloader-revision",
        "backup",
        "prepare-computer",
        "test-by-reading",
        "adb-sideload",
    }
    StockRom {
        "flash-stock-rom",
        "choose-firmware",
        "check-compatibility",
        "firmware-files",
        "csc-home-csc",
        "data-loss",
        "follow-progress",
        "after-install",
        "failed-install",
    }
    CustomRecovery {
        "custom-recovery",
        "stock-vs-custom-recovery",
        "recovery-compatibility",
        "recovery-risks",
        "warranty-knox",
        "unlock-requirements",
        "recovery-docs",
    }
    Diagnosis {
        "device-not-detected",
        "driver",
        "usb-disconnected",
        "corrupted-firmware",
        "model-mismatch",
        "bootloader-incompatible",
        "device-not-booting",
        "stuck-in-download-mode",
        "partition-errors",
        "failure-codes",
        "when-to-stop",
    }
}

/// Every guide in reading order.
#[must_use]
pub fn all(lang: Lang) -> &'static [Guide] {
    static ENGLISH: OnceLock<Vec<Guide>> = OnceLock::new();
    static PORTUGUESE: OnceLock<Vec<Guide>> = OnceLock::new();
    let cell = match lang {
        Lang::EnUs => &ENGLISH,
        Lang::PtBr => &PORTUGUESE,
    };
    cell.get_or_init(|| {
        ENTRIES
            .iter()
            .map(|(slug, category, english, portuguese)| {
                let text = match lang {
                    Lang::EnUs => english,
                    Lang::PtBr => portuguese,
                };
                load(slug, *category, text)
            })
            .collect()
    })
}

fn load(slug: &'static str, category: Category, text: &str) -> Guide {
    let mut blocks = parse(text);
    let title = match blocks.first() {
        Some(Block::Heading(_, title)) => title.clone(),
        _ => slug.to_owned(),
    };
    if !blocks.is_empty() {
        blocks.remove(0);
    }
    let summary = blocks
        .iter()
        .find_map(|b| match b {
            Block::Paragraph(spans) => Some(plain(spans)),
            _ => None,
        })
        .unwrap_or_default();
    let words: Vec<String> = blocks.iter().map(Block::text).collect();
    let haystack = fold(&format!("{title}\n{slug}\n{}", words.join("\n")));
    Guide {
        slug,
        category,
        title,
        summary,
        blocks,
        haystack,
    }
}

#[must_use]
pub fn find(lang: Lang, slug: &str) -> Option<&'static Guide> {
    all(lang).iter().find(|g| g.slug == slug)
}

/// Guides that contain every word of the query. Titles come first.
#[must_use]
pub fn search(lang: Lang, query: &str) -> Vec<&'static Guide> {
    let query = fold(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<&Guide> = all(lang)
        .iter()
        .filter(|g| words.iter().all(|w| g.haystack.contains(w)))
        .collect();
    found.sort_by_key(|g| {
        let title = fold(&g.title);
        !words.iter().all(|w| title.contains(w))
    });
    found
}

/// Lower case without Portuguese accents, so "nao" finds "não".
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}
