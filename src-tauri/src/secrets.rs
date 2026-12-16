const SECRET_VARS: &[&str] = &["KEY", "TOKEN", "SECRET", "PASSWORD", "PASS"];

pub(crate) fn has_creds(w: &str) -> bool {
    let in_url = w.split_once("://").and_then(|(_, r)| r.split('/').next()).is_some_and(|auth| auth.split_once('@').is_some_and(|(u, _)| u.contains(':')));
    let in_var = w.split_once('=').is_some_and(|(k, _)| SECRET_VARS.iter().any(|s| k.ends_with(s)));
    in_url || in_var
}

pub fn masked(cmd: &str) -> String {
    let secret = |w: &str| ["key", "token", "secret", "password", "passwd", "auth"].iter().any(|s| w.to_lowercase().contains(s));
    let mut hide = false;
    let words = cmd.split_whitespace().map(|w| {
        if std::mem::take(&mut hide) {
            return "***".to_string();
        }
        if let Some((k, _)) = w.split_once('=').filter(|(k, _)| secret(k)) {
            return format!("{k}=***");
        }
        if w.starts_with('-') && secret(w) {
            hide = true;
        }
        match (w.find("://"), w.find('@')) {
            (Some(s), Some(at)) if at > s && w[s + 3..at].contains(':') => format!("{}***{}", &w[..s + 3], &w[at..]),
            _ => w.to_string(),
        }
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_show_in_url_logins_and_secret_variables() {
        assert!(has_creds("https://sam:hunter2@git.example.com/x.git"));
        assert!(has_creds("GITHUB_TOKEN=abc"));
        assert!(has_creds("DB_PASS=x"));
        assert!(!has_creds("https://sam@git.example.com/x.git"));
        assert!(!has_creds("https://example.com/a:b@c"));
        assert!(!has_creds("PORT=3000"));
    }

    #[test]
    fn a_command_sent_to_the_ai_for_naming_hides_secrets() {
        assert_eq!(masked("deploy --token abc123 --env prod"), "deploy --token *** --env prod");
        assert_eq!(masked("psql postgres://sam:hunter2@db/app"), "psql postgres://***@db/app");
        assert_eq!(masked("run API_KEY=sk-1 --password=hunter2 x"), "run API_KEY=*** --password=*** x");
        assert_eq!(masked("python3 serve.py --port 80"), "python3 serve.py --port 80");
    }

}
