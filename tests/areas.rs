//! Potato is split into areas (docs/areas.md). This keeps the window out of the work and the pages out of each other.
use std::{fs, path::Path};

fn uses(file: &Path) -> Vec<String> {
    fs::read_to_string(file).unwrap().split("crate::").skip(1)
        .map(|rest| rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect()).collect()
}

fn files(dir: &str) -> Vec<std::path::PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs")).collect()
}

/// Everything in the repo is public. Other tools are named only where they are compared, in README.md and
/// docs/benchmarks.md; everywhere else Potato speaks for itself. (Folder and file names the code has to use, like a
/// launcher's settings folder, are quoted and don't count.)
#[test]
fn other_tools_are_named_only_in_the_comparison() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = vec![root.join("docs/areas.md"), root.join("docs/how-it-works.md"), root.join("Cargo.toml"), root.join("tests/window.rs")];
    all.extend(files("src").into_iter().chain(files("src/app")));
    // spelled in halves, so this file doesn't name them either
    let banned = [("ro", "alt"), ("mem ", "reduct"), ("process ", "lasso"), ("blox", "strap"), ("fish", "strap"), ("void", "strap"),
        ("account ", "manager"), ("revolution ", "macro"), ("rdp ", "plus"), ("remote desktop ", "plus"), ("nexus", ""), ("nat", "ro"), ("doze", "")];
    for file in all {
        for (n, line) in fs::read_to_string(&file).unwrap().lines().enumerate() {
            let line = line.to_lowercase();
            for (a, b) in banned {
                let word = format!("{a}{b}");
                let quoted = [format!("\"{word}\""), format!("\\{word}\\")].iter().any(|q| line.contains(q));
                assert!(!line.split(|c: char| !c.is_alphanumeric() && c != ' ').any(|part| format!(" {part} ").contains(&format!(" {word} "))) || quoted,
                    "{}:{} names another tool. Comparisons go in README.md and docs/benchmarks.md.", file.display(), n + 1);
            }
        }
    }
}

#[test]
fn areas_stay_apart() {
    for file in files("src") {
        let name = file.file_stem().unwrap().to_str().unwrap().to_owned();
        let used = uses(&file);
        if !matches!(name.as_str(), "app" | "main" | "lib") {
            assert!(!used.iter().any(|u| u == "app" || u == "widgets"),
                "{name}.rs uses the window. The work never draws: let a page in src/app/ read it from the engine.");
        }
        if matches!(name.as_str(), "widgets" | "tweaks" | "version" | "rejoin") {
            assert!(used.is_empty(), "{name}.rs uses {used:?}. It sits at the bottom: move that code up to the area it is about.");
        }
    }
    let pages = files("src/app");
    assert!(pages.len() >= 5);
    let names: Vec<_> = pages.iter().map(|p| p.file_stem().unwrap().to_str().unwrap().to_owned()).collect();
    for page in &pages {
        let text = fs::read_to_string(page).unwrap();
        for other in names.iter().filter(|o| Some(o.as_str()) != page.file_stem().unwrap().to_str()) {
            assert!(!text.contains(&format!("super::{other}::")),
                "{} uses the {other} page. Move the shared part to src/app.rs or src/widgets.rs.", page.display());
        }
    }
}
