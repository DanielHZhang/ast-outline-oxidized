use crate::core::*;
use crate::grep::GrepFileResult;
use crate::render::Renderer;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

pub const SCHEMA_VERSION: usize = 1;
const TOOL: &str = "ast-outline";

pub struct JsonOutput;

impl JsonOutput {
  pub fn outline(results: &[ParseResult], opts: &OutlineOptions, notes: &[String]) -> String {
    let files: Vec<_> = results
      .iter()
      .map(|r| {
        let decls = Core::filter_declarations(
          &r.declarations,
          opts.include_private,
          opts.include_fields,
          opts.include_docs,
          opts.include_attrs,
        );
        Self::parse_result(r, &decls, None)
      })
      .collect();
    Self::emit(json!({
        "tool": TOOL,
        "schema_version": SCHEMA_VERSION,
        "command": "outline",
        "notes": notes,
        "files": files
    }))
  }

  pub fn digest(results: &[ParseResult], opts: &DigestOptions, notes: &[String]) -> String {
    let root = common_root_path(results);
    let files: Vec<_> = results
      .iter()
      .map(|r| {
        let decls = Core::filter_declarations(&r.declarations, opts.include_private, opts.include_fields, true, true);
        Self::parse_result(r, &decls, root.as_deref())
      })
      .collect();
    let summary = json!({
        "files": files.len(),
        "types": files
            .iter()
            .map(|f| f["counts"]["types"].as_u64().unwrap_or(0))
            .sum::<u64>(),
        "methods": files
            .iter()
            .map(|f| f["counts"]["methods"].as_u64().unwrap_or(0))
            .sum::<u64>(),
        "fields": files
            .iter()
            .map(|f| f["counts"]["fields"].as_u64().unwrap_or(0))
            .sum::<u64>(),
    });
    Self::emit(json!({
        "tool": TOOL,
        "schema_version": SCHEMA_VERSION,
        "command": "digest",
        "root": root.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        "notes": notes,
        "summary": summary,
        "files": files
    }))
  }

  pub fn grep(results: &[GrepFileResult], notes: &[String]) -> String {
    let root = common_root_for_paths(&results.iter().map(|r| r.path.as_path()).collect::<Vec<_>>());
    let files: Vec<_> = results
      .iter()
      .map(|fr| {
        let matches: Vec<_> = fr
          .matches
          .iter()
          .map(|m| {
            json!({
                "line": m.line,
                "column": m.column,
                "line_content": m.line_content,
                "kind": m.kind,
                "enclosing_path": m.enclosing_path
                    .iter()
                    .map(|d| json!({"kind": d.kind, "name": d.name}))
                    .collect::<Vec<_>>()
            })
          })
          .collect();
        json!({
            "path": rel_path(&fr.path, root.as_deref()),
            "language": fr.language,
            "matches": matches,
            "filtered_count": fr.filtered_count,
            "truncated_count": fr.truncated_count
        })
      })
      .collect();
    let mut kind_counts: BTreeMap<String, usize> = BTreeMap::new();
    for fr in results {
      for m in &fr.matches {
        *kind_counts.entry(m.kind.clone()).or_default() += 1;
      }
    }
    let summary = json!({
        "total_matches": results.iter().map(|fr| fr.matches.len()).sum::<usize>(),
        "files_with_matches": results.iter().filter(|fr| !fr.matches.is_empty()).count(),
        "filtered_count": results.iter().map(|fr| fr.filtered_count).sum::<usize>(),
        "truncated_count": results.iter().map(|fr| fr.truncated_count).sum::<usize>(),
        "kind_counts": kind_counts
    });
    Self::emit(json!({
        "tool": TOOL,
        "schema_version": SCHEMA_VERSION,
        "command": "grep",
        "root": root.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        "notes": notes,
        "summary": summary,
        "files": files
    }))
  }

  pub fn show(
    file: &str,
    query_results: &[(String, Vec<SymbolMatch>)],
    view: &str,
    no_doc: bool,
    notes: &[String],
  ) -> String {
    let results: Vec<_> = query_results
      .iter()
      .map(|(query, matches)| {
        let ms: Vec<_> = matches.iter().map(|m| Self::symbol_match(m, view, no_doc)).collect();
        json!({"query": query, "matches": ms})
      })
      .collect();
    Self::emit(json!({
        "tool": TOOL,
        "schema_version": SCHEMA_VERSION,
        "command": "show",
        "file": file,
        "notes": notes,
        "results": results
    }))
  }

  pub fn show_dir(
    directory: &str,
    glob: &str,
    query_results: &[(String, Vec<(std::path::PathBuf, SymbolMatch)>)],
    view: &str,
    no_doc: bool,
    notes: &[String],
  ) -> String {
    let results: Vec<_> = query_results
      .iter()
      .map(|(query, matches)| {
        let ambiguous = matches.len() > 1;
        let ms: Vec<_> = matches
          .iter()
          .map(|(path, m)| {
            if ambiguous {
              json!({
                  "file": path.to_string_lossy(),
                  "qualified_name": m.qualified_name,
                  "kind": m.kind,
                  "start_line": m.start_line,
                  "end_line": m.end_line
              })
            } else {
              let mut obj = Self::symbol_match(m, view, no_doc);
              if let Some(map) = obj.as_object_mut() {
                map.insert("file".to_string(), json!(path.to_string_lossy().to_string()));
              }
              obj
            }
          })
          .collect();
        json!({"query": query, "ambiguous": ambiguous, "matches": ms})
      })
      .collect();
    Self::emit(json!({
        "tool": TOOL,
        "schema_version": SCHEMA_VERSION,
        "command": "show",
        "directory": directory,
        "glob": glob,
        "notes": notes,
        "results": results
    }))
  }

  pub fn error(command: &str, notes: &[String], hint: Option<&str>) -> String {
    let mut error = json!({"notes": notes});
    if let Some(h) = hint {
      error["hint"] = json!(h);
    }
    Self::emit(json!({
        "tool": TOOL,
        "schema_version": SCHEMA_VERSION,
        "command": command,
        "error": error
    }))
  }

  fn parse_result(r: &ParseResult, decls: &[Declaration], root: Option<&Path>) -> serde_json::Value {
    let counts = Core::collect_counts(&r.declarations);
    json!({
        "path": rel_path(&r.path, root),
        "language": r.language,
        "line_count": r.line_count,
        "error_count": r.error_count,
        "tokens_estimate": Core::estimate_tokens(&r.source),
        "size": Core::size_label(Core::estimate_tokens(&r.source))
            .trim_matches(&['[', ']'][..]),
        "counts": counts,
        "imports": r.imports,
        "conditional_imports_count": r.conditional_imports_count,
        "import_regions": r.import_regions
            .iter()
            .map(|(s, e)| json!({"start": s, "end": e}))
            .collect::<Vec<_>>(),
        "noise_regions": r.noise_regions
            .iter()
            .map(|(s, e, k)| json!({"start": s, "end": e, "kind": k}))
            .collect::<Vec<_>>(),
        "declarations": decls,
    })
  }

  fn symbol_match(m: &SymbolMatch, view: &str, no_doc: bool) -> serde_json::Value {
    let mut source = if view == "signature" {
      Renderer::signature_view(m)
    } else {
      m.source.clone()
    };
    if no_doc {
      source = Core::strip_leading_doc(&source);
    }
    json!({
        "qualified_name": m.qualified_name,
        "kind": m.kind,
        "start_line": m.start_line,
        "end_line": m.end_line,
        "ancestor_signatures": m.ancestor_signatures,
        "signature": m.decl.signature,
        "source": source
    })
  }

  fn emit(v: serde_json::Value) -> String {
    serde_json::to_string_pretty(&v).unwrap()
  }
}

fn rel_path(path: &Path, root: Option<&Path>) -> String {
  root.and_then(|root| path.strip_prefix(root).ok()).map_or_else(
    || path.to_string_lossy().to_string(),
    |rel| rel.to_string_lossy().to_string(),
  )
}

fn common_root_path(results: &[ParseResult]) -> Option<std::path::PathBuf> {
  let paths: Vec<&Path> = results.iter().map(|r| r.path.as_path()).collect();
  common_root_for_paths(&paths)
}

fn common_root_for_paths(paths: &[&Path]) -> Option<std::path::PathBuf> {
  if paths.is_empty() {
    return None;
  }
  let mut components: Vec<_> = paths[0]
    .parent()
    .unwrap_or_else(|| Path::new(""))
    .components()
    .collect();
  for path in paths.iter().skip(1) {
    let other: Vec<_> = path.parent().unwrap_or_else(|| Path::new("")).components().collect();
    let mut i = 0;
    while i < components.len() && i < other.len() && components[i] == other[i] {
      i += 1;
    }
    components.truncate(i);
  }
  let mut root = std::path::PathBuf::new();
  for component in components {
    root.push(component.as_os_str());
  }
  Some(root)
}
