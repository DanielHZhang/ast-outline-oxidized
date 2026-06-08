use crate::core::*;
use regex::Regex;

use super::{ParseParts, line_offsets, nest_by_indent};

pub(super) fn parse(text: &str) -> ParseParts {
  let key_re = Regex::new(r#"^(?P<indent>\s*)(-\s*)?(?P<key>[A-Za-z0-9_.\"'-]+)\s*:"#).unwrap();
  let line_starts = line_offsets(text.as_bytes());
  let lines: Vec<&str> = text.lines().collect();
  let mut flat = Vec::new();
  for (i, line) in lines.iter().enumerate() {
    if let Some(c) = key_re.captures(line) {
      let indent = c["indent"].len();
      let name = c["key"].trim_matches(&['\"', '\''][..]).to_string();
      let mut d = Declaration::new(KIND_YAML_KEY, &name, line.trim(), i + 1, i + 1)
        .with_range(line_starts[i], line_starts.get(i + 1).copied().unwrap_or(text.len()));
      d.match_names.push(name.clone());
      flat.push((indent, d));
    }
  }
  (nest_by_indent(flat), Vec::new(), Vec::new(), Vec::new())
}
