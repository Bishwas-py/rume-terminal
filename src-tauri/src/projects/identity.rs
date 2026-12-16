use crate::agents::registry::all_notes_files;
use crate::paths::{dir_entries, subdirs};
use crate::short_text::{cap_about, ABOUT_MAX};
use std::path::Path;

pub(crate) fn project_text(dir: &Path) -> String {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let desc = serde_json::from_str::<serde_json::Value>(&read("package.json")).ok().and_then(|v| v["description"].as_str().map(String::from)).unwrap_or_default();
    let readme = all_notes_files().into_iter().chain(["README.md", "readme.md"]).map(read).find(|s| !s.trim().is_empty()).unwrap_or_default();
    format!("{desc}\n{}", readme.chars().take(1500).collect::<String>()).trim().to_string()
}

pub fn describe(dir: &Path) -> String {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let found = package_json(dir).and_then(|v| v["description"].as_str().map(String::from))
        .or_else(|| toml_field(&read("Cargo.toml"), "description"))
        .or_else(|| toml_field(&read("pyproject.toml"), "description"))
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            let readme = ["README.md", "readme.md"].iter().map(|f| read(f)).find(|s| !s.trim().is_empty())?;
            let lines: Vec<&str> = readme.lines().map(str::trim).collect();
            let mut fenced = false;
            lines.iter().enumerate().find(|(i, l)| {
                if l.starts_with("```") || l.starts_with("~~~") {
                    fenced = !fenced;
                    return false;
                }
                let underlined = lines.get(i + 1).is_some_and(|n| n.len() >= 3 && (n.chars().all(|c| c == '=') || n.chars().all(|c| c == '-')));
                !fenced && !underlined && !l.is_empty() && !l.starts_with(['#', '!', '[', '<', '`', '|', '>', '-', '*', '='])
            }).map(|(_, l)| l.to_string())
        })
        .unwrap_or_default();
    let cut = [". ", ", ", " - ", ": "].iter().filter_map(|p| found.find(p)).min().unwrap_or(found.len());
    cap_about(&found[..cut], ABOUT_MAX)
}

pub fn project_id(dir: &Path) -> Option<String> {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).ok();
    read(".git/config")
        .and_then(|c| c.split("[remote \"origin\"]").nth(1).and_then(|s| toml_field(s, "url")))
        .or_else(|| package_json(dir)?["name"].as_str().map(|n| format!("package.json:{n}")))
        .or_else(|| read("go.mod").and_then(|t| t.lines().find_map(|l| l.strip_prefix("module ").map(|m| format!("go.mod:{}", m.trim())))))
        .or_else(|| toml_field(&read("Cargo.toml")?, "name").map(|n| format!("Cargo.toml:{n}")))
        .or_else(|| toml_field(&read("pyproject.toml")?, "name").map(|n| format!("pyproject.toml:{n}")))
        .filter(|s| !s.is_empty() && !s.ends_with(':'))
}

pub fn category(dir: &Path) -> &'static str {
    let has = |f: &str| dir.join(f).exists();
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    const WEB: &[&str] = &["@sveltejs/kit", "svelte", "next", "react", "vue", "vite", "astro", "nuxt", "@angular/core"];
    if read("manifest.json").contains("manifest_version") {
        return "extension";
    }
    if has("project.godot") {
        return "game";
    }
    if has("Package.swift") || subdirs(dir).any(|d| d.extension().is_some_and(|e| e == "xcodeproj")) {
        return "apple";
    }
    if let Ok(pkg) = serde_json::from_str::<serde_json::Value>(&read("package.json")) {
        let deps = ["dependencies", "devDependencies"].iter().filter_map(|k| pkg[k].as_object()).flat_map(|o| o.keys()).any(|k| WEB.contains(&k.as_str()));
        return if deps { "web" } else if pkg.get("bin").is_some() { "cli" } else { "package" };
    }
    if has("Cargo.toml") {
        return if has("src/main.rs") { "cli" } else { "package" };
    }
    if has("go.mod") || has("pyproject.toml") || has("requirements.txt") || has("composer.json") || has("Gemfile") || has("pom.xml") {
        return "server";
    }
    let md = dir_entries(dir).filter(|e| e.path().extension().is_some_and(|x| x == "md")).count();
    if md >= 2 || has("skills") {
        return "notes";
    }
    "folder"
}

pub(crate) fn package_json(dir: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(dir.join("package.json")).ok()?).ok()
}

fn toml_field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().trim_matches('"').to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folders::dir_with;
    use std::fs;

    #[test]
    fn project_text_joins_the_package_description_and_the_first_notes_file() {
        let d = dir_with(&[("package.json", r#"{"description":"A notes app."}"#), ("AGENTS.md", "Agent notes."), ("README.md", "Readme.")]);
        assert_eq!(project_text(d.path()), "A notes app.\nAgent notes.");
        let long = "x".repeat(2000);
        let r = dir_with(&[("README.md", &long)]);
        assert_eq!(project_text(r.path()), "x".repeat(1500));
        assert_eq!(project_text(dir_with(&[]).path()), "");
    }

    #[test]
    fn a_toml_field_is_read_from_its_own_line_without_quotes() {
        let t = "[package]\nname = \"beta\"\n  version=\"0.1\"\nnames = [\"x\"]\n";
        assert_eq!(toml_field(t, "name").as_deref(), Some("beta"));
        assert_eq!(toml_field(t, "version").as_deref(), Some("0.1"));
        assert_eq!(toml_field(t, "description"), None);
    }

    #[test]
    fn describe_prefers_package_description() {
        let d = dir_with(&[("package.json", r#"{"description":"A tiny notes app."}"#), ("README.md", "Something else entirely.")]);
        assert_eq!(describe(d.path()), "a tiny notes app");
    }

    #[test]
    fn describe_reads_cargo_and_pyproject() {
        let c = dir_with(&[("Cargo.toml", "[package]\nname = \"beta-tool\"\ndescription = \"fast log viewer\"\n")]);
        assert_eq!(describe(c.path()), "fast log viewer");
        let p = dir_with(&[("pyproject.toml", "[project]\nname = \"gamma\"\ndescription = \"fast log viewer\"\n")]);
        assert_eq!(describe(p.path()), "fast log viewer");
    }

    #[test]
    fn describe_skips_readme_headings_badges_and_html() {
        let d = dir_with(&[("README.md", "# alpha\n[![ci](x)](y)\n<p align=center>\n\nA budget tracker for teams. It syncs.")]);
        assert_eq!(describe(d.path()), "a budget tracker for teams");
    }

    #[test]
    fn readme_skips_code_and_underlined_titles() {
        let d = dir_with(&[("README.md", "```sh\nnpm install orbit\n```\nOrbit\n=====\n\nA tiny space game.\n")]);
        assert_eq!(describe(d.path()), "a tiny space game");
    }

    #[test]
    fn project_id_from_remote_or_manifest() {
        let g = dir_with(&[]);
        let g = g.path();
        fs::create_dir_all(g.join(".git")).unwrap();
        fs::write(g.join(".git/config"), "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = git@github.com:you/some-repo.git\n").unwrap();
        assert_eq!(project_id(g).as_deref(), Some("git@github.com:you/some-repo.git"));
        assert_eq!(project_id(dir_with(&[("package.json", r#"{"name":"alpha"}"#)]).path()).as_deref(), Some("package.json:alpha"));
        assert_eq!(project_id(dir_with(&[("go.mod", "module example.com/beta-tool\n\ngo 1.22\n")]).path()).as_deref(), Some("go.mod:example.com/beta-tool"));
        assert_eq!(project_id(dir_with(&[("Cargo.toml", "[package]\nname = \"gamma\"\n")]).path()).as_deref(), Some("Cargo.toml:gamma"));
        assert_eq!(project_id(dir_with(&[]).path()), None);
    }

    #[test]
    fn describe_is_empty_without_sources() {
        assert_eq!(describe(dir_with(&[]).path()), "");
    }

    #[test]
    fn category_comes_from_what_the_project_is() {
        let make = |files: &[(&str, &str)]| {
            let d = tempfile::tempdir().unwrap();
            for (f, body) in files {
                fs::create_dir_all(d.path().join(f).parent().unwrap()).unwrap();
                fs::write(d.path().join(f), body).unwrap();
            }
            d
        };
        let cases: &[(&[(&str, &str)], &str)] = &[
            (&[("manifest.json", r#"{"manifest_version":3}"#)], "extension"),
            (&[("project.godot", "")], "game"),
            (&[("Package.swift", "")], "apple"),
            (&[("package.json", r#"{"dependencies":{"@sveltejs/kit":"2"}}"#)], "web"),
            (&[("package.json", r#"{"bin":{"x":"x.js"}}"#)], "cli"),
            (&[("package.json", r#"{"name":"lib"}"#)], "package"),
            (&[("Cargo.toml", "[package]"), ("src/main.rs", "")], "cli"),
            (&[("Cargo.toml", "[package]"), ("src/lib.rs", "")], "package"),
            (&[("pyproject.toml", ""), ("main.py", "import fastapi")], "server"),
            (&[("go.mod", "")], "server"),
            (&[("skills/a/SKILL.md", ""), ("README.md", "")], "notes"),
            (&[("README.md", ""), ("notes.md", "")], "notes"),
            (&[("x.bin", "")], "folder"),
        ];
        for (files, want) in cases {
            assert_eq!(category(make(files).path()), *want, "{files:?}");
        }
    }

}
