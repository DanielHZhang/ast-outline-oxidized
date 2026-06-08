use serde::Serialize;
use std::path::{Path, PathBuf};

pub const KIND_NAMESPACE: &str = "namespace";
pub const KIND_CLASS: &str = "class";
pub const KIND_STRUCT: &str = "struct";
pub const KIND_INTERFACE: &str = "interface";
pub const KIND_RECORD: &str = "record";
pub const KIND_ENUM: &str = "enum";
pub const KIND_ENUM_MEMBER: &str = "enum_member";
pub const KIND_METHOD: &str = "method";
pub const KIND_FUNCTION: &str = "function";
pub const KIND_CTOR: &str = "ctor";
pub const KIND_DTOR: &str = "dtor";
pub const KIND_PROPERTY: &str = "property";
pub const KIND_INDEXER: &str = "indexer";
pub const KIND_FIELD: &str = "field";
pub const KIND_EVENT: &str = "event";
pub const KIND_DELEGATE: &str = "delegate";
pub const KIND_OPERATOR: &str = "operator";
pub const KIND_BLOCK: &str = "block";
pub const KIND_HEADING: &str = "heading";
pub const KIND_CODE_BLOCK: &str = "code_block";
pub const KIND_YAML_KEY: &str = "yaml_key";
pub const KIND_YAML_DOC: &str = "yaml_doc";
pub const KIND_RULE: &str = "rule";
pub const KIND_AT_RULE: &str = "at_rule";
pub const KIND_MIXIN: &str = "mixin";
pub const KIND_VARIABLE: &str = "variable";
pub const KIND_PLACEHOLDER: &str = "placeholder";
pub const KIND_TABLE: &str = "table";
pub const KIND_VIEW: &str = "view";
pub const KIND_HTML_ELEMENT: &str = "html_element";

#[derive(Clone, Debug, Default, Serialize)]
pub struct Declaration {
  pub kind: String,
  pub name: String,
  pub signature: String,
  pub bases: Vec<String>,
  pub attrs: Vec<String>,
  pub docs: Vec<String>,
  pub docs_inside: bool,
  pub visibility: String,
  pub native_kind: String,
  pub start_line: usize,
  pub end_line: usize,
  pub start_byte: usize,
  pub end_byte: usize,
  pub doc_start_byte: usize,
  pub children: Vec<Declaration>,
  pub match_names: Vec<String>,
}

impl Declaration {
  pub fn new(
    kind: &str,
    name: impl Into<String>,
    signature: impl Into<String>,
    start_line: usize,
    end_line: usize,
  ) -> Self {
    Self {
      kind: kind.to_string(),
      name: name.into(),
      signature: signature.into(),
      start_line,
      end_line,
      ..Self::default()
    }
  }

  pub fn with_range(mut self, start_byte: usize, end_byte: usize) -> Self {
    self.start_byte = start_byte;
    self.end_byte = end_byte;
    self
  }

  pub fn lines_suffix(&self) -> String {
    if self.start_line == 0 {
      String::new()
    } else if self.start_line == self.end_line || self.end_line == 0 {
      format!("  L{}", self.start_line)
    } else {
      format!("  L{}-{}", self.start_line, self.end_line)
    }
  }

  pub fn is_type(&self) -> bool {
    matches!(
      self.kind.as_str(),
      KIND_CLASS | KIND_STRUCT | KIND_INTERFACE | KIND_RECORD | KIND_ENUM | KIND_TABLE | KIND_VIEW
    )
  }

  pub fn is_callable(&self) -> bool {
    matches!(
      self.kind.as_str(),
      KIND_METHOD | KIND_FUNCTION | KIND_CTOR | KIND_DTOR | KIND_OPERATOR | KIND_MIXIN
    )
  }

  pub fn is_field_like(&self) -> bool {
    matches!(
      self.kind.as_str(),
      KIND_FIELD | KIND_PROPERTY | KIND_EVENT | KIND_INDEXER | KIND_VARIABLE | KIND_CODE_BLOCK
    )
  }

  pub fn match_tokens(&self) -> Vec<String> {
    if self.match_names.is_empty() {
      vec![self.name.clone()]
    } else {
      self.match_names.clone()
    }
  }
}

#[derive(Clone, Debug)]
pub struct ParseResult {
  pub path: PathBuf,
  pub language: String,
  pub source: Vec<u8>,
  pub line_count: usize,
  pub declarations: Vec<Declaration>,
  pub error_count: usize,
  pub imports: Vec<String>,
  pub conditional_imports_count: usize,
  pub noise_regions: Vec<(usize, usize, String)>,
  pub import_regions: Vec<(usize, usize)>,
}

impl ParseResult {
  pub fn source_text(&self) -> String {
    String::from_utf8_lossy(&self.source).into_owned()
  }
}

#[derive(Clone, Debug)]
pub struct OutlineOptions {
  pub include_private: bool,
  pub include_fields: bool,
  pub include_docs: bool,
  pub include_attrs: bool,
  pub include_line_numbers: bool,
  pub max_doc_lines: usize,
  pub show_imports: bool,
}

impl Default for OutlineOptions {
  fn default() -> Self {
    Self {
      include_private: true,
      include_fields: true,
      include_docs: true,
      include_attrs: true,
      include_line_numbers: true,
      max_doc_lines: 6,
      show_imports: false,
    }
  }
}

#[derive(Clone, Debug)]
pub struct DigestOptions {
  pub include_private: bool,
  pub include_fields: bool,
  pub max_members_per_type: usize,
  pub max_heading_depth: usize,
  pub show_imports: bool,
  pub format: String,
}

impl Default for DigestOptions {
  fn default() -> Self {
    Self {
      include_private: false,
      include_fields: false,
      max_members_per_type: 50,
      max_heading_depth: 3,
      show_imports: false,
      format: "default".to_string(),
    }
  }
}

#[derive(Clone, Debug)]
pub struct SymbolMatch {
  pub qualified_name: String,
  pub kind: String,
  pub start_line: usize,
  pub end_line: usize,
  pub source: String,
  pub ancestor_signatures: Vec<String>,
  pub decl: Declaration,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Counts {
  pub types: usize,
  pub methods: usize,
  pub fields: usize,
  pub headings: usize,
  pub code_blocks: usize,
  pub elements: usize,
}

pub struct Core;

impl Core {
  pub fn estimate_tokens(source: &[u8]) -> usize {
    String::from_utf8_lossy(source).chars().count() / 4
  }

  pub fn size_label(token_count: usize) -> &'static str {
    if token_count < 500 {
      "[tiny]"
    } else if token_count < 5_000 {
      "[medium]"
    } else if token_count < 100_000 {
      "[large]"
    } else {
      "[huge]"
    }
  }

  pub fn collect_counts(decls: &[Declaration]) -> Counts {
    let mut counts = Counts::default();
    let mut stack: Vec<&Declaration> = decls.iter().collect();
    while let Some(d) = stack.pop() {
      if d.is_type() {
        counts.types += 1;
      } else if d.is_callable() {
        counts.methods += 1;
      } else if matches!(d.kind.as_str(), KIND_FIELD | KIND_PROPERTY | KIND_EVENT | KIND_INDEXER) {
        counts.fields += 1;
      } else if d.kind == KIND_HEADING {
        counts.headings += 1;
      } else if d.kind == KIND_CODE_BLOCK {
        counts.code_blocks += 1;
      } else if d.kind == KIND_HTML_ELEMENT {
        counts.elements += 1;
      }
      stack.extend(d.children.iter());
    }
    counts
  }

  pub fn filter_declarations(
    decls: &[Declaration],
    include_private: bool,
    include_fields: bool,
    include_docs: bool,
    include_attrs: bool,
  ) -> Vec<Declaration> {
    decls
      .iter()
      .filter_map(|d| {
        if !include_fields && d.is_field_like() {
          return None;
        }
        if !include_private && d.visibility == "private" {
          return None;
        }
        let mut copy = d.clone();
        if !include_docs {
          copy.docs.clear();
        }
        if !include_attrs {
          copy.attrs.clear();
        }
        copy.children = Self::filter_declarations(
          &d.children,
          include_private,
          include_fields,
          include_docs,
          include_attrs,
        );
        Some(copy)
      })
      .collect()
  }

  pub fn display_path(path: &Path) -> String {
    match std::env::current_dir()
      .ok()
      .and_then(|cwd| path.strip_prefix(cwd).ok().map(|p| p.to_path_buf()))
    {
      Some(rel) => rel.to_string_lossy().into_owned(),
      None => path.to_string_lossy().into_owned(),
    }
  }

  pub fn line_slice(source: &str, start_line: usize, end_line: usize) -> String {
    if start_line == 0 {
      return String::new();
    }
    let mut out = Vec::new();
    for (idx, line) in source.lines().enumerate() {
      let line_no = idx + 1;
      if line_no >= start_line && line_no <= end_line.max(start_line) {
        out.push(line);
      }
    }
    out.join("\n")
  }

  pub fn find_symbols(result: &ParseResult, query: &str) -> Vec<SymbolMatch> {
    let source = result.source_text();
    let mut out = Vec::new();
    Self::find_in_decls(
      &result.declarations,
      query,
      &source,
      &mut Vec::new(),
      &mut out,
      result.language == "markdown",
    );
    out
  }

  fn find_in_decls(
    decls: &[Declaration],
    query: &str,
    source: &str,
    ancestors: &mut Vec<Declaration>,
    out: &mut Vec<SymbolMatch>,
    substring: bool,
  ) {
    for d in decls {
      let mut matched_name = None;
      for token in d.match_tokens() {
        if Self::symbol_matches(&token, query, substring) {
          matched_name = Some(token);
          break;
        }
      }
      if let Some(name) = matched_name {
        let mut parts: Vec<String> = ancestors
          .iter()
          .filter(|a| a.kind != KIND_NAMESPACE)
          .map(|a| a.name.clone())
          .collect();
        parts.push(name);
        let start = if d.doc_start_byte > 0 {
          d.doc_start_byte
        } else {
          d.start_byte
        };
        let src = if d.end_byte > start && d.end_byte <= source.len() {
          source[start..d.end_byte].trim_end_matches('\n').to_string()
        } else {
          Self::line_slice(source, d.start_line, d.end_line)
        };
        out.push(SymbolMatch {
          qualified_name: parts.join("."),
          kind: d.kind.clone(),
          start_line: d.start_line,
          end_line: d.end_line,
          source: src,
          ancestor_signatures: ancestors.iter().map(|a| a.signature.clone()).collect(),
          decl: d.clone(),
        });
      }
      ancestors.push(d.clone());
      Self::find_in_decls(&d.children, query, source, ancestors, out, substring);
      ancestors.pop();
    }
  }

  fn symbol_matches(name: &str, query: &str, substring: bool) -> bool {
    if substring {
      return name.to_lowercase().contains(&query.to_lowercase());
    }
    name == query || name.ends_with(&format!(".{query}")) || query.ends_with(&format!(".{name}"))
  }

  pub fn strip_leading_doc(src: &str) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut i = 0;
    while i < lines.len() && lines[i].trim_start().starts_with("///") {
      i += 1;
    }
    if i > 0 {
      return lines[i..].join("\n");
    }
    src.to_string()
  }
}
