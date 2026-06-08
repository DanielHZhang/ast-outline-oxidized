use crate::core::*;
use regex::Regex;

use super::{ParseParts, line_offsets, nest_by_indent};

pub(super) fn parse(text: &str) -> ParseParts {
  let line_starts = line_offsets(text.as_bytes());
  let lines: Vec<&str> = text.lines().collect();
  let re = Regex::new(r"^(#{1,6})\s+(.+?)\s*$").unwrap();
  let mut flat = Vec::new();
  let mut in_code = false;
  for (i, line) in lines.iter().enumerate() {
    if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
      in_code = !in_code;
    }
    if in_code {
      continue;
    }
    if let Some(c) = re.captures(line) {
      let depth = c[1].len();
      let title = c[2].trim().to_string();
      let end = markdown_heading_end(&lines, i, depth);
      let d = Declaration::new(KIND_HEADING, title.clone(), line.trim(), i + 1, end)
        .with_range(line_starts[i], line_starts.get(end).copied().unwrap_or(text.len()));
      flat.push((depth, d));
    }
  }
  (nest_by_indent(flat), Vec::new(), Vec::new(), Vec::new())
}

fn markdown_heading_end(lines: &[&str], start_idx: usize, depth: usize) -> usize {
  let re = Regex::new(r"^(#{1,6})\s+").unwrap();
  for (i, line) in lines.iter().enumerate().skip(start_idx + 1) {
    if re.captures(line).is_some_and(|c| c[1].len() <= depth) {
      return i;
    }
  }
  lines.len()
}
