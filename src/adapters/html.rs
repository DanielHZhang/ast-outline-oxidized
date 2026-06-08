use crate::core::*;
use regex::Regex;

use super::{ParseParts, byte_to_line, line_offsets};

pub(super) fn parse(text: &str) -> ParseParts {
  let line_starts = line_offsets(text.as_bytes());
  let tag_re = Regex::new(r#"<(?P<tag>[A-Za-z][\w:-]*)(?P<attrs>[^>/]*)(/?)>"#).unwrap();
  let mut decls = Vec::new();
  let mut imports = Vec::new();
  for c in tag_re.captures_iter(text) {
    let m = c.get(0).unwrap();
    let tag = c.name("tag").unwrap().as_str().to_lowercase();
    if tag.starts_with('!') || tag == "meta" {
      continue;
    }
    let attrs = c.name("attrs").map(|m| m.as_str()).unwrap_or("");
    let sig = html_selector(&tag, attrs);
    if (tag == "script" && attrs.contains("src=")) || (tag == "link" && attrs.contains("href=")) {
      imports.push(m.as_str().to_string());
    }
    let start_line = byte_to_line(&line_starts, m.start());
    let end_line = start_line;
    let mut d = Declaration::new(KIND_HTML_ELEMENT, sig.clone(), sig.clone(), start_line, end_line)
      .with_range(m.start(), m.end());
    d.match_names = selector_tokens(&sig);
    decls.push(d);
  }
  (decls, imports, Vec::new(), Vec::new())
}

fn selector_tokens(sig: &str) -> Vec<String> {
  let re = Regex::new(r"[#.][A-Za-z_][\w-]*|[A-Za-z][\w-]*|\[[^\]]+\]").unwrap();
  re.find_iter(sig).map(|m| m.as_str().to_string()).collect()
}

fn html_selector(tag: &str, attrs: &str) -> String {
  let id_re = Regex::new(r#"id\s*=\s*['\"]([^'\"]+)['\"]"#).unwrap();
  let class_re = Regex::new(r#"class\s*=\s*['\"]([^'\"]+)['\"]"#).unwrap();
  let mut out = tag.to_string();
  if let Some(c) = id_re.captures(attrs) {
    out.push('#');
    out.push_str(&c[1]);
  }
  if let Some(c) = class_re.captures(attrs) {
    for class in c[1].split_whitespace().take(3) {
      out.push('.');
      out.push_str(class);
    }
  }
  out
}
