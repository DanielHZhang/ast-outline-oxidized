use crate::core::*;
use regex::Regex;

use super::{ParseParts, byte_to_line, line_offsets};

pub(super) fn parse(text: &str) -> ParseParts {
  let re = Regex::new(r"(?m)^\s*(?:local\s+)?function\s+([A-Za-z_][\w.:]*)").unwrap();
  let line_starts = line_offsets(text.as_bytes());
  let mut decls = Vec::new();
  for c in re.captures_iter(text) {
    let m = c.get(0).unwrap();
    decls.push(
      Declaration::new(
        KIND_FUNCTION,
        c[1].to_string(),
        m.as_str().trim(),
        byte_to_line(&line_starts, m.start()),
        byte_to_line(&line_starts, m.start()),
      )
      .with_range(m.start(), m.end()),
    );
  }
  (decls, Vec::new(), Vec::new(), Vec::new())
}
