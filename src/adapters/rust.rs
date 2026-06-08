use crate::core::*;
use regex::Regex;

use super::{
  ImportRegion, ParseParts, TreeParseContext, TreeParsed, brace, byte_to_line, clean_identifier,
  select_tree_or_heuristic,
};

#[derive(Clone, Copy, Eq, PartialEq)]
enum RustOwner {
  Module,
  Impl,
  Trait,
}

struct RustImplBlock {
  target: String,
  trait_name: Option<String>,
  children: Vec<Declaration>,
  end_line: usize,
  end_byte: usize,
}

pub(super) fn parse(text: &str) -> (ParseParts, usize, usize) {
  match TreeParseContext::parse_rust(text) {
    Ok(parsed) => select_tree_or_heuristic(parsed, || parse_heuristic(text)),
    Err(_) => (parse_heuristic(text), 0, 0),
  }
}

fn parse_heuristic(text: &str) -> ParseParts {
  let imports = text
    .lines()
    .filter(|l| l.trim_start().starts_with("use ") || l.trim_start().starts_with("mod "))
    .map(|l| l.trim().trim_end_matches(';').to_string())
    .collect();
  let re = Regex::new(
		r"(?m)^\s*(?P<vis>pub(?:\([^)]*\))?\s+)?(?P<kw>struct|enum|trait|impl|fn|async\s+fn|const\s+fn)\s+(?P<name>[A-Za-z_][\w]*)",
	)
	.unwrap();
  let decls = brace::named_capture_decls(text, &re);
  (decls, imports, Vec::new(), Vec::new())
}

impl<'a> TreeParseContext<'a> {
  fn parse_rust(text: &'a str) -> Result<TreeParsed, String> {
    let mut parser = tree_sitter::Parser::new();
    let language: tree_sitter::Language = tree_sitter_rust::LANGUAGE.into();
    parser.set_language(&language).map_err(|e| e.to_string())?;
    let tree = parser
      .parse(text, None)
      .ok_or_else(|| "tree-sitter rust parse failed".to_string())?;
    let root = tree.root_node();
    let ctx = Self::new(text);
    let error_count = Self::count_parse_errors(root);
    let mut imports = Vec::new();
    let mut import_regions = Vec::new();
    ctx.collect_rust_imports(root, &mut imports, &mut import_regions);
    let declarations = ctx.rust_declarations_in_container(root, RustOwner::Module);
    Ok(TreeParsed {
      parts: (declarations, imports, Vec::new(), import_regions),
      error_count,
      conditional_imports_count: 0,
    })
  }

  fn collect_rust_imports(
    &self,
    node: tree_sitter::Node<'_>,
    imports: &mut Vec<String>,
    import_regions: &mut Vec<ImportRegion>,
  ) {
    let is_bodyless_mod = node.kind() == "mod_item" && self.rust_declaration_body(node).is_none();
    if matches!(node.kind(), "use_declaration" | "extern_crate_declaration") || is_bodyless_mod {
      imports.push(self.text_of(node).trim().trim_end_matches(';').to_string());
      import_regions.push((node.start_byte(), node.end_byte()));
    }
    for child in self.named_children(node) {
      self.collect_rust_imports(child, imports, import_regions);
    }
  }

  fn rust_declarations_in_container(&self, container: tree_sitter::Node<'_>, owner: RustOwner) -> Vec<Declaration> {
    let mut declarations = Vec::new();
    let mut impl_blocks = Vec::new();
    for child in self.named_children(container) {
      match child.kind() {
        "function_item" | "function_signature_item" => {
          if let Some(declaration) = self.rust_function_declaration(child, owner) {
            declarations.push(declaration);
          }
        }
        "struct_item" => {
          if let Some(declaration) = self.rust_struct_declaration(child) {
            declarations.push(declaration);
          }
        }
        "enum_item" => {
          if let Some(mut declaration) = self.rust_named_item(child, KIND_ENUM) {
            declaration.children = self.rust_enum_variants(child);
            declarations.push(declaration);
          }
        }
        "trait_item" => {
          if let Some(mut declaration) = self.rust_named_item(child, KIND_INTERFACE) {
            declaration.native_kind = "trait".to_string();
            declaration.visibility = self.rust_visibility_from_signature(&declaration.signature).to_string();
            if let Some(body) = self.rust_declaration_body(child) {
              declaration.children = self.rust_declarations_in_container(body, RustOwner::Trait);
            }
            declarations.push(declaration);
          }
        }
        "impl_item" if owner == RustOwner::Module => {
          if let Some(impl_block) = self.rust_impl_block(child) {
            impl_blocks.push(impl_block);
          } else {
            declarations.push(self.rust_impl_declaration(child));
          }
        }
        "impl_item" => {
          declarations.push(self.rust_impl_declaration(child));
        }
        "mod_item" if self.rust_declaration_body(child).is_some() => {
          if let Some(mut declaration) = self.rust_named_item(child, KIND_NAMESPACE) {
            if let Some(body) = self.rust_declaration_body(child) {
              declaration.children = self.rust_declarations_in_container(body, RustOwner::Module);
            }
            declarations.push(declaration);
          }
        }
        "const_item" | "static_item" | "type_item" => {
          if let Some(declaration) = self.rust_named_item(child, KIND_FIELD) {
            declarations.push(declaration);
          }
        }
        "declaration_list" => {
          declarations.extend(self.rust_declarations_in_container(child, owner));
        }
        _ => {}
      }
    }
    self.attach_rust_impl_blocks(&mut declarations, impl_blocks);
    declarations
  }

  fn rust_named_item(&self, node: tree_sitter::Node<'_>, kind: &str) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let mut declaration = self.declaration_from_node(node, kind, name, self.signature_header(node));
    self.attach_rust_metadata(&mut declaration, node);
    Some(declaration)
  }

  fn rust_struct_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
    let mut declaration = self.rust_named_item(node, KIND_STRUCT)?;
    if let Some(body) = node.child_by_field_name("body") {
      declaration.children = self.rust_struct_fields(body);
    }
    Some(declaration)
  }

  fn rust_function_declaration(&self, node: tree_sitter::Node<'_>, owner: RustOwner) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let kind = match owner {
      RustOwner::Impl | RustOwner::Trait => KIND_METHOD,
      RustOwner::Module => KIND_FUNCTION,
    };
    let mut declaration = self.declaration_from_node(node, kind, name, self.signature_header(node));
    self.attach_rust_metadata(&mut declaration, node);
    if owner == RustOwner::Trait {
      declaration.visibility = "public".to_string();
    }
    Some(declaration)
  }

  fn rust_impl_declaration(&self, node: tree_sitter::Node<'_>) -> Declaration {
    let type_name = node
      .child_by_field_name("type")
      .map(|child| self.text_of(child).trim().to_string())
      .filter(|s| !s.is_empty())
      .unwrap_or_else(|| {
        self
          .signature_header(node)
          .trim_start_matches("impl")
          .trim()
          .to_string()
      });
    let name = if type_name.starts_with("impl") {
      type_name
    } else {
      format!("impl {type_name}")
    };
    let mut declaration = self.declaration_from_node(node, KIND_NAMESPACE, name, self.signature_header(node));
    self.attach_rust_metadata(&mut declaration, node);
    if let Some(body) = self.rust_declaration_body(node) {
      declaration.children = self.rust_declarations_in_container(body, RustOwner::Impl);
    }
    declaration
  }

  fn rust_impl_block(&self, node: tree_sitter::Node<'_>) -> Option<RustImplBlock> {
    let type_node = node.child_by_field_name("type")?;
    let target = self.rust_bare_type_name(type_node)?;
    let trait_name = node
      .child_by_field_name("trait")
      .and_then(|trait_node| {
        self
          .rust_bare_type_name(trait_node)
          .or_else(|| Some(self.text_of(trait_node).trim().to_string()))
      })
      .filter(|name| !name.is_empty());
    let children = self
      .rust_declaration_body(node)
      .map(|body| self.rust_declarations_in_container(body, RustOwner::Impl))
      .unwrap_or_default();
    Some(RustImplBlock {
      target,
      trait_name,
      children,
      end_line: self.node_end_line(node),
      end_byte: node.end_byte(),
    })
  }

  fn attach_rust_impl_blocks(&self, declarations: &mut Vec<Declaration>, impl_blocks: Vec<RustImplBlock>) {
    for mut impl_block in impl_blocks {
      if let Some(target) = declarations
        .iter_mut()
        .find(|declaration| declaration.is_type() && declaration.name == impl_block.target)
      {
        if let Some(trait_name) = impl_block.trait_name.take() {
          if !target.bases.contains(&trait_name) {
            target.bases.push(trait_name);
          }
        }
        target.children.append(&mut impl_block.children);
        target.end_line = target.end_line.max(impl_block.end_line);
        target.end_byte = target.end_byte.max(impl_block.end_byte);
      } else {
        declarations.append(&mut impl_block.children);
      }
    }
  }

  fn rust_bare_type_name(&self, node: tree_sitter::Node<'_>) -> Option<String> {
    if node.kind().ends_with("identifier") {
      let name = clean_identifier(self.text_of(node));
      return (!name.is_empty()).then_some(name);
    }
    for child in self.named_children(node) {
      if let Some(name) = self.rust_bare_type_name(child) {
        return Some(name);
      }
    }
    None
  }

  fn rust_declaration_body<'tree>(&self, node: tree_sitter::Node<'tree>) -> Option<tree_sitter::Node<'tree>> {
    node.child_by_field_name("body").or_else(|| {
      self
        .named_children(node)
        .into_iter()
        .find(|child| child.kind() == "declaration_list")
    })
  }

  fn rust_struct_fields(&self, body: tree_sitter::Node<'_>) -> Vec<Declaration> {
    match body.kind() {
      "field_declaration_list" => self.rust_named_struct_fields(body),
      "ordered_field_declaration_list" => self.rust_tuple_struct_fields(body),
      _ => Vec::new(),
    }
  }

  fn rust_named_struct_fields(&self, body: tree_sitter::Node<'_>) -> Vec<Declaration> {
    self
      .named_children(body)
      .into_iter()
      .filter(|child| child.kind() == "field_declaration")
      .filter_map(|field| self.rust_field_declaration(field))
      .collect()
  }

  fn rust_field_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let signature = self.rust_field_signature(node);
    let mut declaration = self.declaration_from_node(node, KIND_FIELD, name, signature);
    self.attach_rust_metadata(&mut declaration, node);
    Some(declaration)
  }

  fn rust_tuple_struct_fields(&self, body: tree_sitter::Node<'_>) -> Vec<Declaration> {
    let mut fields = Vec::new();
    let mut pending_visibility = "private".to_string();
    let mut pending_attrs = Vec::new();
    for child in self.named_children(body) {
      match child.kind() {
        "visibility_modifier" => {
          let text = self.text_of(child).trim();
          pending_visibility = if text == "pub" { "public" } else { "private" }.to_string();
        }
        "attribute_item" => {
          pending_attrs.push(self.collapsed_text(child));
        }
        _ => {
          let mut signature = self.collapsed_text(child).trim_end_matches(',').to_string();
          if pending_visibility == "public" && !signature.starts_with("pub ") {
            signature = format!("pub {signature}");
          }
          let mut declaration = self.declaration_from_node(child, KIND_FIELD, fields.len().to_string(), signature);
          declaration.visibility = pending_visibility.clone();
          declaration.attrs = std::mem::take(&mut pending_attrs);
          fields.push(declaration);
          pending_visibility = "private".to_string();
        }
      }
    }
    fields
  }

  fn rust_field_signature(&self, node: tree_sitter::Node<'_>) -> String {
    self.collapsed_text(node).trim_end_matches(',').trim().to_string()
  }

  fn collapsed_text(&self, node: tree_sitter::Node<'_>) -> String {
    self.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
  }

  fn rust_enum_variants(&self, node: tree_sitter::Node<'_>) -> Vec<Declaration> {
    let mut variants = Vec::new();
    self.collect_rust_enum_variants(node, &mut variants);
    variants
  }

  fn collect_rust_enum_variants(&self, node: tree_sitter::Node<'_>, variants: &mut Vec<Declaration>) {
    if node.kind() == "enum_variant" {
      if let Some(name) = self
        .field_text(node, "name")
        .or_else(|| self.first_identifier_text(node))
      {
        variants.push(self.declaration_from_node(node, KIND_ENUM_MEMBER, name, self.rust_field_signature(node)));
      }
      return;
    }
    for child in self.named_children(node) {
      self.collect_rust_enum_variants(child, variants);
    }
  }

  fn attach_rust_metadata(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>) {
    let signature = self.signature_header(node);
    declaration.visibility = self.rust_visibility_from_signature(&signature).to_string();
    let (leading_lines, doc_start_byte) = self.rust_leading_metadata(node.start_byte());
    if let Some(doc_start_byte) = doc_start_byte {
      declaration.doc_start_byte = doc_start_byte;
    }
    for line in leading_lines {
      self.push_rust_metadata_line(declaration, &line);
    }
    for line in self.text_of(node).lines() {
      let trimmed = line.trim();
      if trimmed.is_empty() {
        continue;
      }
      if self.push_rust_metadata_line(declaration, trimmed) {
        continue;
      }
      break;
    }
  }

  fn rust_visibility_from_signature(&self, signature: &str) -> &'static str {
    let trimmed = signature.trim_start();
    if trimmed == "pub" || trimmed.starts_with("pub ") || trimmed.starts_with("pub(") {
      "public"
    } else {
      "private"
    }
  }

  fn rust_leading_metadata(&self, start_byte: usize) -> (Vec<String>, Option<usize>) {
    let start_line = byte_to_line(&self.line_starts, start_byte);
    let mut line_no = start_line.saturating_sub(1);
    let mut lines = Vec::new();
    let mut doc_start_byte = None;
    while line_no > 0 {
      let line_start = self.line_starts[line_no - 1];
      let line_end = self
        .line_starts
        .get(line_no)
        .copied()
        .unwrap_or(start_byte)
        .min(start_byte);
      let line = self.text.get(line_start..line_end).unwrap_or_default();
      let trimmed = line.trim();
      if trimmed.starts_with("#[") || trimmed.starts_with("///") || trimmed.starts_with("//!") {
        if trimmed.starts_with("///") || trimmed.starts_with("//!") {
          doc_start_byte = Some(line_start);
        }
        lines.push(trimmed.to_string());
        line_no -= 1;
        continue;
      }
      break;
    }
    lines.reverse();
    (lines, doc_start_byte)
  }

  fn push_rust_metadata_line(&self, declaration: &mut Declaration, line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with("#[") || trimmed.starts_with("#![") {
      let attr = trimmed.to_string();
      if !declaration.attrs.contains(&attr) {
        declaration.attrs.push(attr);
      }
      true
    } else if trimmed.starts_with("///") || trimmed.starts_with("//!") {
      let doc = trimmed.to_string();
      if !declaration.docs.contains(&doc) {
        declaration.docs.push(doc);
      }
      true
    } else {
      false
    }
  }
}
