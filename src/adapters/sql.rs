use crate::core::*;
use regex::Regex;

use super::{ParseParts, byte_to_line, line_offsets};

pub(super) fn parse(text: &str) -> ParseParts {
  let line_starts = line_offsets(text.as_bytes());
  let table_re = Regex::new(r#"(?im)^\s*CREATE\s+(TABLE|VIEW)\s+(?:IF\s+NOT\s+EXISTS\s+)?([\w.\"]+)"#).unwrap();
  let col_re = Regex::new(r"(?m)^\s*([A-Za-z_][\w]*)\s+([A-Za-z][\w()]+)").unwrap();
  let mut decls = Vec::new();
  for c in table_re.captures_iter(text) {
    let m = c.get(0).unwrap();
    let kind = if c[1].eq_ignore_ascii_case("VIEW") {
      KIND_VIEW
    } else {
      KIND_TABLE
    };
    let name = c[2].trim_matches('"').to_string();
    let end_byte = text[m.start()..]
      .find(';')
      .map(|n| m.start() + n + 1)
      .unwrap_or(text.len());
    let mut d = Declaration::new(
      kind,
      name.clone(),
      m.as_str().trim(),
      byte_to_line(&line_starts, m.start()),
      byte_to_line(&line_starts, end_byte),
    )
    .with_range(m.start(), end_byte);
    for col in col_re.captures_iter(&text[m.end()..end_byte]) {
      let cm = col.get(0).unwrap();
      let absolute = m.end() + cm.start();
      d.children.push(
        Declaration::new(
          KIND_FIELD,
          col[1].to_string(),
          cm.as_str().trim(),
          byte_to_line(&line_starts, absolute),
          byte_to_line(&line_starts, absolute),
        )
        .with_range(absolute, absolute + cm.as_str().len()),
      );
    }
    decls.push(d);
  }
  (decls, Vec::new(), Vec::new(), Vec::new())
}
