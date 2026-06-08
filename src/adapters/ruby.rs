use crate::core::*;
use regex::Regex;

use super::{ParseParts, byte_to_line, line_offsets};

pub(super) fn parse(text: &str) -> ParseParts {
  let re = Regex::new(r"(?m)^\s*(class|module|def)\s+([A-Za-z_][\w:!?=]*)").unwrap();
  let imports = text
    .lines()
    .filter(|l| l.trim_start().starts_with("require") || l.trim_start().starts_with("load "))
    .map(|l| l.trim().to_string())
    .collect();
  (
    regex_decls(text, &re, |kw| {
      if kw == "def" {
        KIND_FUNCTION
      } else if kw == "module" {
        KIND_NAMESPACE
      } else {
        KIND_CLASS
      }
    }),
    imports,
    Vec::new(),
    Vec::new(),
  )
}

fn regex_decls<F>(text: &str, re: &Regex, mapper: F) -> Vec<Declaration>
where
  F: Fn(&str) -> &'static str,
{
  let line_starts = line_offsets(text.as_bytes());
  let mut decls = Vec::new();
  for c in re.captures_iter(text) {
    let m = c.get(0).unwrap();
    let kw = c.get(1).map(|m| m.as_str()).unwrap_or("");
    let name = c
      .get(2)
      .map(|m| m.as_str())
      .unwrap_or_else(|| c.get(1).map(|m| m.as_str()).unwrap_or(""));
    decls.push(
      Declaration::new(
        mapper(kw),
        name,
        m.as_str().trim(),
        byte_to_line(&line_starts, m.start()),
        byte_to_line(&line_starts, m.start()),
      )
      .with_range(m.start(), m.end()),
    );
  }
  decls
}
