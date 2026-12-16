use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub(crate) const INTENTS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/intents.json"));

pub struct Matcher {
    ids: Vec<String>,
    asks: Vec<bool>,
    says: Vec<String>,
    needs: Vec<String>,
    docs: Vec<(usize, HashMap<String, f64>)>,
    idf: HashMap<String, f64>,
    vocab: HashSet<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ranked {
    pub id: String,
    pub score: f64,
    pub asks: bool,
    pub say: String,
}

const SURE: f64 = 0.55;
const AHEAD: f64 = 0.06;

pub(crate) const FILLER: &[&str] = &[
    "a", "an", "the", "can", "could", "would", "will", "you", "u", "ya", "please", "pls", "plz", "me", "i", "im", "my", "mine", "to", "for",
    "this", "that", "it", "its", "fucking", "fuckin", "fuck", "damn", "bloody", "just", "now", "hey", "yo", "bro", "man", "dude", "want", "wanna",
    "need", "lets", "let", "us", "gonna", "ok", "okay", "and", "of", "on", "in", "with", "some", "stuff", "thing", "things", "real", "quick",
    "quickly", "do", "go", "be", "is", "am", "are", "for", "so", "then", "kindly", "already", "again", "also", "here", "there", "all", "up", "ur",
];

const SAME: &[(&str, &str)] = &[
    ("ship", "push"), ("upload", "push"), ("publish", "push"), ("whats", "what"), ("what's", "what"), ("changed", "change"), ("changes", "change"),
    ("modified", "change"), ("edits", "change"), ("edited", "change"), ("deps", "dependencies"), ("packages", "dependencies"), ("vscode", "editor"),
    ("cursor", "editor"), ("zed", "editor"), ("sublime", "editor"), ("chrome", "browser"), ("safari", "browser"), ("firefox", "browser"),
    ("arc", "browser"), ("brave", "browser"), ("edge", "browser"), ("localhost", "local"), ("dir", "folder"), ("directory", "folder"),
    ("repository", "repo"), ("pr", "pull_request"), ("tests", "test"), ("testing", "test"), ("compile", "build"), ("launch", "open"),
    ("stuck", "kill"), ("busy", "who"), ("using", "who"), ("uses", "who"), ("delete", "remove"), ("latest", "newest"), ("commits", "commit"),
    ("branches", "branch"), ("files", "file"), ("stashed", "stash"), ("ram", "memory"), ("cpu", "memory"), ("google", "search"),
];

fn slots(text: &str) -> String {
    text.split_whitespace().map(|w| {
        let t = w.trim_matches(|c: char| ",.;!?\"'()".contains(c));
        if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("github.com/") || (t.contains('.') && t.contains('/') && !t.starts_with('.')) {
            "zurl".to_string()
        } else if t.len() >= 2 && t.len() <= 5 && t.chars().all(|c| c.is_ascii_digit()) {
            "znum".to_string()
        } else {
            w.to_string()
        }
    }).collect::<Vec<_>>().join(" ")
}

fn words(text: &str) -> Vec<String> {
    slots(&text.to_lowercase())
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty() && !FILLER.contains(w))
        .map(|w| SAME.iter().find(|(a, _)| *a == w).map(|(_, b)| b.to_string()).unwrap_or_else(|| w.to_string()))
        .collect()
}

fn close(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 || a.len() < 4 {
        return false;
    }
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()] <= 1
}

fn features(ws: &[String]) -> HashMap<String, f64> {
    let mut f = HashMap::new();
    for w in ws {
        *f.entry(format!("w:{w}")).or_insert(0.0) += 1.0;
        let padded: Vec<char> = format!("^{w}$").chars().collect();
        for g in padded.windows(3) {
            *f.entry(format!("g:{}", g.iter().collect::<String>())).or_insert(0.0) += 0.25;
        }
    }
    for pair in ws.windows(2) {
        *f.entry(format!("b:{} {}", pair[0], pair[1])).or_insert(0.0) += 0.5;
    }
    f
}

fn weigh(f: HashMap<String, f64>, idf: &HashMap<String, f64>) -> HashMap<String, f64> {
    let mut v: HashMap<String, f64> = f.into_iter().filter_map(|(k, x)| idf.get(&k).map(|w| (k, x * w))).collect();
    let n = v.values().map(|x| x * x).sum::<f64>().sqrt();
    if n > 0.0 {
        v.values_mut().for_each(|x| *x /= n);
    }
    v
}

impl Matcher {
    pub fn with(taught: &[(String, String)]) -> Matcher {
        let mut all: Vec<serde_json::Value> = serde_json::from_str(INTENTS).unwrap_or_default();
        for (text, id) in taught {
            if let Some(ex) = all.iter_mut().find(|i| i["id"] == id.as_str()).and_then(|i| i["examples"].as_array_mut()) {
                ex.push(text.as_str().into());
            }
        }
        Matcher::from_json(&serde_json::Value::from(all).to_string())
    }

    pub fn from_json(json: &str) -> Matcher {
        #[derive(serde::Deserialize)]
        struct Raw {
            id: String,
            #[serde(default)]
            asks: bool,
            #[serde(default)]
            needs: String,
            say: Option<String>,
            examples: Vec<String>,
        }
        let raw: Vec<Raw> = serde_json::from_str(json).unwrap_or_default();
        let raw_docs: Vec<(usize, Vec<String>)> = raw.iter().enumerate().flat_map(|(i, r)| r.examples.iter().map(move |e| (i, words(e)))).collect();
        let vocab: HashSet<String> = raw_docs.iter().flat_map(|(_, ws)| ws.iter().cloned()).collect();
        let feats: Vec<(usize, HashMap<String, f64>)> = raw_docs.into_iter().map(|(i, ws)| (i, features(&ws))).collect();
        let mut df: HashMap<String, f64> = HashMap::new();
        for (_, f) in &feats {
            for k in f.keys() {
                *df.entry(k.clone()).or_insert(0.0) += 1.0;
            }
        }
        let n = feats.len() as f64;
        let idf: HashMap<String, f64> = df.into_iter().map(|(k, d)| (k, (1.0 + n / d).ln())).collect();
        let docs = feats.into_iter().map(|(i, f)| (i, weigh(f, &idf))).collect();
        Matcher { ids: raw.iter().map(|r| r.id.clone()).collect(), asks: raw.iter().map(|r| r.asks).collect(),
            says: raw.iter().map(|r| r.say.as_ref().or(r.examples.iter().find(|e| e.split_whitespace().count() >= 3)).or(r.examples.first()).cloned().unwrap_or_default()).collect(),
            needs: raw.iter().map(|r| r.needs.clone()).collect(), docs, idf, vocab }
    }

    fn fix(&self, w: String) -> String {
        if self.vocab.contains(&w) {
            return w;
        }
        let near: Vec<&String> = self.vocab.iter().filter(|v| close(&w, v)).collect();
        if near.len() == 1 { near[0].clone() } else { w }
    }

    pub fn rank(&self, text: &str) -> Vec<Ranked> {
        let ws: Vec<String> = words(text).into_iter().map(|w| self.fix(w)).collect();
        let known = ws.iter().filter(|w| self.vocab.contains(*w)).count() as f64 / ws.len().max(1) as f64;
        let q = weigh(features(&ws), &self.idf);
        let mut best = vec![0.0f64; self.ids.len()];
        for (i, d) in &self.docs {
            let s: f64 = q.iter().filter_map(|(k, x)| d.get(k).map(|y| x * y)).sum();
            best[*i] = best[*i].max(s * (0.2 + 0.8 * known));
        }
        for (i, need) in self.needs.iter().enumerate() {
            if !need.is_empty() && !ws.contains(need) {
                best[i] *= 0.5;
            }
        }
        let mut out: Vec<Ranked> = best.into_iter().enumerate().map(|(i, score)| Ranked { id: self.ids[i].clone(), score, asks: self.asks[i], say: self.says[i].clone() }).collect();
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        out
    }

    pub fn phrases(&self) -> Vec<(String, String)> {
        let mut seen = HashSet::new();
        self.ids.iter().zip(&self.says).filter(|(id, s)| !s.is_empty() && seen.insert(id.as_str())).map(|(id, s)| (id.clone(), s.clone())).collect()
    }

    pub fn pick(&self, text: &str) -> Result<Ranked, Vec<Ranked>> {
        let ranked = self.rank(text);
        let (top, next) = (ranked.first().map_or(0.0, |r| r.score), ranked.get(1).map_or(0.0, |r| r.score));
        let ws: Vec<String> = words(text).into_iter().map(|w| self.fix(w)).collect();
        let bare_verb = ws.len() == 1 && !self.docs.iter().any(|(_, d)| d.contains_key(&format!("w:{}", ws[0])) && d.keys().filter(|k| k.starts_with("w:")).count() == 1);
        if top >= SURE && top - next >= AHEAD && !bare_verb {
            return Ok(ranked[0].clone());
        }
        Err(ranked.into_iter().take(3).filter(|r| r.score > 0.2).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matcher() -> Matcher {
        Matcher::from_json(INTENTS)
    }

    const IN_SCOPE: &[(&str, &str)] = &[
        ("can you push this to my fucking repo", "git.push"),
        ("push it", "git.push"),
        ("psuh my stuff", "git.push"),
        ("yo ship this to github", "git.push"),
        ("plz push the changes to origin", "git.push"),
        ("send my code up to github bro", "git.push"),
        ("commit and push everything", "git.push"),
        ("pull the latest stuff", "git.pull"),
        ("get latest from remote", "git.pull"),
        ("update this repo from github", "git.pull"),
        ("commit my work", "git.commit"),
        ("make a commit pls", "git.commit"),
        ("whats changed", "git.diff"),
        ("what did i change", "git.diff"),
        ("show me the diff", "git.diff"),
        ("do i have anything uncommitted", "git.status"),
        ("show recent commits", "git.log"),
        ("make a new branch called login-page", "git.branch_new"),
        ("create branch named fix-nav", "git.branch_new"),
        ("switch to main", "git.branch_switch"),
        ("go to the dev branch", "git.branch_switch"),
        ("which branch am i on", "git.branches"),
        ("stash my stuff", "git.stash"),
        ("bring back my stashed changes", "git.unstash"),
        ("undo the last commit", "git.undo"),
        ("throw away all my changes", "git.discard"),
        ("clone github.com/someone/some-repo", "git.clone"),
        ("clone this for me https://github.com/x/y", "git.clone"),
        ("open this repo on github", "git.web"),
        ("make a pull request", "git.pr"),
        ("turn this into a git repo", "git.init"),
        ("run this thing", "project.run"),
        ("start the dev server", "project.run"),
        ("spin up the app", "project.run"),
        ("build it", "project.build"),
        ("compile this", "project.build"),
        ("run the tests", "project.test"),
        ("are the tests passing", "project.test"),
        ("install the deps", "project.install"),
        ("install dependencies please", "project.install"),
        ("lint the code", "project.lint"),
        ("open this in vscode", "project.editor"),
        ("open in cursor", "project.editor"),
        ("show this folder in finder", "project.finder"),
        ("move this chat to actual projects beta-tool", "session.move"),
        ("continue this conversation in my notes app", "session.move"),
        ("hand this session over to orbit", "session.move"),
        ("take me to my notes project", "project.open"),
        ("open my recent game app", "project.open"),
        ("copy the path", "project.path"),
        ("how big is this folder", "project.size"),
        ("open my current local url in chrome", "web.local"),
        ("open localhost in safari", "web.local"),
        ("show the dev server in the browser", "web.local"),
        ("open preview", "web.local"),
        ("preview it", "web.local"),
        ("open https://news.ycombinator.com", "web.url"),
        ("copy the code block it just gave me", "term.copy_block"),
        ("copy the full path of this folder", "project.path"),
        ("google how to exit vim", "web.search"),
        ("what's running on port 3000", "sys.port_who"),
        ("who is using port 8080", "sys.port_who"),
        ("kill port 3000", "sys.port_kill"),
        ("port 5173 is stuck, kill it", "sys.port_kill"),
        ("open spotify", "sys.app_open"),
        ("launch slack for me", "sys.app_open"),
        ("quit slack", "sys.app_quit"),
        ("how much disk space do i have", "sys.disk"),
        ("whats my ip", "sys.ip"),
        ("how much battery is left", "sys.battery"),
        ("what is eating my cpu", "sys.processes"),
        ("find the readme file", "files.find"),
        ("create a folder called assets", "files.mkdir"),
        ("zip this folder", "files.zip"),
        ("list the files here", "files.list"),
        ("which files did i edit recently", "files.recent"),
    ];

    const OUT_OF_SCOPE: &[&str] = &[
        "convert every png here to webp",
        "write me a poem",
        "make it faster",
        "kill it",
        "say hi",
        "what is the meaning of life",
        "refactor the auth module",
        "translate this to spanish",
        "order a pizza",
        "tell me a joke",
        "explain this error",
        "rename all the files to lowercase",
        "send an email to my boss",
        "book a meeting tomorrow",
        "why is my app slow",
        "draw a cat",
    ];

    #[test]
    fn every_listed_phrase_does_its_own_thing() {
        let m = matcher();
        let says = m.phrases();
        assert!(says.len() >= 20, "only {} phrases", says.len());
        assert!(says.contains(&("web.local".into(), "open preview".into())));
        for (id, say) in says {
            assert_eq!(m.pick(&say).map(|r| r.id).ok().as_deref(), Some(id.as_str()), "{say}");
        }
    }

    #[test]
    fn messy_requests_find_their_intent() {
        let m = matcher();
        let misses: Vec<String> = IN_SCOPE.iter().filter_map(|(text, want)| match m.pick(text) {
            Ok(r) if r.id == *want => None,
            Ok(r) => Some(format!("{text:?} -> {} (want {want})", r.id)),
            Err(top) => Some(format!("{text:?} -> unsure {:?} (want {want})", top.iter().map(|r| format!("{} {:.2}", r.id, r.score)).collect::<Vec<_>>())),
        }).collect();
        let right = IN_SCOPE.len() - misses.len();
        assert!(right * 100 >= IN_SCOPE.len() * 90, "{right}/{} right\n{}", IN_SCOPE.len(), misses.join("\n"));
    }

    #[test]
    fn out_of_scope_never_runs() {
        let m = matcher();
        let ran: Vec<String> = OUT_OF_SCOPE.iter().filter_map(|t| m.pick(t).ok().map(|r| format!("{t:?} -> {} {:.2}", r.id, r.score))).collect();
        assert!(ran.is_empty(), "these would run:\n{}", ran.join("\n"));
    }

    #[test]
    fn a_taught_phrase_is_understood_next_time() {
        assert_ne!(matcher().pick("yeet the code to the cloud").map(|r| r.id).ok(), Some("git.push".into()));
        let m = Matcher::with(&[("yeet the code to the cloud".into(), "git.push".into())]);
        assert_eq!(m.pick("yeet my code to the cloud").map(|r| r.id).ok(), Some("git.push".into()));
    }

    #[test]
    fn unsure_offers_the_three_closest() {
        let m = matcher();
        let top = m.pick("open").unwrap_err();
        assert!(top.len() <= 3 && !top.is_empty(), "{top:?}");
        assert!(m.pick("kill port").is_err(), "a kill needs its port");
    }
}
