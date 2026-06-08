use crate::core::*;
use regex::Regex;

use super::{ParseParts, byte_to_line, find_matching_brace, line_offsets};

pub(super) fn parse(text: &str) -> ParseParts {
  let line_starts = line_offsets(text.as_bytes());
  let mut decls = Vec::new();
  let re = Regex::new(r"(?m)^\s*([^@{}][^{]+|@(media|supports|layer|keyframes|mixin|function)[^{]+)\{").unwrap();
  for m in re.captures_iter(text) {
    let whole = m.get(0).unwrap();
    let sig = m[1].trim().to_string();
    let start_line = byte_to_line(&line_starts, whole.start());
    let end_byte = find_matching_brace(text, whole.end() - 1).unwrap_or(whole.end());
    let end_line = byte_to_line(&line_starts, end_byte);
    let kind = if sig.starts_with("@mixin") || sig.starts_with("@function") {
      KIND_MIXIN
    } else if sig.starts_with('@') {
      KIND_AT_RULE
    } else {
      KIND_RULE
    };
    let mut d = Declaration::new(kind, selector_name(&sig), sig.clone(), start_line, end_line)
      .with_range(whole.start(), end_byte);
    d.match_names = selector_tokens(&sig);
    decls.push(d);
  }
  (decls, Vec::new(), Vec::new(), Vec::new())
}

fn selector_name(sig: &str) -> String {
  selector_tokens(sig)
    .into_iter()
    .next()
    .unwrap_or_else(|| sig.trim().to_string())
}

fn selector_tokens(sig: &str) -> Vec<String> {
  let re = Regex::new(r"[#.][A-Za-z_][\w-]*|[A-Za-z][\w-]*|\[[^\]]+\]").unwrap();
  re.find_iter(sig).map(|m| m.as_str().to_string()).collect()
}
