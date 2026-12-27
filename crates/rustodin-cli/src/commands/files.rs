use std::path::{Path, PathBuf};

use rustodin_app::{App, scan_devices};
use rustodin_core::{Lang, format};
use rustodin_diagnostics::Coded;
use rustodin_firmware::{
    Compression, FirmwareError, Job, Package, hash::hash_file, reader::check_image,
};
use rustodin_pit::Pit;

use super::Exit;
use crate::output;

fn report(error: &FirmwareError, lang: Lang) -> Exit {
    let code = error.code();
    eprintln!("{code}: {}\n{error}", code.text(lang).name);
    Exit::Failure
}

pub(super) fn inspect(path: &Path, check: bool, lang: Lang) -> Exit {
    let package = match Package::inspect(path) {
        Ok(package) => package,
        Err(error) => return report(&error, lang),
    };
    println!(
        "{}  {}  {}\n",
        package.kind.value,
        package.format.label(),
        format::bytes(package.len)
    );
    let mut exit = Exit::Success;
    let mut rows = vec![
        ["cli.image", "cli.content", "cli.stored", "cli.expanded"]
            .map(|k| lang.t(k).to_owned())
            .to_vec(),
    ];
    for image in &package.images {
        let mut row = vec![
            image.name.clone(),
            image.content.label().to_owned(),
            format::bytes(image.stored_len),
            image
                .image_len
                .map_or_else(|| "?".to_owned(), format::bytes),
        ];
        if image.compression == Compression::Lz4 {
            row[1].push_str(" (LZ4)");
        }
        if check && image.flashable {
            row.push(match check_image(path, image, Job::quiet()) {
                Ok(_) => "✔".to_owned(),
                Err(error) => {
                    exit = Exit::Failure;
                    format!("✘ {error}")
                }
            });
        }
        rows.push(row);
    }
    output::columns(&rows);
    if !package.facts.is_empty() {
        println!();
        let facts: Vec<(&str, String)> = package
            .facts
            .iter()
            .map(|(fact, v)| (lang.t(fact.key()), v.value.clone()))
            .collect();
        output::pairs(&facts);
    }
    exit
}

pub(super) fn pit(app: &mut App, file: Option<&Path>, save: Option<&Path>, lang: Lang) -> Exit {
    let Some(file) = file else {
        app.observe(&scan_devices(&app.adb()));
        if !app.read_pit() {
            return Exit::Failure;
        }
        if let Some(path) = save {
            app.save_pit(path);
        }
        if let Some(pit) = &app.snapshot().device_pit {
            print_pit(pit, lang);
        }
        return Exit::Success;
    };
    match Package::inspect(file) {
        Ok(Package { pit: Some(pit), .. }) => {
            print_pit(&pit, lang);
            Exit::Success
        }
        Ok(_) => {
            eprintln!("{}", lang.t("cli.no_pit"));
            Exit::Failure
        }
        Err(error) => report(&error, lang),
    }
}

fn print_pit(pit: &Pit, lang: Lang) {
    println!(
        "{} {}  {:?}\n",
        pit.gang_name, pit.project_name, pit.version
    );
    let head = [
        "ID",
        "cli.partition",
        "cli.file",
        "cli.storage",
        "cli.blocks",
    ];
    let mut rows = vec![head.map(|k| lang.t(k).to_owned()).to_vec()];
    for entry in &pit.entries {
        rows.push(vec![
            entry.id.to_string(),
            entry.name.clone(),
            entry.file_name.clone(),
            entry.device_type_label(pit.version).to_owned(),
            entry.block_count.to_string(),
        ]);
    }
    output::columns(&rows);
}

pub(super) fn hash(files: &[PathBuf], lang: Lang) -> Exit {
    let mut exit = Exit::Success;
    for path in files {
        match hash_file(path, Job::quiet()) {
            Ok(hashes) => {
                println!("{}", path.display());
                println!("  MD5     {}\n  SHA-256 {}", hashes.md5, hashes.sha256);
            }
            Err(error) => exit = report(&error, lang),
        }
    }
    exit
}

pub(super) fn samples(folder: &Path, corrupt: bool) -> Exit {
    match rustodin_simulator::write_samples(folder, corrupt) {
        Ok(set) => {
            for path in set.all() {
                println!("{}", path.display());
            }
            Exit::Success
        }
        Err(error) => {
            eprintln!("{error}");
            Exit::Failure
        }
    }
}
