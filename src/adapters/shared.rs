use crate::core::*;

pub(super) type NoiseRegion = (usize, usize, String);
pub(super) type ImportRegion = (usize, usize);
pub(super) type ParseParts = (Vec<Declaration>, Vec<String>, Vec<NoiseRegion>, Vec<ImportRegion>);
pub(super) type IndentedDeclaration = (usize, Declaration);

pub(super) struct TreeParsed {
  pub(super) parts: ParseParts,
  pub(super) error_count: usize,
  pub(super) conditional_imports_count: usize,
}

pub(super) struct TreeParseContext<'a> {
  pub(super) text: &'a str,
  pub(super) line_starts: Vec<usize>,
}

impl<'a> TreeParseContext<'a> {
  pub(super) fn new(text: &'a str) -> Self {
    Self {
      text,
      line_starts: line_offsets(text.as_bytes()),
    }
  }

  pub(super) fn count_parse_errors(node: tree_sitter::Node<'_>) -> usize {
    let mut count = usize::from(node.is_error() || node.is_missing());
    for i in 0..node.child_count() {
      if let Some(child) = node.child(i) {
        count += Self::count_parse_errors(child);
      }
    }
    count
  }

  pub(super) fn named_children<'tree>(&self, node: tree_sitter::Node<'tree>) -> Vec<tree_sitter::Node<'tree>> {
    (0..node.named_child_count())
      .filter_map(|i| node.named_child(i))
      .collect()
  }

  pub(super) fn text_of(&self, node: tree_sitter::Node<'_>) -> &str {
    self.text.get(node.start_byte()..node.end_byte()).unwrap_or_default()
  }

  pub(super) fn field_text(&self, node: tree_sitter::Node<'_>, field: &str) -> Option<String> {
    node
      .child_by_field_name(field)
      .map(|child| clean_identifier(self.text_of(child)))
      .filter(|s| !s.is_empty())
  }

  pub(super) fn first_identifier_text(&self, node: tree_sitter::Node<'_>) -> Option<String> {
    self.named_children(node).into_iter().find_map(|child| {
      if child.kind().ends_with("identifier") {
        let name = clean_identifier(self.text_of(child));
        (!name.is_empty()).then_some(name)
      } else {
        None
      }
    })
  }

  pub(super) fn node_start_line(&self, node: tree_sitter::Node<'_>) -> usize {
    byte_to_line(&self.line_starts, node.start_byte())
  }

  pub(super) fn node_end_line(&self, node: tree_sitter::Node<'_>) -> usize {
    let end_byte = node
      .end_byte()
      .saturating_sub(usize::from(node.end_byte() > node.start_byte()));
    byte_to_line(&self.line_starts, end_byte)
  }

  pub(super) fn signature_header(&self, node: tree_sitter::Node<'_>) -> String {
    let mut header = String::new();
    for line in self.text_of(node).lines() {
      let trimmed = line.trim();
      if trimmed.is_empty()
        || trimmed.starts_with("#[")
        || trimmed.starts_with("#![")
        || trimmed.starts_with("///")
        || trimmed.starts_with("//!")
        || trimmed.starts_with('@')
      {
        continue;
      }
      if !header.is_empty() {
        header.push(' ');
      }
      header.push_str(trimmed);
      if trimmed.contains('{') || trimmed.ends_with(':') || trimmed.ends_with(';') {
        break;
      }
    }
    let before_body = header
      .split_once('{')
      .map(|(before, _)| before)
      .unwrap_or(&header)
      .trim_end_matches(';')
      .trim();
    before_body.to_string()
  }

  pub(super) fn declaration_from_node(
    &self,
    node: tree_sitter::Node<'_>,
    kind: &str,
    name: String,
    signature: String,
  ) -> Declaration {
    Declaration::new(
      kind,
      name,
      signature,
      self.node_start_line(node),
      self.node_end_line(node),
    )
    .with_range(node.start_byte(), node.end_byte())
  }
}

pub(super) fn select_tree_or_heuristic<F>(parsed: TreeParsed, heuristic: F) -> (ParseParts, usize, usize)
where
  F: FnOnce() -> ParseParts,
{
  let tree_has_declarations = has_useful_declarations(&parsed.parts.0);
  if parsed.error_count == 0 {
    if tree_has_declarations {
      (parsed.parts, parsed.error_count, parsed.conditional_imports_count)
    } else {
      (heuristic(), 0, 0)
    }
  } else {
    let fallback = heuristic();
    let fallback_has_declarations = has_useful_declarations(&fallback.0);
    let parts = match (tree_has_declarations, fallback_has_declarations) {
      (true, true) => merge_heuristic_parts(parsed.parts, fallback),
      (true, false) | (false, false) => parsed.parts,
      (false, true) => fallback,
    };
    let conditional_imports_count = if tree_has_declarations {
      parsed.conditional_imports_count
    } else {
      0
    };
    (parts, parsed.error_count, conditional_imports_count)
  }
}

fn merge_heuristic_parts(tree: ParseParts, fallback: ParseParts) -> ParseParts {
  let (mut declarations, mut imports, noise_regions, mut import_regions) = tree;
  let (fallback_declarations, fallback_imports, _, fallback_import_regions) = fallback;

  merge_declarations(&mut declarations, fallback_declarations);
  extend_unique(&mut imports, fallback_imports);
  extend_unique(&mut import_regions, fallback_import_regions);

  (declarations, imports, noise_regions, import_regions)
}

fn merge_declarations(declarations: &mut Vec<Declaration>, fallback: Vec<Declaration>) {
  for mut candidate in fallback {
    if let Some(existing) = declarations
      .iter_mut()
      .find(|declaration| same_declaration(declaration, &candidate))
    {
      merge_declarations(&mut existing.children, std::mem::take(&mut candidate.children));
    } else {
      declarations.push(candidate);
    }
  }
  declarations.sort_by_key(|declaration| (declaration.start_byte, declaration.start_line));
}

fn same_declaration(left: &Declaration, right: &Declaration) -> bool {
  let names_overlap = !left.name.is_empty()
    && !right.name.is_empty()
    && (left.name == right.name || left.signature.contains(&right.name) || right.signature.contains(&left.name));

  left.start_line == right.start_line && left.kind == right.kind && (names_overlap || left.signature == right.signature)
}

fn extend_unique<T: PartialEq>(items: &mut Vec<T>, candidates: Vec<T>) {
  for candidate in candidates {
    if !items.contains(&candidate) {
      items.push(candidate);
    }
  }
}

fn has_useful_declarations(declarations: &[Declaration]) -> bool {
  declarations
    .iter()
    .any(|declaration| !declaration.name.is_empty() || has_useful_declarations(&declaration.children))
}

pub(super) fn clean_identifier(text: &str) -> String {
  text
    .trim()
    .trim_start_matches("r#")
    .trim_matches(&['`', '\'', '"'][..])
    .to_string()
}

pub(super) fn clean_python_string(text: &str) -> String {
  text
    .trim()
    .trim_start_matches(&['r', 'R', 'u', 'U', 'b', 'B', 'f', 'F'][..])
    .trim_matches(&['"', '\''][..])
    .trim()
    .to_string()
}

pub(super) fn visibility_for_name(name: &str) -> &'static str {
  if name.starts_with('_') && !(name.starts_with("__") && name.ends_with("__")) {
    "private"
  } else {
    ""
  }
}

pub(super) fn nest_by_indent(mut flat: Vec<IndentedDeclaration>) -> Vec<Declaration> {
  fn attach(parent: &mut Declaration, indent: usize, rest: &mut Vec<IndentedDeclaration>) {
    let mut i = 0;
    while i < rest.len() {
      if rest[i].0 > indent {
        let (child_indent, mut child) = rest.remove(i);
        attach(&mut child, child_indent, rest);
        parent.children.push(child);
      } else {
        i += 1;
      }
    }
  }

  let mut roots = Vec::new();
  while !flat.is_empty() {
    let (indent, mut d) = flat.remove(0);
    attach(&mut d, indent, &mut flat);
    roots.push(d);
  }
  roots
}

pub(super) fn line_offsets(src: &[u8]) -> Vec<usize> {
  let mut out = vec![0];
  for (i, b) in src.iter().enumerate() {
    if *b == b'\n' {
      out.push(i + 1);
    }
  }
  out
}

pub(super) fn byte_to_line(offsets: &[usize], pos: usize) -> usize {
  match offsets.binary_search(&pos) {
    Ok(i) => i + 1,
    Err(i) => i,
  }
}

pub(super) fn find_matching_brace(text: &str, open: usize) -> Option<usize> {
  let bytes = text.as_bytes();
  if bytes.get(open) != Some(&b'{') {
    return None;
  }
  let mut depth = 0usize;
  for (i, b) in bytes.iter().enumerate().skip(open) {
    if *b == b'{' {
      depth += 1;
    }
    if *b == b'}' {
      depth = depth.saturating_sub(1);
      if depth == 0 {
        return Some(i + 1);
      }
    }
  }
  Some(text.len())
}
