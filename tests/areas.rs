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
