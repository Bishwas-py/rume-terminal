use serde::{Deserialize, Serialize};

const KINDS: &[&str] = &["folder", "file", "url", "ref", "commit", "branch", "time", "duration", "number", "status", "quote", "command", "plain"];

#[derive(Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Folder,
    File,
    Url,
    Ref,
    Commit,
    Branch,
    Time,
    Duration,
    Number,
    Status,
    Quote,
    Command,
    #[default]
    #[serde(other)]
    Plain,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Good,
    Warn,
    Bad,
    #[default]
    #[serde(other)]
    Dim,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Value {
    pub text: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub value: Value,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tag {
    Code,
    Bold,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Seg {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<Tag>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Block {
    Section {
        title: String,
        blocks: Vec<Block>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        folded: bool,
    },
    Table { columns: Vec<Column>, rows: Vec<Vec<Value>> },
    Record { fields: Vec<Field> },
    List { items: Vec<Value> },
    Prose { paras: Vec<Vec<Seg>> },
    Code { text: String },
    Note { #[serde(default)] tone: Tone, text: String },
}

pub type View = Vec<Block>;

#[derive(Serialize, Debug, PartialEq)]
#[serde(untagged)]
pub enum Reply {
    View(View),
    Text(String),
}

pub fn schema() -> String {
    format!(
        "a JSON array of blocks, each one of: \
         {{\"type\":\"table\",\"columns\":[{{\"name\":\"...\",\"kind\":K}}],\"rows\":[[V]]}}, \
         {{\"type\":\"record\",\"fields\":[{{\"name\":\"...\",\"value\":V}}]}}, \
         {{\"type\":\"list\",\"items\":[V]}}, \
         {{\"type\":\"section\",\"title\":\"...\",\"blocks\":[...]}}, \
         {{\"type\":\"code\",\"text\":\"...\"}}, \
         {{\"type\":\"note\",\"tone\":\"good|warn|bad|dim\",\"text\":\"...\"}}. \
         V is {{\"text\":\"...\",\"kind\":K}}, plus \"target\" when the text is short for a full path or URL. \
         K is one of {}.",
        KINDS.join(", ")
    )
}

pub fn reply(text: String) -> Reply {
    let bare = text.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    match serde_json::from_str::<View>(bare) {
        Ok(view) if !view.is_empty() => Reply::View(view),
        _ => Reply::Text(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_reads_and_writes_the_shape_the_front_end_uses() {
        let json = r#"[{"type":"section","title":"alpha","blocks":[{"type":"note","tone":"bad","text":"failed"}]},{"type":"table","columns":[{"name":"name","kind":"plain"},{"name":"home","kind":"folder"}],"rows":[[{"text":"beta","kind":"plain"},{"text":"/Users/sam/code/beta","kind":"folder","target":"/Users/sam/code/beta"}]]},{"type":"record","fields":[{"name":"owner","value":{"text":"sam","kind":"plain"}}]},{"type":"list","items":[{"text":"https://example.com","kind":"url"}]},{"type":"prose","paras":[[{"text":"see "},{"text":"a.ts","tag":"code"}]]},{"type":"code","text":"ls"}]"#;
        let view: View = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&view).unwrap(), json);
    }

    #[test]
    fn unknown_kinds_and_tones_fall_back_to_plain_and_dim() {
        let view: View = serde_json::from_str(r#"[{"type":"list","items":[{"text":"x","kind":"weekday"},{"text":"y"}]},{"type":"note","tone":"loud","text":"z"}]"#).unwrap();
        assert_eq!(view, vec![
            Block::List { items: vec![Value { text: "x".into(), kind: Kind::Plain, target: None }, Value { text: "y".into(), kind: Kind::Plain, target: None }] },
            Block::Note { tone: Tone::Dim, text: "z".into() },
        ]);
    }

    #[test]
    fn a_reply_that_is_a_view_is_handed_over_as_one_and_anything_else_as_text() {
        let list = r#"[{"type":"list","items":[{"text":"alpha","kind":"plain"}]}]"#;
        assert_eq!(serde_json::to_string(&reply(list.into())).unwrap(), list);
        assert_eq!(serde_json::to_string(&reply(format!("```json\n{list}\n```"))).unwrap(), list);
        for text in ["It is **two** lines.", "[1, 2]", "[]", "see [the docs] for more", r#"[{"type":"chart"}]"#] {
            assert_eq!(reply(text.into()), Reply::Text(text.into()), "{text}");
        }
    }

    #[test]
    fn the_schema_names_every_block_and_every_kind_the_front_end_draws() {
        let s = schema();
        for block in ["table", "record", "list", "section", "code", "note"] {
            assert!(s.contains(&format!("\"type\":\"{block}\"")), "{block}");
        }
        for k in KINDS {
            assert!(s.contains(k), "{k}");
            let kind: Kind = serde_json::from_str(&format!("\"{k}\"")).unwrap();
            assert!(*k == "plain" || kind != Kind::Plain, "{k}");
        }
    }
}
