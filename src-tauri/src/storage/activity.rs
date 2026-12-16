use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub at: u64,
    pub folder: String,
    pub cmd: Option<String>,
}

pub fn relink_lines(text: &str, old: &str, new: &str) -> String {
    text.lines().map(|l| match serde_json::from_str::<serde_json::Value>(l) {
        Ok(mut v) if v["folder"] == old => {
            v["folder"] = new.into();
            v.to_string()
        }
        _ => l.to_string(),
    }).map(|l| l + "\n").collect()
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn history_follows_a_moved_folder() {
        let text = "{\"folder\":\"/u/Desktop/orbit\",\"cmd\":\"ls\"}\n{\"folder\":\"/u/Desktop/orbit-2\",\"cmd\":\"pwd\"}\nnot json\n";
        let out = relink_lines(text, "/u/Desktop/orbit", "/u/Projects/orbit");
        assert_eq!(out, "{\"cmd\":\"ls\",\"folder\":\"/u/Projects/orbit\"}\n{\"folder\":\"/u/Desktop/orbit-2\",\"cmd\":\"pwd\"}\nnot json\n");
    }

}
