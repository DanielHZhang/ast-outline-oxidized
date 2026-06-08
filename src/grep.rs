use crate::core::*;
use regex::{Regex, RegexBuilder};
use std::collections::HashSet;
use std::path::PathBuf;

pub const KIND_DEF: &str = "def";
pub const KIND_CALL: &str = "call";
pub const KIND_REF: &str = "ref";
pub const KIND_IMPORT: &str = "import";
pub const KIND_COMMENT: &str = "comment";
pub const KIND_STRING: &str = "string";

#[derive(Clone, Debug)]
pub struct GrepOptions {
  pub patterns: Vec<String>,
  pub regex: bool,
  pub case_insensitive: bool,
  pub word: bool,
  pub include_noise: bool,
  pub max_count: Option<usize>,
  pub kind_filter: Option<HashSet<String>>,
  pub files_with_matches: bool,
  pub count: bool,
}

#[derive(Clone, Debug)]
pub struct GrepMatch {
  pub line: usize,
  pub column: usize,
  pub line_content: String,
  pub kind: String,
  pub enclosing_path: Vec<Declaration>,
}

#[derive(Clone, Debug)]
pub struct GrepFileResult {
  pub path: PathBuf,
  pub language: String,
  pub matches: Vec<GrepMatch>,
  pub filtered_count: usize,
  pub truncated_count: usize,
}

pub struct GrepEngine;

impl GrepEngine {
  pub fn run(result: &ParseResult, opts: &GrepOptions) -> GrepFileResult {
    let matcher = PatternMatcher::new(opts);
    let text = result.source_text();
    let mut out = GrepFileResult {
      path: result.path.clone(),
      language: result.language.clone(),
      matches: Vec::new(),
      filtered_count: 0,
      truncated_count: 0,
    };
    let mut visible = 0usize;
    for (idx, line) in text.lines().enumerate() {
      let line_no = idx + 1;
      for (start, end) in matcher.finds(line) {
        let column = start + 1;
        let enclosing = Self::enclosing(&result.declarations, line_no);
        let mut kind = classify(line, column, end + 1, &result.language);
        if Self::is_definition_line(&enclosing, line_no, line) {
          kind = KIND_DEF.to_string();
        }
        let is_noise = kind == KIND_COMMENT || kind == KIND_STRING;
        if is_noise && !opts.include_noise {
          out.filtered_count += 1;
          continue;
        }
        if opts.kind_filter.as_ref().is_some_and(|filter| !filter.contains(&kind)) {
          continue;
        }
        if opts.max_count.is_some_and(|max| visible >= max) {
          out.truncated_count += 1;
          continue;
        }
        visible += 1;
        out.matches.push(GrepMatch {
          line: line_no,
          column,
          line_content: line.trim_end().to_string(),
          kind,
          enclosing_path: enclosing,
        });
      }
    }
    out
  }

  pub fn render(results: &[GrepFileResult], opts: &GrepOptions) -> String {
    if opts.files_with_matches {
      return results
        .iter()
        .filter(|r| !r.matches.is_empty())
        .map(|r| r.path.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    }
    if opts.count {
      return results
        .iter()
        .map(|r| format!("{}:{}", r.path.to_string_lossy(), r.matches.len()))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    }
    let mut out = Vec::new();
    for fr in results.iter().filter(|r| !r.matches.is_empty()) {
      out.push(format!(
        "# {} ({} matches)",
        Core::display_path(&fr.path),
        fr.matches.len() + fr.truncated_count,
      ));
      let (imports, matches): (Vec<_>, Vec<_>) = fr.matches.iter().partition(|m| m.kind == KIND_IMPORT);
      if !imports.is_empty() {
        out.push(String::new());
        out.push("## imports".to_string());
        for m in imports {
          out.push(render_match_line(m, 1));
        }
      }
      if !matches.is_empty() {
        out.push(String::new());
        out.push("## matches".to_string());
        let mut last_scope = String::new();
        for m in matches {
          let scope = m
            .enclosing_path
            .iter()
            .map(|d| format!("{}{}", d.signature, d.lines_suffix()))
            .collect::<Vec<_>>()
            .join("\n");
          if !scope.is_empty() && scope != last_scope {
            for line in scope.lines() {
              out.push(line.to_string());
            }
            last_scope = scope;
          }
          out.push(render_match_line(
            m,
            if m.enclosing_path.is_empty() {
              1
            } else {
              m.enclosing_path.len() + 1
            },
          ));
        }
      }
      if fr.filtered_count > 0 {
        out.push(format!(
          "# filtered — {} matches inside comments/strings (use --include-noise)",
          fr.filtered_count,
        ));
      }
      if fr.truncated_count > 0 {
        out.push(format!(
          "# truncated — {} more matches in this file (raise -m/--max-count)",
          fr.truncated_count,
        ));
      }
      out.push(String::new());
    }
    if out.is_empty() {
      "# note: no matches\n".to_string()
    } else {
      format!("{}\n", out.join("\n").trim_end())
    }
  }

  fn enclosing(decls: &[Declaration], line: usize) -> Vec<Declaration> {
    for d in decls {
      let end = d.end_line.max(d.start_line);
      if d.start_line <= line && line <= end {
        let mut chain = vec![d.clone()];
        chain.extend(Self::enclosing(&d.children, line));
        return chain;
      }
    }
    Vec::new()
  }

  fn is_definition_line(enclosing: &[Declaration], line_no: usize, line: &str) -> bool {
    if enclosing.iter().any(|d| d.start_line == line_no) {
      return true;
    }
    let t = line.trim_start();
    t.starts_with("class ")
      || t.starts_with("def ")
      || t.starts_with("fn ")
      || t.starts_with("function ")
      || t.starts_with("interface ")
      || t.starts_with("struct ")
      || t.starts_with("enum ")
  }
}

struct PatternMatcher {
  regexes: Vec<Regex>,
}

impl PatternMatcher {
  fn new(opts: &GrepOptions) -> Self {
    let mut regexes = Vec::new();
    let fallback = Regex::new("$^").unwrap();
    for pattern in &opts.patterns {
      let mut pat = if opts.regex {
        pattern.clone()
      } else {
        regex::escape(pattern)
      };
      if opts.word {
        pat = format!(r"\b(?:{})\b", pat);
      }
      let re = RegexBuilder::new(&pat)
        .case_insensitive(opts.case_insensitive)
        .build()
        .unwrap_or_else(|_| fallback.clone());
      regexes.push(re);
    }
    Self { regexes }
  }

  fn finds(&self, line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for re in &self.regexes {
      out.extend(re.find_iter(line).map(|m| (m.start(), m.end())));
    }
    out.sort_unstable();
    out.dedup();
    out
  }
}

fn classify(line: &str, column: usize, match_end_column: usize, language: &str) -> String {
  let stripped = line.trim_start();
  let comment_prefixes: &[&str] = match language {
    "python" | "ruby" | "yaml" => &["#"],
    "html" => &["<!--"],
    "sql" => &["--"],
    _ => &["//", "/*", "*", "#"],
  };
  for prefix in comment_prefixes {
    if stripped.starts_with(prefix) {
      return KIND_COMMENT.to_string();
    }
    if line.find(prefix).is_some_and(|idx| idx < column.saturating_sub(1)) {
      return KIND_COMMENT.to_string();
    }
  }
  let imports = ["import ", "from ", "using ", "use ", "#include", "require", "package "];
  if imports.iter().any(|p| stripped.starts_with(p)) {
    return KIND_IMPORT.to_string();
  }
  if inside_string(line, column.saturating_sub(1)) {
    return KIND_STRING.to_string();
  }
  if next_call_paren(line, match_end_column.saturating_sub(1)) {
    KIND_CALL.to_string()
  } else {
    KIND_REF.to_string()
  }
}

fn inside_string(line: &str, idx: usize) -> bool {
  let mut single = false;
  let mut double = false;
  let mut escape = false;
  for ch in line.chars().take(idx) {
    if escape {
      escape = false;
      continue;
    }
    if ch == '\\' {
      escape = true;
      continue;
    }
    if ch == '\'' && !double {
      single = !single;
    }
    if ch == '"' && !single {
      double = !double;
    }
  }
  single || double
}

fn next_call_paren(line: &str, mut idx: usize) -> bool {
  let chars: Vec<char> = line.chars().collect();
  while idx < chars.len() {
    let c = chars[idx];
    if c.is_alphanumeric() || c == '_' || c == '$' {
      idx += 1;
      continue;
    }
    if c.is_whitespace() || matches!(c, '<' | '>' | ':' | '?' | '.' | '!' | ',' | '[' | ']') {
      idx += 1;
      continue;
    }
    return c == '(';
  }
  false
}

fn render_match_line(m: &GrepMatch, indent: usize) -> String {
  let tag = match m.kind.as_str() {
    KIND_DEF => " [def]",
    KIND_IMPORT => " [import]",
    KIND_COMMENT => " [comment]",
    KIND_STRING => " [string]",
    _ => "",
  };
  format!(
    "{}> L{}: {}{}",
    "    ".repeat(indent),
    m.line,
    m.line_content.trim(),
    tag,
  )
}
