use crate::core::*;
use regex::Regex;

use super::{ParseParts, byte_to_line, find_matching_brace, line_offsets};

pub(super) fn parse(text: &str) -> ParseParts {
  let imports = text
    .lines()
    .filter_map(|line| {
      let trimmed = line.trim();
      if trimmed.starts_with("package ") || trimmed.starts_with("import ") {
        Some(trimmed.to_string())
      } else {
        None
      }
    })
    .collect();

  let line_starts = line_offsets(text.as_bytes());
  let mut declarations = Vec::new();
  declarations.extend(package_declarations(text, &line_starts));
  declarations.extend(type_declarations(text, &line_starts));
  declarations.extend(function_declarations(text, &line_starts));
  (declarations, imports, Vec::new(), Vec::new())
}

fn package_declarations(text: &str, line_starts: &[usize]) -> Vec<Declaration> {
  let package_re = Regex::new(r"(?m)^\s*package\s+([A-Za-z_][\w]*)").unwrap();
  package_re
    .captures_iter(text)
    .map(|capture| {
      let whole = capture.get(0).unwrap();
      Declaration::new(
        KIND_NAMESPACE,
        capture[1].to_string(),
        whole.as_str().trim(),
        byte_to_line(line_starts, whole.start()),
        byte_to_line(line_starts, whole.end()),
      )
      .with_range(whole.start(), whole.end())
    })
    .collect()
}

fn type_declarations(text: &str, line_starts: &[usize]) -> Vec<Declaration> {
  let type_re = Regex::new(r"(?m)^\s*type\s+([A-Za-z_][\w]*)\s+(struct|interface)\b").unwrap();
  let mut declarations = Vec::new();
  for capture in type_re.captures_iter(text) {
    let whole = capture.get(0).unwrap();
    let kind = if &capture[2] == "interface" {
      KIND_INTERFACE
    } else {
      KIND_STRUCT
    };
    let end_byte = text[whole.end()..]
      .find('{')
      .and_then(|open_rel| find_matching_brace(text, whole.end() + open_rel))
      .unwrap_or(whole.end());
    declarations.push(
      Declaration::new(
        kind,
        capture[1].to_string(),
        whole.as_str().trim(),
        byte_to_line(line_starts, whole.start()),
        byte_to_line(line_starts, end_byte),
      )
      .with_range(whole.start(), end_byte),
    );
  }
  declarations
}

fn function_declarations(text: &str, line_starts: &[usize]) -> Vec<Declaration> {
  let function_re = Regex::new(r"(?m)^\s*func\s+(?:\([^)]*\)\s*)?([A-Za-z_][\w]*)").unwrap();
  let mut declarations = Vec::new();
  for capture in function_re.captures_iter(text) {
    let whole = capture.get(0).unwrap();
    let end_byte = text[whole.end()..]
      .find('{')
      .and_then(|open_rel| find_matching_brace(text, whole.end() + open_rel))
      .unwrap_or(whole.end());
    declarations.push(
      Declaration::new(
        KIND_FUNCTION,
        capture[1].to_string(),
        whole.as_str().trim(),
        byte_to_line(line_starts, whole.start()),
        byte_to_line(line_starts, end_byte),
      )
      .with_range(whole.start(), end_byte),
    );
  }
  declarations
}
