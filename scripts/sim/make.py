#!/usr/bin/env python3
"""Build simulated Mac home folders for trying Rume on different layouts.

Usage: python3 -I scripts/sim/make.py [root] [env ...]   (default root: ~/rume-sims)
Set SIM_AS=/Users/<name> to write absolute paths for the home the env will be copied into (a VM user).
"""
import json, os, random, shutil, subprocess, sys, time

ROOT = os.path.abspath(os.path.expanduser(sys.argv[1] if len(sys.argv) > 1 else "~/rume-sims"))
NOW = int(time.time())
DAY = 86400
rnd = random.Random(7)

WORDS = ["atlas", "beacon", "cedar", "delta", "ember", "fable", "grove", "harbor", "iris", "juniper", "kite", "lumen",
         "maple", "nova", "orbit", "pine", "quartz", "river", "sable", "tide", "umber", "vale", "willow", "yarrow", "zephyr"]
THINGS = ["notes", "shop", "tracker", "blog", "api", "cli", "game", "dash", "bot", "site", "sync", "kit", "editor", "player"]
WHAT = {"web": "a small web app", "rust": "a command line tool", "python": "a data script", "go": "a tiny server",
        "swift": "a Mac menu bar app", "godot": "a 2D puzzle game", "extension": "a browser extension", "static": "a static site"}


def write(path, body=""):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(body)


def name():
    return f"{rnd.choice(WORDS)}-{rnd.choice(THINGS)}"


def project(path, kind, git=True, commits=1):
    n = os.path.basename(path)
    write(f"{path}/README.md", f"# {n}\n\n{n.replace('-', ' ').capitalize()} is {WHAT[kind]}.\n")
    if kind == "web":
        write(f"{path}/package.json", json.dumps({"name": n, "scripts": {"dev": "vite", "build": "vite build"},
                                                  "dependencies": {rnd.choice(["svelte", "react", "vue"]): "^5.0.0", "vite": "^6.0.0"}}, indent=2))
        write(f"{path}/src/main.js", "console.log('hi');\n")
        write(f"{path}/static/favicon.svg", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><circle cx='8' cy='8' r='7' fill='#4a8'/></svg>")
    elif kind == "rust":
        write(f"{path}/Cargo.toml", f'[package]\nname = "{n}"\nversion = "0.1.0"\nedition = "2021"\n')
        write(f"{path}/src/main.rs", 'fn main() { println!("hi"); }\n')
    elif kind == "python":
        write(f"{path}/pyproject.toml", f'[project]\nname = "{n}"\nversion = "0.1.0"\n')
        write(f"{path}/main.py", "print('hi')\n")
    elif kind == "go":
        write(f"{path}/go.mod", f"module example.com/{n}\n\ngo 1.22\n")
        write(f"{path}/main.go", 'package main\n\nfunc main() {}\n')
    elif kind == "swift":
        write(f"{path}/Package.swift", "// swift-tools-version:5.9\nimport PackageDescription\nlet package = Package(name: \"App\")\n")
        write(f"{path}/Sources/App/main.swift", 'print("hi")\n')
    elif kind == "godot":
        write(f"{path}/project.godot", f'[application]\nconfig/name="{n}"\n')
    elif kind == "extension":
        write(f"{path}/manifest.json", json.dumps({"manifest_version": 3, "name": n, "version": "1.0"}, indent=2))
    elif kind == "static":
        write(f"{path}/index.html", f"<!doctype html><title>{n}</title><h1>{n}</h1>\n")
    if git:
        run = lambda *a: subprocess.run(["git", *a], cwd=path, capture_output=True)
        run("init", "-q", "-b", "main")
        for i in range(commits):
            run("add", "-A")
            run("-c", "user.name=sim", "-c", "user.email=sim@example.com", "commit", "-qm", f"step {i + 1}", "--allow-empty")
    return path


def kinds(k):
    return [rnd.choice(list(WHAT)) for _ in range(k)]


def history(home, folders, n, claude=True, days=30):
    """zsh extended history plus Claude Code prompt history spread over the last `days` days."""
    cmds = ["git status", "git pull", "npm run dev", "npm test", "cargo build", "cargo test", "python3 main.py", "go run .",
            "ls", "code .", "git add -A && git commit -m 'wip'", "git push", "claude", "open ."]
    asks = ["fix the failing test", "add a dark mode toggle", "why is the build slow", "write the readme",
            "rename the config file", "add a search box", "clean up the imports", "ship this to production"]
    lines, prompts = [], []
    for i in range(n):
        at = NOW - rnd.randint(0, days * DAY)
        f = rnd.choice(folders)
        lines.append((at, f"cd {f.replace(home, '~')}"))
        lines.append((at + 5, rnd.choice(cmds)))
        if claude and rnd.random() < 0.3:
            prompts.append({"display": rnd.choice(asks), "project": f.replace(home, os.environ.get("SIM_AS", home), 1), "timestamp": (at + 9) * 1000})
    lines.sort()
    write(f"{home}/.zsh_history", "".join(f": {t}:0;{c}\n" for t, c in lines))
    if prompts:
        prompts.sort(key=lambda p: p["timestamp"])
        write(f"{home}/.claude/history.jsonl", "".join(json.dumps(p) + "\n" for p in prompts))


def zshrc(home):
    write(f"{home}/.zshrc", "export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH\nexport HISTFILE=$HOME/.zsh_history\nsetopt EXTENDED_HISTORY\n")


def mac_folders(home):
    for d in ["Desktop", "Documents", "Downloads", "Pictures", "Movies", "Music", "Library"]:
        os.makedirs(f"{home}/{d}", exist_ok=True)


ENVS = {}


def env(fn):
    ENVS[fn.__name__.replace("_", "-")] = fn
    return fn


@env
def tidy(h):
    """Everything in ~/Projects, all git, steady daily use."""
    ps = [project(f"{h}/Projects/{name()}-{i}", k, commits=3) for i, k in enumerate(kinds(14))]
    history(h, ps, 400)
    return ps


@env
def messy(h):
    """No projects folder: work lives on the Desktop, in Downloads and Documents, with copies and zips."""
    ps = []
    for i, k in enumerate(kinds(5)):
        n = name()
        ps.append(project(f"{h}/Desktop/{n}", k, git=i % 2 == 0))
        ps.append(project(f"{h}/Desktop/{n} copy", k, git=False))
    for i, k in enumerate(kinds(4)):
        ps.append(project(f"{h}/Downloads/{name()}-main", k, git=False))
    ps.append(project(f"{h}/Documents/old stuff/2023/{name()}-final-v2", "web", git=False))
    ps.append(project(f"{h}/Documents/school/{name()}", "python", git=False))
    outer = project(f"{h}/Documents/{name()}", "web")
    ps.append(outer)
    ps.append(project(f"{outer}/server", "go", git=False))
    for i in range(25):
        write(f"{h}/Downloads/file-{i}.pdf", "%PDF-1.4\n")
        write(f"{h}/Desktop/Screenshot {i}.png", "")
    history(h, ps, 120, claude=False)
    return ps


@env
def many_roots(h):
    """Several parent folders: code, work per client, Developer, Go paths and GitHub Desktop."""
    ps = []
    for k in kinds(5):
        ps.append(project(f"{h}/code/{name()}", k))
    for client in ["client-a", "client-b", "client-c"]:
        for k in kinds(3):
            ps.append(project(f"{h}/work/{client}/{name()}", k))
    for k in kinds(3):
        ps.append(project(f"{h}/Developer/{name()}", k))
    for i in range(3):
        ps.append(project(f"{h}/go/src/github.com/someone/{name()}", "go"))
    for k in kinds(3):
        ps.append(project(f"{h}/Documents/GitHub/{name()}", k))
    history(h, ps, 500)
    return ps


@env
def monorepo(h):
    """One big workspace with many packages, plus a few small side projects."""
    mono = project(f"{h}/dev/platform", "web", commits=5)
    write(f"{mono}/package.json", json.dumps({"name": "platform", "private": True, "workspaces": ["apps/*", "packages/*"]}, indent=2))
    ps = [mono]
    for sub in ["apps/web", "apps/admin", "apps/mobile", "apps/docs"] + [f"packages/{t}" for t in ["ui", "config", "db", "auth", "utils", "api-client"]]:
        ps.append(project(f"{mono}/{sub}", "web", git=False))
    for k in kinds(3):
        ps.append(project(f"{h}/dev/{name()}", k))
    history(h, ps, 300)
    return ps


@env
def huge(h):
    """Hundreds of projects across two roots and a long history, to feel indexing at scale."""
    ps = [project(f"{h}/Projects/{name()}-{i}", k, git=i % 3 == 0) for i, k in enumerate(kinds(300))]
    ps += [project(f"{h}/work/{name()}-{i}", k, git=i % 3 == 0) for i, k in enumerate(kinds(150))]
    for p in ps[:40]:
        for j in range(60):
            write(f"{p}/node_modules/dep-{j}/index.js", "module.exports = {};\n")
    history(h, ps, 5000, days=365)
    return ps


@env
def fresh(h):
    """A brand-new Mac: no projects, no history. The first-open experience."""
    return []


@env
def non_dev(h):
    """A designer or writer: mostly media and documents, two small sites and one app from a tutorial."""
    ps = [project(f"{h}/Sites/{name()}", "static", git=False), project(f"{h}/Sites/{name()}", "static")]
    ps.append(project(f"{h}/Desktop/{name()}", "swift", git=False))
    for d, ext, n in [("Pictures", "jpg", 60), ("Movies", "mov", 10), ("Music", "mp3", 30), ("Documents/Writing", "md", 20)]:
        for i in range(n):
            write(f"{h}/{d}/item-{i}.{ext}", "")
    history(h, ps, 30, claude=False)
    return ps


@env
def agent_heavy(h):
    """Lives in Claude Code: lots of prompts across many projects, every day."""
    ps = [project(f"{h}/Projects/{name()}-{i}", k, commits=2) for i, k in enumerate(kinds(20))]
    history(h, ps, 1500, claude=True)
    return ps


def main():
    only = sys.argv[2:] or list(ENVS)
    os.makedirs(ROOT, exist_ok=True)
    for key in only:
        home = f"{ROOT}/{key}"
        if os.path.exists(home):
            shutil.rmtree(home)
        mac_folders(home)
        zshrc(home)
        ps = ENVS[key](home)
        assert all(os.path.isdir(p) for p in ps)
        print(f"{key:12} {len(ps):4} projects  {ENVS[key].__doc__.strip()}")


if __name__ == "__main__":
    main()
