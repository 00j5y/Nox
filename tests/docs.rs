//! The docs name files, options and settings. Each one must still exist.
//! A text that these simple rules cannot read for sure is left alone.
use std::{fs, path::Path};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
/// Settings of other apps named in the docs: Codex, then OpenBot.
const OTHER_APPS: [&str; 2] = ["Hooks", "Providers"];

/// The text without its code.
fn prose(text: &str) -> String {
    let (mut all, mut block) = (String::new(), "");
    for line in text.lines() {
        let start = line.trim_start();
        let rest = start.trim_start_matches('`');
        let marks = &start[..start.len() - rest.len()];
        if !block.is_empty() {
            block = if marks.starts_with(block) { "" } else { block };
        } else if marks.len() >= 3 && !rest.contains('`') {
            block = marks;
        } else if !line.starts_with("    ") && !line.contains("<!--") {
            all.extend(line.split('`').step_by(2));
            all.push('\n');
        }
    }
    all
}
/// The links of this page to files of the project.
fn links(page: &str, text: &str) -> Vec<String> {
    let text = prose(text);
    let starts = ["](", " src=\"", " href=\""];
    let links = starts.iter().flat_map(|start| text.split(start).skip(1));
    let links = links.filter_map(|link| link.split([')', '"', ' ', '#', '?', '\n']).next());
    let ours = |link: &&str| {
        let unsure = link.is_empty() || link.starts_with("//");
        let out = link.matches("../").count() > page.matches('/').count();
        !unsure && !out && !link.contains([':', '%', '<', '(', '\\'])
    };
    links.filter(ours).map(str::to_owned).collect()
}
/// The first option in `…/MacOS/Nox --option` and `cargo run … -- --option`.
fn options(text: &str) -> Vec<&str> {
    let mut all = vec![];
    for line in text.lines() {
        let cargo = line.split("cargo run ").skip(1).filter_map(|rest| {
            let command = rest.split(['`', '|', '&', ';', '#']).next()?;
            let (cargo, nox) = command.split_once("-- ")?;
            // These start something else.
            let other = ["--bin", "--example", "--manifest-path", "-p"];
            (!other.iter().any(|word| cargo.contains(word))).then_some(nox)
        });
        for rest in line.split("/MacOS/Nox ").skip(1).chain(cargo) {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            let option = &rest[..end.unwrap_or(rest.len())];
            if option.starts_with("--") && option.len() > 2 {
                all.push(option);
            }
        }
    }
    all
}
/// The paths in `**Settings → Pane**` and `**Settings → Pane → Setting**`.
fn settings(text: &str) -> Vec<String> {
    let text = prose(text);
    let bold = text.split("**Settings → ").skip(1);
    let paths = bold.filter_map(|rest| Some(rest.lines().next()?.split_once("**")?.0));
    let ours = |path: &&str| !OTHER_APPS.iter().any(|name| path.starts_with(name));
    let end = |c: char| c.is_whitespace() || ".…:,".contains(c);
    let paths = paths.filter(ours).map(|path| path.trim_end_matches(end));
    paths.map(str::to_owned).collect()
}
/// Whether the code has this name, as a whole text or before a value.
fn has(code: &str, name: &str) -> bool {
    let ends = ["\"", "…\"", "="];
    ends.iter()
        .any(|end| code.contains(&format!("\"{name}{end}")))
}
/// The files with this ending in a folder, and in those it holds if `deep`.
fn files(folder: &str, end: &str, deep: bool) -> Vec<(String, String)> {
    let mut all = vec![];
    for entry in fs::read_dir(Path::new(ROOT).join(folder)).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{folder}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() && deep {
            all.extend(files(&(name + "/"), end, deep));
        } else if entry.path().is_file() && name.ends_with(end) {
            all.push((name, fs::read_to_string(entry.path()).unwrap()));
        }
    }
    all
}

#[test]
fn the_docs_name_what_exists() {
    let mut code = String::new();
    for (_, text) in files("src/", ".rs", true) {
        let lines = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"));
        code.extend(lines.flat_map(|line| [line, "\n"]));
    }
    let panes = code
        .split_once("const PANES")
        .and_then(|(_, rest)| rest.split_once("\n];"));
    let (panes, _) = panes.expect("PANES changed in src/mac/settings.rs: update tests/docs.rs");
    let mut pages = files("docs/", ".md", true);
    for folder in ["", "benchmarks/", "site/"] {
        pages.extend(files(folder, ".md", false));
    }
    let (mut seen, mut wrong) = ([0; 3], vec![]);
    for (page, text) in pages {
        for link in links(&page, &text) {
            seen[0] += 1;
            let file = match link.strip_prefix('/') {
                Some(link) => Path::new(ROOT).join(link),
                None => Path::new(ROOT).join(&page).with_file_name(&link),
            };
            if !file.exists() {
                wrong.push(format!("{page}: no file {link}"));
            }
        }
        // Notes of a past version keep the words of that version.
        if page.starts_with("docs/releases/") {
            continue;
        }
        for option in options(&text) {
            seen[1] += 1;
            if !has(&code, option) {
                wrong.push(format!("{page}: no option {option} in src"));
            }
        }
        for path in settings(&text) {
            seen[2] += 1;
            let mut names = path.split(" → ");
            if !has(panes, names.next().unwrap()) || !names.all(|name| has(&code, name)) {
                let help = "If it is in another app, add it to OTHER_APPS.";
                wrong.push(format!("{page}: no Settings → {path} in Nox. {help}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
    assert!(!seen.contains(&0), "links, options, settings: {seen:?}");
}

#[test]
fn only_sure_names_are_read() {
    let text = "[a](b.md#c) ![a](../d.png \"e\") [`a`](/f)\n<img src=\"g.gif\">\n\
        [a](#b) [a](https://x.org) [a](../../issues) [a](%C3%A9.md) `[a](b.md)`\n\
        ```a```\n[a](h.md)\n````\n```\n[a](b.md)\n````\n[a](i.md)";
    let found = links("docs/a.md", text);
    assert_eq!(found, ["b.md", "../d.png", "/f", "h.md", "i.md", "g.gif"]);

    let text = "Nox.app/Contents/MacOS/Nox --one 2 --two\ncargo run --locked -- --three=3\n\
        `--release` `git clone x/Nox --depth 1` `cargo run --example a -- --b`";
    assert_eq!(options(text), ["--one", "--three"]);

    let text = "**Settings → A → B…** and **C**. In **Settings → D.** the option **E**\n\
        **System Settings → F** Settings → G `**Settings → H**` **Settings → Hooks**";
    assert_eq!(settings(text), ["A → B", "D"]);
    // The spaces are a plain one, then those of French, that do not break.
    let text = "**Settings → A:** **Settings → A,** **Settings → A :** **Settings → A\u{a0}:** \
        **Settings → A\u{202f}:**";
    assert_eq!(settings(text), ["A"; 5]);

    let code = "\"--one\" \"--three=\" \"Connect…\"";
    for (name, there) in [
        ("--one", true),
        ("--three", true),
        ("Connect", true),
        ("--on", false),
    ] {
        assert_eq!(has(code, name), there, "{name}");
    }
}
