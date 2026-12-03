use super::MAX_STRING;
use std::collections::{HashMap, HashSet};

pub(crate) struct Scrub {
    own_names: HashSet<String>,
    names: Vec<String>,
    tags: HashMap<String, String>,
    pub salt: String,
}

fn is_word_edge(character: Option<char>) -> bool {
    character.is_none_or(|character| !character.is_alphanumeric())
}

fn find_word(text: &str, name: &str, mut from: usize) -> Option<usize> {
    let is_word_start = name.chars().next().is_some_and(char::is_alphanumeric);
    let is_word_end = name.chars().next_back().is_some_and(char::is_alphanumeric);
    while let Some(index) = text.get(from..)?.find(name) {
        let at = from + index;
        let end = at + name.len();
        if (!is_word_start || is_word_edge(text[..at].chars().next_back()))
            && (!is_word_end || is_word_edge(text[end..].chars().next()))
        {
            return Some(at);
        }
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

impl Scrub {
    pub(crate) fn new(own_names: &[String], others: &[String]) -> Scrub {
        let mut names: Vec<String> = own_names
            .iter()
            .chain(others)
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();
        names.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        names.dedup();
        Scrub {
            own_names: own_names
                .iter()
                .map(|name| name.trim().to_string())
                .collect(),
            names,
            tags: HashMap::new(),
            salt: String::new(),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.tags.clear();
    }

    pub(crate) fn who(&mut self, name: &str) -> String {
        let name = name.trim();
        if self.own_names.contains(name) {
            return "you".to_string();
        }
        let next = format!("P{}", self.tags.len() + 1);
        self.tags.entry(name.to_string()).or_insert(next).clone()
    }

    pub(crate) fn clean(&mut self, text: &str) -> String {
        let mut out: String = text
            .chars()
            .map(|character| {
                if character.is_control() {
                    ' '
                } else {
                    character
                }
            })
            .collect();
        let hits: Vec<String> = self
            .names
            .iter()
            .filter(|found| out.contains(found.as_str()))
            .cloned()
            .collect();
        for name in hits {
            let mut tag = None;
            let mut from = 0;
            while let Some(at) = find_word(&out, &name, from) {
                let tag = tag.get_or_insert_with(|| self.who(&name)).clone();
                out.replace_range(at..at + name.len(), &tag);
                from = at + tag.len();
            }
        }
        out = drop_ids(&out);
        out.chars()
            .take(MAX_STRING)
            .collect::<String>()
            .trim()
            .to_string()
    }
}

fn drop_ids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find("usr_") {
        out.push_str(&rest[..index]);
        out.push_str("usr");
        rest = rest[index + 4..].trim_start_matches(|character: char| {
            character.is_ascii_alphanumeric() || character == '-'
        });
    }
    out.push_str(rest);
    out
}
