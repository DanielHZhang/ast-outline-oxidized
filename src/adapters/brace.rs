use crate::core::*;
use regex::Regex;

use super::{ParseParts, byte_to_line, find_matching_brace, line_offsets};

pub(super) fn parse(text: &str) -> ParseParts {
  let imports = text
    .lines()
    .filter_map(|l| {
      let t = l.trim();
      if t.starts_with("import ")
        || t.starts_with("using ")
        || t.starts_with("#include")
        || t.starts_with("package ")
        || t.starts_with("use ")
      {
        Some(t.trim_end_matches(';').to_string())
      } else {
        None
      }
    })
    .collect();
  let re = Regex::new(
		r"(?m)^[ \t]*(?P<vis>public|private|protected|internal|export|static|final|abstract|open|sealed|async|suspend|override|virtual|partial|pub|extern|mut|readonly|const|let|var|val|fun|func|function|def|interface|class|struct|enum|record|namespace|package|type|protocol|extension|object|data[ \t]+class|case[ \t]+class|trait|void|[A-Za-z_][\w<>?\[\],.:*&]+[ \t]+){0,8}(?P<kw>class|struct|interface|enum|record|namespace|package|function|func|fun|def|void|trait|type|protocol|extension|object|const|let|var|val)[ \t]+(?P<name>[A-Za-z_$][\w$]*)",
	)
	.unwrap();
  let decls = named_capture_decls(text, &re);
  (decls, imports, Vec::new(), Vec::new())
}

pub(super) fn named_capture_decls(text: &str, re: &Regex) -> Vec<Declaration> {
  let line_starts = line_offsets(text.as_bytes());
  let mut decls = Vec::new();
  for c in re.captures_iter(text) {
    let m = c.get(0).unwrap();
    let kw = c.name("kw").map(|m| m.as_str()).unwrap_or("");
    let name = c.name("name").map(|m| m.as_str()).unwrap_or("");
    if name.is_empty() {
      continue;
    }
    let kind = kind_for_keyword(kw, m.as_str());
    let end_byte = text[m.end()..]
      .find('{')
      .and_then(|open_rel| find_matching_brace(text, m.end() + open_rel))
      .unwrap_or_else(|| {
        line_starts
          .get(byte_to_line(&line_starts, m.start()))
          .copied()
          .unwrap_or(text.len())
      });
    let mut d = Declaration::new(
      kind,
      name,
      m.as_str().trim(),
      byte_to_line(&line_starts, m.start()),
      byte_to_line(&line_starts, end_byte),
    )
    .with_range(m.start(), end_byte);
    let sig = m.as_str();
    d.visibility = if sig.contains("private") {
      "private"
    } else if sig.contains("protected") {
      "protected"
    } else if sig.contains("public") || sig.contains("pub ") {
      "public"
    } else {
      ""
    }
    .to_string();
    if kind != KIND_CLASS
      && kind != KIND_STRUCT
      && kind != KIND_INTERFACE
      && kind != KIND_ENUM
      && kind != KIND_RECORD
      && kind != KIND_NAMESPACE
      && kind != KIND_FIELD
    {
      d.kind = KIND_FUNCTION.to_string();
    }
    decls.push(d);
  }
  decls
}

fn kind_for_keyword(kw: &str, sig: &str) -> &'static str {
  let norm = kw.split_whitespace().last().unwrap_or(kw);
  match norm {
    "class" | "object" | "extension" => KIND_CLASS,
    "struct" => KIND_STRUCT,
    "interface" | "protocol" | "trait" => KIND_INTERFACE,
    "record" => KIND_RECORD,
    "enum" => KIND_ENUM,
    "namespace" | "package" | "impl" => KIND_NAMESPACE,
    "let" | "var" | "val" | "const" if !sig.contains("=>") => KIND_FIELD,
    _ => KIND_FUNCTION,
  }
}
