use crate::core::*;
use regex::Regex;

use super::{
  ImportRegion, IndentedDeclaration, NoiseRegion, ParseParts, TreeParseContext, TreeParsed, clean_identifier,
  clean_python_string, line_offsets, nest_by_indent, select_tree_or_heuristic, visibility_for_name,
};

#[derive(Clone, Copy)]
enum PythonOwner {
  Module,
  Class,
}

pub(super) fn parse(text: &str) -> (ParseParts, usize, usize) {
  match TreeParseContext::parse_python(text) {
    Ok(parsed) => select_tree_or_heuristic(parsed, || parse_heuristic(text)),
    Err(_) => (parse_heuristic(text), 0, 0),
  }
}

fn parse_heuristic(text: &str) -> ParseParts {
  let def_re = Regex::new(
		r"^(?P<indent>\s*)(?P<async>async\s+)?def\s+(?P<name>[A-Za-z_][\w]*)\s*\((?P<args>[^)]*)\)(?P<ret>\s*->\s*[^:]+)?\s*:",
	)
	.unwrap();
  let class_re = Regex::new(r"^(?P<indent>\s*)class\s+(?P<name>[A-Za-z_][\w]*)(?P<bases>\([^:]*\))?\s*:").unwrap();
  let field_re = Regex::new(r"^(?P<indent>\s*)(?P<name>[A-Za-z_][\w]*)\s*(:\s*[^=]+)?=").unwrap();
  let mut imports = Vec::new();
  let mut import_regions = Vec::new();
  let mut flat: Vec<IndentedDeclaration> = Vec::new();
  let line_starts = line_offsets(text.as_bytes());
  let lines: Vec<&str> = text.lines().collect();
  for (i, line) in lines.iter().enumerate() {
    let line_no = i + 1;
    let trimmed = line.trim();
    if trimmed.starts_with("import ") || trimmed.starts_with("from ") {
      imports.push(trimmed.to_string());
      import_regions.push((line_starts[i], line_starts.get(i + 1).copied().unwrap_or(text.len())));
    }
    if trimmed.starts_with('@') {
      continue;
    }
    if let Some(c) = class_re.captures(line) {
      let indent = c["indent"].len();
      let name = c["name"].to_string();
      let end = python_block_end(&lines, i, indent);
      let start_byte = line_starts[i];
      let end_byte = line_starts.get(end).copied().unwrap_or(text.len());
      let mut d = Declaration::new(KIND_CLASS, &name, trimmed, line_no, end).with_range(start_byte, end_byte);
      d.visibility = visibility_for_name(&name).to_string();
      if let Some(b) = c.name("bases") {
        d.bases = b
          .as_str()
          .trim_matches(&['(', ')'][..])
          .split(',')
          .map(|s| s.trim().to_string())
          .filter(|s| !s.is_empty())
          .collect();
      }
      attach_python_doc(&mut d, &lines, i + 1);
      flat.push((indent, d));
    } else if let Some(c) = def_re.captures(line) {
      let indent = c["indent"].len();
      let name = c["name"].to_string();
      let end = python_block_end(&lines, i, indent);
      let start_byte = line_starts[i];
      let end_byte = line_starts.get(end).copied().unwrap_or(text.len());
      let args = c.name("args").map(|m| m.as_str()).unwrap_or("");
      let ret = c.name("ret").map(|m| m.as_str()).unwrap_or("");
      let prefix = c.name("async").map(|m| m.as_str()).unwrap_or("");
      let sig = format!("{}def {}({}){}", prefix, name, args, ret);
      let kind = if name == "__init__" {
        KIND_CTOR
      } else if indent > 0 {
        KIND_METHOD
      } else {
        KIND_FUNCTION
      };
      let mut d = Declaration::new(kind, &name, sig, line_no, end).with_range(start_byte, end_byte);
      d.visibility = visibility_for_name(&name).to_string();
      attach_python_doc(&mut d, &lines, i + 1);
      flat.push((indent, d));
    } else if let Some(c) = field_re.captures(line) {
      let indent = c["indent"].len();
      let name = c["name"].to_string();
      if !["if", "while", "for", "return"].contains(&name.as_str()) {
        let mut d = Declaration::new(KIND_FIELD, &name, trimmed, line_no, line_no)
          .with_range(line_starts[i], line_starts.get(i + 1).copied().unwrap_or(text.len()));
        d.visibility = visibility_for_name(&name).to_string();
        flat.push((indent, d));
      }
    }
  }
  (nest_by_indent(flat), imports, Vec::new(), import_regions)
}

fn attach_python_doc(d: &mut Declaration, lines: &[&str], body_start: usize) {
  if let Some(line) = lines.get(body_start) {
    let t = line.trim();
    if t.starts_with("\"\"\"") || t.starts_with("'''") {
      d.docs_inside = true;
      d.docs.push(format!(
        "<docstring: {}>",
        t.trim_matches('"').trim_matches('\'').trim(),
      ));
    }
  }
}

fn python_block_end(lines: &[&str], start_idx: usize, indent: usize) -> usize {
  let mut end = start_idx + 1;
  for (i, line) in lines.iter().enumerate().skip(start_idx + 1) {
    if line.trim().is_empty() {
      continue;
    }
    let cur = line.chars().take_while(|c| c.is_whitespace()).count();
    if cur <= indent {
      break;
    }
    end = i + 1;
  }
  end
}

impl<'a> TreeParseContext<'a> {
  fn parse_python(text: &'a str) -> Result<TreeParsed, String> {
    let mut parser = tree_sitter::Parser::new();
    let language: tree_sitter::Language = tree_sitter_python::LANGUAGE.into();
    parser.set_language(&language).map_err(|e| e.to_string())?;
    let tree = parser
      .parse(text, None)
      .ok_or_else(|| "tree-sitter python parse failed".to_string())?;
    let root = tree.root_node();
    let ctx = Self::new(text);
    let error_count = Self::count_parse_errors(root);
    let mut imports = Vec::new();
    let mut import_regions = Vec::new();
    ctx.collect_python_imports(root, &mut imports, &mut import_regions);
    let noise_regions = ctx.collect_python_noise(root);
    let declarations = ctx.python_declarations_in_container(root, PythonOwner::Module);
    Ok(TreeParsed {
      parts: (declarations, imports, noise_regions, import_regions),
      error_count,
      conditional_imports_count: 0,
    })
  }

  fn collect_python_imports(
    &self,
    node: tree_sitter::Node<'_>,
    imports: &mut Vec<String>,
    import_regions: &mut Vec<ImportRegion>,
  ) {
    if matches!(node.kind(), "import_statement" | "import_from_statement") {
      imports.push(self.text_of(node).trim().to_string());
      import_regions.push((node.start_byte(), node.end_byte()));
    }
    for child in self.named_children(node) {
      self.collect_python_imports(child, imports, import_regions);
    }
  }

  fn collect_python_noise(&self, root: tree_sitter::Node<'_>) -> Vec<NoiseRegion> {
    let mut regions = Vec::new();
    self.collect_python_noise_into(root, &mut regions);
    regions
  }

  fn collect_python_noise_into(&self, node: tree_sitter::Node<'_>, regions: &mut Vec<NoiseRegion>) {
    if matches!(node.kind(), "comment" | "string") {
      regions.push((node.start_byte(), node.end_byte(), node.kind().to_string()));
    }
    for child in self.named_children(node) {
      self.collect_python_noise_into(child, regions);
    }
  }

  fn python_declarations_in_container(&self, container: tree_sitter::Node<'_>, owner: PythonOwner) -> Vec<Declaration> {
    let mut declarations = Vec::new();
    for child in self.named_children(container) {
      if let Some(declaration) = self.python_declaration_from_node(child, owner) {
        declarations.push(declaration);
      } else if matches!(owner, PythonOwner::Class)
        && let Some(field) = self.python_field_declaration(child)
      {
        declarations.push(field);
      }
    }
    declarations
  }

  fn python_declaration_from_node(&self, node: tree_sitter::Node<'_>, owner: PythonOwner) -> Option<Declaration> {
    let (target, range_node, attrs) = if node.kind() == "decorated_definition" {
      let attrs = self
        .named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "decorator")
        .map(|child| self.text_of(child).trim().to_string())
        .collect::<Vec<_>>();
      let target = self.named_children(node).into_iter().find(|child| {
        matches!(
          child.kind(),
          "class_definition" | "function_definition" | "async_function_definition"
        )
      })?;
      (target, node, attrs)
    } else {
      (node, node, Vec::new())
    };

    match target.kind() {
      "class_definition" => self.python_class_declaration(target, range_node, attrs),
      "function_definition" | "async_function_definition" => {
        self.python_function_declaration(target, range_node, owner, attrs)
      }
      _ => None,
    }
  }

  fn python_class_declaration(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
    attrs: Vec<String>,
  ) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let mut declaration = self.declaration_from_node(range_node, KIND_CLASS, name.clone(), self.signature_header(node));
    declaration.attrs = attrs;
    declaration.visibility = visibility_for_name(&name).to_string();
    declaration.bases = self.python_bases(node);
    self.attach_python_docstring(&mut declaration, node);
    if let Some(body) = node.child_by_field_name("body") {
      declaration.children = self.python_declarations_in_container(body, PythonOwner::Class);
    }
    Some(declaration)
  }

  fn python_function_declaration(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
    owner: PythonOwner,
    attrs: Vec<String>,
  ) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let kind = match (owner, name.as_str()) {
      (PythonOwner::Class, "__init__") => KIND_CTOR,
      (PythonOwner::Class, _) => KIND_METHOD,
      (PythonOwner::Module, _) => KIND_FUNCTION,
    };
    let mut declaration = self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(node));
    declaration.attrs = attrs;
    declaration.visibility = visibility_for_name(&name).to_string();
    self.attach_python_docstring(&mut declaration, node);
    Some(declaration)
  }

  fn python_field_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
    let assignment = self.python_assignment_node(node)?;
    let left = assignment
      .child_by_field_name("left")
      .or_else(|| self.named_children(assignment).into_iter().next())?;
    let name = clean_identifier(self.text_of(left).split('.').next_back().unwrap_or_default());
    if name.is_empty() {
      return None;
    }
    let mut declaration =
      self.declaration_from_node(assignment, KIND_FIELD, name.clone(), self.signature_header(assignment));
    declaration.visibility = visibility_for_name(&name).to_string();
    Some(declaration)
  }

  fn python_assignment_node<'tree>(&self, node: tree_sitter::Node<'tree>) -> Option<tree_sitter::Node<'tree>> {
    if matches!(node.kind(), "assignment" | "annotated_assignment") {
      return Some(node);
    }
    self
      .named_children(node)
      .into_iter()
      .find(|child| matches!(child.kind(), "assignment" | "annotated_assignment"))
  }

  fn python_bases(&self, node: tree_sitter::Node<'_>) -> Vec<String> {
    node
      .child_by_field_name("superclasses")
      .or_else(|| {
        self
          .named_children(node)
          .into_iter()
          .find(|child| child.kind() == "argument_list")
      })
      .map(|child| {
        self
          .text_of(child)
          .trim_matches(&['(', ')'][..])
          .split(',')
          .map(|base| base.trim().to_string())
          .filter(|base| !base.is_empty())
          .collect()
      })
      .unwrap_or_default()
  }

  fn attach_python_docstring(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>) {
    let Some(body) = node.child_by_field_name("body") else {
      return;
    };
    for child in self.named_children(body) {
      if child.kind() == "comment" {
        continue;
      }
      if let Some(doc) = self.python_docstring_literal(child) {
        declaration.docs_inside = true;
        declaration.docs.push(format!("<docstring: {doc}>"));
      }
      break;
    }
  }

  fn python_docstring_literal(&self, node: tree_sitter::Node<'_>) -> Option<String> {
    if node.kind() != "expression_statement" {
      return None;
    }
    self
      .named_children(node)
      .into_iter()
      .next()
      .filter(|child| child.kind() == "string")
      .map(|child| clean_python_string(self.text_of(child)))
  }
}
