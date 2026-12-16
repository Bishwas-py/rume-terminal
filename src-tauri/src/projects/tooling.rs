use crate::projects::identity::package_json;
use std::collections::HashMap;
use std::path::Path;

fn package_manager(dir: &Path) -> &'static str {
    let has = |f: &str| dir.join(f).exists();
    if has("bun.lock") || has("bun.lockb") { "bun" } else if has("pnpm-lock.yaml") { "pnpm" } else if has("yarn.lock") { "yarn" } else { "npm" }
}

fn has_compose(dir: &Path) -> bool {
    ["compose.yaml", "compose.yml", "docker-compose.yml", "docker-compose.yaml"].iter().any(|f| dir.join(f).is_file())
}

fn make_targets(dir: &Path) -> Vec<String> {
    let make = std::fs::read_to_string(dir.join("Makefile")).unwrap_or_default();
    make.lines().filter_map(|l| l.split_once(':').map(|(t, _)| t))
        .filter(|t| !t.is_empty() && !t.starts_with(['.', '\t', ' ', '#']) && !t.contains(['$', '=', '%']))
        .map(|t| t.trim().to_string()).collect()
}

pub fn project_hints(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let scripts = package_json(dir);
    if let Some(obj) = scripts.as_ref().and_then(|v| v["scripts"].as_object()) {
        let run = match package_manager(dir) { pm @ ("pnpm" | "yarn") => pm.to_string(), pm => format!("{pm} run") };
        let rank = |n: &str| ["dev", "start", "test", "build"].iter().position(|p| *p == n).unwrap_or(9);
        let mut names: Vec<&String> = obj.keys().collect();
        names.sort_by_key(|n| (rank(n), n.as_str()));
        out.extend(names.into_iter().take(4).map(|n| format!("{run} {n}")));
    }
    if dir.join("Cargo.toml").is_file() {
        if dir.join("src/main.rs").is_file() {
            out.push("cargo run".into());
        }
        out.push("cargo test".into());
    }
    out.extend(make_targets(dir).into_iter().take(3).map(|t| format!("make {t}")));
    if has_compose(dir) {
        out.push("docker compose up -d".into());
    }
    if dir.join(".git").exists() {
        out.push("git status".into());
    }
    out
}

pub fn project_tools(dir: &Path) -> HashMap<String, String> {
    let mut t: HashMap<String, String> = HashMap::new();
    let has = |f: &str| dir.join(f).exists();
    if let Some(pkg) = package_json(dir) {
        let pm = package_manager(dir);
        t.insert("install".into(), format!("{pm} install"));
        let scripts = pkg["scripts"].as_object().cloned().unwrap_or_default();
        for (kind, names) in [("run", &["dev", "start", "serve", "preview"][..]), ("build", &["build"]), ("test", &["test"]), ("lint", &["lint", "check", "typecheck", "format"])] {
            if let Some(n) = names.iter().find(|n| scripts.contains_key(**n)) {
                t.insert(kind.into(), format!("{pm} run {n}"));
            }
        }
    }
    let lang: &[(&str, [&str; 5])] = &[
        ("Cargo.toml", ["cargo run", "cargo build", "cargo test", "cargo clippy", "cargo fetch"]),
        ("go.mod", ["go run .", "go build ./...", "go test ./...", "go vet ./...", "go mod download"]),
        ("Package.swift", ["swift run", "swift build", "swift test", "", "swift package resolve"]),
    ];
    for (_, cmds) in lang.iter().filter(|(m, _)| has(m)) {
        for (kind, c) in ["run", "build", "test", "lint", "install"].iter().zip(cmds).filter(|(_, c)| !c.is_empty()) {
            t.entry(kind.to_string()).or_insert_with(|| c.to_string());
        }
    }
    if has("manage.py") {
        t.entry("run".into()).or_insert("python3 manage.py runserver".into());
    }
    if has("requirements.txt") {
        t.entry("install".into()).or_insert("pip3 install -r requirements.txt".into());
    }
    if has("pyproject.toml") || has("pytest.ini") {
        t.entry("test".into()).or_insert("python3 -m pytest".into());
    }
    for target in make_targets(dir).into_iter().filter(|m| ["run", "build", "test", "lint", "install"].contains(&m.as_str())) {
        t.entry(target.clone()).or_insert(format!("make {target}"));
    }
    if has_compose(dir) {
        t.entry("run".into()).or_insert("docker compose up -d".into());
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folders::{dir_with, project};
    use std::fs;

    #[test]
    fn the_lockfile_names_the_package_manager() {
        for (lock, pm) in [("bun.lockb", "bun"), ("pnpm-lock.yaml", "pnpm"), ("yarn.lock", "yarn"), ("package-lock.json", "npm")] {
            assert_eq!(package_manager(dir_with(&[(lock, "")]).path()), pm);
        }
        assert_eq!(package_manager(dir_with(&[("bun.lock", ""), ("yarn.lock", "")]).path()), "bun");
    }

    #[test]
    fn compose_files_are_found_under_any_of_their_names() {
        for f in ["compose.yaml", "compose.yml", "docker-compose.yml", "docker-compose.yaml"] {
            assert!(has_compose(dir_with(&[(f, "")]).path()), "{f}");
        }
        assert!(!has_compose(dir_with(&[("Dockerfile", "")]).path()));
    }

    #[test]
    fn make_targets_skip_variables_patterns_and_special_targets() {
        let make = ".PHONY: all\nall: build\nbuild:\n\tcc x.c\nCC = gcc\nX ?= a:b\n%.o: %.c\n$(OUT): x\n# note: y\ntest :\n";
        assert_eq!(make_targets(dir_with(&[("Makefile", make)]).path()), ["all", "build", "test"]);
        assert!(make_targets(dir_with(&[]).path()).is_empty());
    }

    #[test]
    fn each_project_names_its_own_tools() {
        let web = dir_with(&[("package.json", r#"{"scripts":{"dev":"vite","build":"vite build","check":"svelte-check"}}"#), ("bun.lock", "")]);
        let t = project_tools(web.path());
        assert_eq!(t.get("run").map(String::as_str), Some("bun run dev"));
        assert_eq!(t.get("build").map(String::as_str), Some("bun run build"));
        assert_eq!(t.get("lint").map(String::as_str), Some("bun run check"));
        assert_eq!(t.get("install").map(String::as_str), Some("bun install"));
        assert_eq!(t.get("test"), None);
        let go = dir_with(&[("go.mod", "module x"), ("Makefile", "test:\n\tgo test -race ./...\n")]);
        let t = project_tools(go.path());
        assert_eq!(t.get("run").map(String::as_str), Some("go run ."));
        assert_eq!(t.get("test").map(String::as_str), Some("go test ./..."));
        let made = dir_with(&[("Makefile", "run:\n\t./serve\nbuild:\n\tcc x.c\n")]);
        assert_eq!(project_tools(made.path()).get("run").map(String::as_str), Some("make run"));
    }

    #[test]
    fn hints_come_from_the_project_files() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("package.json"), r#"{"scripts":{"lint":"x","build":"x","dev":"x"}}"#).unwrap();
        fs::write(d.path().join("bun.lock"), b"").unwrap();
        project(d.path());
        assert_eq!(project_hints(d.path()), ["bun run dev", "bun run build", "bun run lint", "git status"]);
        let r = tempfile::tempdir().unwrap();
        fs::write(r.path().join("Cargo.toml"), b"").unwrap();
        fs::create_dir_all(r.path().join("src")).unwrap();
        fs::write(r.path().join("src/main.rs"), b"").unwrap();
        assert_eq!(project_hints(r.path()), ["cargo run", "cargo test"]);
        let m = tempfile::tempdir().unwrap();
        fs::write(m.path().join("Makefile"), "build:\n\tgo build\n.PHONY: test\ntest: build\n\tgo test\n").unwrap();
        fs::write(m.path().join("compose.yaml"), b"").unwrap();
        assert_eq!(project_hints(m.path()), ["make build", "make test", "docker compose up -d"]);
    }

}
