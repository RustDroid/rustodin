//! The guides themselves: complete, linked and equal in both languages.

use rustodin_core::Lang;
use rustodin_guides::{Block, Target, all, find, search};

#[test]
fn both_languages_have_the_same_structure() {
    for (english, portuguese) in all(Lang::EnUs).iter().zip(all(Lang::PtBr)) {
        assert_eq!(english.slug, portuguese.slug);
        let shape = |blocks: &[Block]| {
            blocks
                .iter()
                .map(std::mem::discriminant)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shape(&english.blocks),
            shape(&portuguese.blocks),
            "{}",
            english.slug
        );
    }
}

#[test]
fn every_guide_has_a_title_a_summary_and_valid_links() {
    for lang in Lang::ALL {
        for guide in all(lang) {
            assert_ne!(guide.title, guide.slug);
            assert!(guide.summary.len() > 40, "{}", guide.slug);
            for link in guide.blocks.iter().flat_map(Block::links) {
                match link {
                    Target::Guide(slug) => {
                        assert!(find(lang, slug).is_some(), "{} links to {slug}", guide.slug);
                    }
                    Target::Web(url) => assert!(url.starts_with("https://"), "{url}"),
                }
            }
        }
    }
}

#[test]
fn diagrams_are_understood() {
    let mut diagrams = 0;
    for guide in all(Lang::PtBr) {
        for block in &guide.blocks {
            match block {
                Block::Diagram(_) => diagrams += 1,
                Block::Code(text) => assert!(!text.contains("flowchart"), "{}", guide.slug),
                _ => {}
            }
        }
    }
    assert!(diagrams >= 5);
}

#[test]
fn search_ignores_case_and_accents() {
    let found = search(Lang::PtBr, "NAO DETECTADO");
    assert_eq!(found.first().map(|g| g.slug), Some("device-not-detected"));
    assert!(
        search(Lang::EnUs, "home_csc")
            .iter()
            .any(|g| g.slug == "csc-home-csc")
    );
    assert!(search(Lang::EnUs, "zzzz").is_empty());
}
