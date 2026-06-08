use crate::core::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Renderer;

impl Renderer {
  pub fn render_outline(result: &ParseResult, opts: &OutlineOptions) -> String {
    let label = Core::size_label(Core::estimate_tokens(&result.source));
    let mut lines = vec![Self::format_file_header(
      &format!("# {} {}", Core::display_path(&result.path), label),
      result,
      true,
    )];
    if result.error_count > 0 {
      lines.push(Self::warning(result));
    }
    if opts.show_imports && (!result.imports.is_empty() || result.conditional_imports_count > 0) {
      lines.push(format!(
        "# {}",
        Self::imports_line(&result.imports, result.conditional_imports_count),
      ));
    }
    for decl in &result.declarations {
      Self::render_decl(decl, opts, 0, &mut lines);
    }
    lines.join("\n")
  }

  pub fn render_digest(results: &[ParseResult], opts: &DigestOptions, root: Option<&Path>) -> String {
    if results.is_empty() {
      return "# no files\n".to_string();
    }
    let root = root.map(|p| p.to_path_buf()).unwrap_or_else(|| common_root(results));
    if opts.format == "names" {
      return Self::render_digest_names(results, opts, &root);
    }
    let mut grouped: BTreeMap<PathBuf, Vec<&ParseResult>> = BTreeMap::new();
    for r in results {
      grouped
        .entry(r.path.parent().unwrap_or_else(|| Path::new("")).to_path_buf())
        .or_default()
        .push(r);
    }
    let mut body = Vec::new();
    let mut legend = Legend::default();
    for (dir, files) in grouped {
      let mut file_blocks = Vec::new();
      for r in files {
        let block = Self::digest_one(r, opts, &mut legend);
        if !block.is_empty() {
          file_blocks.push(block);
        }
      }
      if file_blocks.is_empty() {
        continue;
      }
      let rel = dir.strip_prefix(&root).unwrap_or(&dir).to_string_lossy();
      body.push(format!("{rel}/"));
      for block in file_blocks {
        body.extend(block);
      }
      body.push(String::new());
    }
    if body.is_empty() && opts.format == "compact" {
      return "# note: all files hidden (no declarations under current filters)\n".to_string();
    }
    let mut lines = Vec::new();
    if let Some(l) = legend.render() {
      lines.push(l);
    }
    lines.extend(body);
    format!("{}\n", lines.join("\n").trim_end())
  }

  pub fn render_show(file: &Path, matches: &[SymbolMatch], view: &str, no_doc: bool) -> String {
    if matches.is_empty() {
      return "# note: symbol not found\n".to_string();
    }
    let mut out = Vec::new();
    for m in matches {
      out.push(format!(
        "# {}:{}-{} {} {}",
        Core::display_path(file),
        m.start_line,
        m.end_line,
        m.kind,
        m.qualified_name,
      ));
      for a in &m.ancestor_signatures {
        out.push(format!("# in {a}"));
      }
      let mut source = if view == "signature" {
        Self::signature_view(m)
      } else {
        m.source.clone()
      };
      if no_doc {
        source = Core::strip_leading_doc(&source);
      }
      out.push(source);
    }
    format!("{}\n", out.join("\n"))
  }

  pub fn signature_view(m: &SymbolMatch) -> String {
    let mut lines = Vec::new();
    if !m.decl.docs_inside {
      lines.extend(m.decl.docs.iter().take(6).cloned());
    }
    let attr = if m.decl.attrs.is_empty() {
      String::new()
    } else {
      format!("{} ", m.decl.attrs.join(" "))
    };
    if m.decl.kind == KIND_NAMESPACE {
      lines.push(format!("namespace {}", m.decl.name));
    } else {
      lines.push(format!("{}{}", attr, m.decl.signature));
    }
    if m.decl.docs_inside {
      lines.extend(m.decl.docs.iter().take(6).map(|d| format!("    {d}")));
    }
    lines.join("\n")
  }

  fn render_decl(decl: &Declaration, opts: &OutlineOptions, indent: usize, out: &mut Vec<String>) {
    if !opts.include_fields && decl.is_field_like() {
      return;
    }
    if !opts.include_private && decl.visibility == "private" {
      return;
    }
    let prefix = "    ".repeat(indent);
    if opts.include_docs && !decl.docs_inside {
      for d in decl.docs.iter().take(opts.max_doc_lines) {
        out.push(format!("{prefix}{d}"));
      }
    }
    let attrs = if opts.include_attrs && !decl.attrs.is_empty() {
      format!("{} ", decl.attrs.join(" "))
    } else {
      String::new()
    };
    let suffix = if opts.include_line_numbers {
      decl.lines_suffix()
    } else {
      String::new()
    };
    if decl.kind == KIND_NAMESPACE {
      out.push(format!("{prefix}namespace {}", decl.name));
    } else {
      out.push(format!("{prefix}{attrs}{}{suffix}", decl.signature));
    }
    if opts.include_docs && decl.docs_inside {
      let inner = "    ".repeat(indent + 1);
      for d in decl.docs.iter().take(opts.max_doc_lines) {
        out.push(format!("{inner}{d}"));
      }
    }
    for child in &decl.children {
      Self::render_decl(child, opts, indent + 1, out);
    }
    if indent == 0 || decl.is_type() || decl.kind == KIND_NAMESPACE {
      out.push(String::new());
    }
  }

  fn digest_one(result: &ParseResult, opts: &DigestOptions, legend: &mut Legend) -> Vec<String> {
    let label = Core::size_label(Core::estimate_tokens(&result.source));
    let integrity = if result.error_count > 0 { " [broken]" } else { "" };
    let is_compact = opts.format == "compact";
    let file_name = result.path.file_name().map(|s| s.to_string_lossy()).unwrap_or_default();
    let mut lines = vec![Self::format_file_header(
      &format!("  {} {}{}", file_name, label, integrity),
      result,
      !is_compact,
    )];
    if result.error_count > 0 {
      lines.push(format!("  {}", Self::warning(result)));
    }
    if opts.show_imports && (!result.imports.is_empty() || result.conditional_imports_count > 0) {
      lines.push(format!(
        "    {}",
        Self::imports_line(&result.imports, result.conditional_imports_count),
      ));
    }
    if label == "[huge]" {
      legend.huge = true;
      return lines;
    }
    let decls = Core::filter_declarations(
      &result.declarations,
      opts.include_private,
      opts.include_fields,
      true,
      true,
    );
    if decls.is_empty() {
      if is_compact {
        return Vec::new();
      }
      if let Some(last) = lines.last_mut() {
        last.push_str("  # no declarations");
      }
      return lines;
    }
    for d in flatten_visible(&decls) {
      if result.language == "markdown"
        || result.language == "yaml"
        || result.language == "css"
        || result.language == "scss"
        || result.language == "html"
      {
        let suffix = if is_compact {
          String::new()
        } else {
          legend.line_range = true;
          d.lines_suffix()
        };
        lines.push(format!("    {}{}", d.signature, suffix));
        continue;
      }
      if d.is_type() {
        let bases = if d.bases.is_empty() {
          String::new()
        } else {
          legend.inheritance = true;
          format!(" : {}", d.bases.join(", "))
        };
        let suffix = if is_compact {
          String::new()
        } else {
          legend.line_range = true;
          d.lines_suffix()
        };
        lines.push(format!("    {} {}{}{}", d.native_kind_if_any(), d.name, bases, suffix,));
        let members = member_tokens(&d.children, opts, legend);
        if !members.is_empty() {
          lines.push(format!("      {}", members.join(", ")));
        }
      } else if d.is_callable() {
        legend.callable = true;
        let suffix = if is_compact {
          String::new()
        } else {
          legend.line_range = true;
          d.lines_suffix()
        };
        lines.push(format!("    {}(){}", d.name, suffix));
      } else if opts.include_fields && d.is_field_like() {
        legend.kind = true;
        lines.push(format!(
          "    {} [{}]{}",
          d.name,
          d.kind,
          if is_compact {
            String::new()
          } else {
            legend.line_range = true;
            d.lines_suffix()
          },
        ));
      } else {
        continue;
      }
    }
    lines
  }

  fn render_digest_names(results: &[ParseResult], opts: &DigestOptions, root: &Path) -> String {
    let mut grouped: BTreeMap<PathBuf, Vec<&ParseResult>> = BTreeMap::new();
    for r in results {
      grouped
        .entry(r.path.parent().unwrap_or_else(|| Path::new("")).to_path_buf())
        .or_default()
        .push(r);
    }
    let mut body = Vec::new();
    for (dir, files) in grouped {
      let mut dir_lines = Vec::new();
      for r in files {
        let label = Core::size_label(Core::estimate_tokens(&r.source));
        let decls = Core::filter_declarations(&r.declarations, opts.include_private, opts.include_fields, true, true);
        let names: Vec<String> = flatten_visible(&decls)
          .into_iter()
          .filter(|d| {
            d.is_type()
              || d.is_callable()
              || matches!(
                d.kind.as_str(),
                KIND_HEADING | KIND_YAML_KEY | KIND_RULE | KIND_AT_RULE | KIND_HTML_ELEMENT
              )
          })
          .map(|d| d.name.clone())
          .collect();
        if names.is_empty() && label != "[huge]" {
          continue;
        }
        let file_name = r.path.file_name().map(|s| s.to_string_lossy()).unwrap_or_default();
        let mut line = format!("  {} {}", file_name, label);
        if !names.is_empty() {
          line.push_str(&format!(": {}", names.join(", ")));
        }
        dir_lines.push(line);
        if opts.show_imports && (!r.imports.is_empty() || r.conditional_imports_count > 0) {
          dir_lines.push(format!(
            "    {}",
            Self::imports_line(&r.imports, r.conditional_imports_count),
          ));
        }
      }
      if dir_lines.is_empty() {
        continue;
      }
      body.push(format!("{}/", dir.strip_prefix(root).unwrap_or(&dir).to_string_lossy(),));
      body.extend(dir_lines);
      body.push(String::new());
    }
    if body.is_empty() {
      return "# note: all files hidden (no top-level symbols under current filters)\n".to_string();
    }
    format!("{}\n", body.join("\n").trim_end())
  }

  fn format_file_header(prefix: &str, result: &ParseResult, include_counters: bool) -> String {
    let mut parts = vec![
      format!("{} lines", result.line_count),
      format!("~{} tokens", Core::estimate_tokens(&result.source)),
    ];
    if include_counters {
      let c = Core::collect_counts(&result.declarations);
      match result.language.as_str() {
        "markdown" => {
          parts.extend((c.headings > 0).then(|| format!("{} headings", c.headings)));
          parts.extend((c.code_blocks > 0).then(|| format!("{} code blocks", c.code_blocks)));
        }
        "html" => {
          parts.extend((c.elements > 0).then(|| format!("{} elements", c.elements)));
        }
        "yaml" => {}
        _ => {
          parts.extend((c.types > 0).then(|| format!("{} types", c.types)));
          parts.extend((c.methods > 0).then(|| format!("{} methods", c.methods)));
          parts.extend((c.fields > 0).then(|| format!("{} fields", c.fields)));
        }
      }
    }
    format!("{} ({})", prefix, parts.join(", "))
  }

  fn warning(result: &ParseResult) -> String {
    format!(
      "# WARNING: {} parse error{} — output may be incomplete",
      result.error_count,
      if result.error_count == 1 { "" } else { "s" },
    )
  }

  pub fn imports_line(imports: &[String], conditional: usize) -> String {
    let suffix = if conditional > 0 {
      format!(
        " [+ {} conditional include{}]",
        conditional,
        if conditional == 1 { "" } else { "s" },
      )
    } else {
      String::new()
    };
    if imports.is_empty() {
      format!("imports:{suffix}")
    } else {
      format!("imports: {}{}", imports.join("; "), suffix)
    }
  }
}

trait NativeKind {
  fn native_kind_if_any(&self) -> &str;
}

impl NativeKind for Declaration {
  fn native_kind_if_any(&self) -> &str {
    if self.native_kind.is_empty() {
      &self.kind
    } else {
      &self.native_kind
    }
  }
}

fn flatten_visible(decls: &[Declaration]) -> Vec<&Declaration> {
  let mut out = Vec::new();
  for d in decls {
    out.push(d);
  }
  out
}

fn member_tokens(decls: &[Declaration], opts: &DigestOptions, legend: &mut Legend) -> Vec<String> {
  let mut out = Vec::new();
  for d in decls {
    if !opts.include_private && d.visibility == "private" {
      continue;
    }
    if d.is_callable() {
      legend.callable = true;
      out.push(format!("{}()", d.name));
    } else if opts.include_fields && d.is_field_like() {
      legend.kind = true;
      out.push(format!("{} [{}]", d.name, d.kind));
    } else {
      continue;
    }
    if out.len() >= opts.max_members_per_type {
      break;
    }
  }
  out
}

fn common_root(results: &[ParseResult]) -> PathBuf {
  let mut components: Vec<_> = results[0]
    .path
    .parent()
    .unwrap_or_else(|| Path::new(""))
    .components()
    .collect();
  for r in results.iter().skip(1) {
    let other: Vec<_> = r.path.parent().unwrap_or_else(|| Path::new("")).components().collect();
    let mut i = 0;
    while i < components.len() && i < other.len() && components[i] == other[i] {
      i += 1;
    }
    components.truncate(i);
  }
  let mut root = PathBuf::new();
  for component in components {
    root.push(component.as_os_str());
  }
  root
}

#[derive(Default)]
struct Legend {
  callable: bool,
  kind: bool,
  marker: bool,
  overloads: bool,
  deprecated: bool,
  line_range: bool,
  inheritance: bool,
  huge: bool,
}

impl Legend {
  fn render(&self) -> Option<String> {
    let mut entries = Vec::new();
    if self.callable {
      entries.push("name()=callable");
    }
    if self.kind {
      entries.push("name [kind]=non-callable");
    }
    if self.marker {
      entries.push("marker name()=method modifier (async/static/override/…)");
    }
    if self.overloads {
      entries.push("[N overloads]=N callables share name");
    }
    if self.deprecated {
      entries.push("[deprecated]=obsolete");
    }
    if self.line_range {
      entries.push("L<a>-<b>=line range");
    }
    if self.inheritance {
      entries.push(": Base, …=inheritance");
    }
    if self.huge {
      entries.push("[huge]=body omitted (use `ast-outline outline <path>`)");
    }
    if entries.is_empty() || (entries.len() == 1 && entries[0] == "L<a>-<b>=line range") {
      None
    } else {
      Some(format!("# legend: {}", entries.join(", ")))
    }
  }
}
