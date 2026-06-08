use std::path::Path;

use crate::core::*;

use super::{
  ImportRegion, ParseParts, TreeParseContext, TreeParsed, brace, clean_identifier, select_tree_or_heuristic,
  visibility_for_name,
};

#[derive(Clone, Copy)]
enum TypeScriptOwner {
  Module,
  Class,
  Interface,
  Enum,
}

pub(super) fn parse(path: &Path, text: &str) -> (ParseParts, usize, usize) {
  match TreeParseContext::parse_typescript(path, text) {
    Ok(parsed) => select_tree_or_heuristic(parsed, || brace::parse(text)),
    Err(_) => (brace::parse(text), 0, 0),
  }
}

impl<'a> TreeParseContext<'a> {
  fn parse_typescript(path: &Path, text: &'a str) -> Result<TreeParsed, String> {
    let mut parser = tree_sitter::Parser::new();
    let is_tsx = path
      .extension()
      .and_then(|extension| extension.to_str())
      .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "tsx" | "jsx"));
    let language: tree_sitter::Language = if is_tsx {
      tree_sitter_typescript::LANGUAGE_TSX.into()
    } else {
      tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    };
    parser.set_language(&language).map_err(|e| e.to_string())?;
    let tree = parser
      .parse(text, None)
      .ok_or_else(|| "tree-sitter typescript parse failed".to_string())?;
    let root = tree.root_node();
    let ctx = Self::new(text);
    let error_count = Self::count_parse_errors(root);
    let mut imports = Vec::new();
    let mut import_regions = Vec::new();
    ctx.collect_typescript_imports(root, &mut imports, &mut import_regions);
    let declarations = ctx.typescript_declarations_in_container(root, TypeScriptOwner::Module);
    Ok(TreeParsed {
      parts: (declarations, imports, Vec::new(), import_regions),
      error_count,
      conditional_imports_count: ctx.count_typescript_dynamic_imports(root),
    })
  }

  fn collect_typescript_imports(
    &self,
    root: tree_sitter::Node<'_>,
    imports: &mut Vec<String>,
    import_regions: &mut Vec<ImportRegion>,
  ) {
    for child in self.named_children(root) {
      if child.kind() == "import_statement" {
        imports.push(self.normalized_statement_text(child));
        import_regions.push((child.start_byte(), child.end_byte()));
      }
    }
  }

  fn normalized_statement_text(&self, node: tree_sitter::Node<'_>) -> String {
    let mut normalized = String::new();
    for part in self.text_of(node).trim().trim_end_matches(';').split_whitespace() {
      if !normalized.is_empty() {
        normalized.push(' ');
      }
      normalized.push_str(part);
    }
    normalized
  }

  fn count_typescript_dynamic_imports(&self, root: tree_sitter::Node<'_>) -> usize {
    self.count_typescript_dynamic_imports_in_scope(root, false)
  }

  fn count_typescript_dynamic_imports_in_scope(&self, node: tree_sitter::Node<'_>, in_scope: bool) -> usize {
    if node.kind() == "import_statement" {
      return 0;
    }
    let scoped = in_scope || self.is_typescript_conditional_import_scope(node);
    let is_dynamic_import = node.kind() == "call_expression"
      && self.text_of(node).trim_start().starts_with("import")
      && self.text_of(node).contains('(');
    let mut count = usize::from(scoped && is_dynamic_import);
    for child in self.named_children(node) {
      count += self.count_typescript_dynamic_imports_in_scope(child, scoped);
    }
    count
  }

  fn is_typescript_conditional_import_scope(&self, node: tree_sitter::Node<'_>) -> bool {
    matches!(
      node.kind(),
      "function_declaration"
        | "function"
        | "function_expression"
        | "arrow_function"
        | "generator_function"
        | "method_definition"
        | "class_declaration"
        | "abstract_class_declaration"
        | "if_statement"
        | "for_statement"
        | "for_in_statement"
        | "while_statement"
        | "do_statement"
        | "switch_statement"
        | "try_statement"
        | "catch_clause"
    )
  }

  fn typescript_declarations_in_container(
    &self,
    container: tree_sitter::Node<'_>,
    owner: TypeScriptOwner,
  ) -> Vec<Declaration> {
    let mut declarations = Vec::new();
    for child in self.named_children(container) {
      match child.kind() {
        "export_statement" => {
          if let Some(declaration) = self.typescript_export_declaration(child, owner) {
            declarations.push(declaration);
          }
        }
        "class_declaration" | "abstract_class_declaration" => {
          if let Some(declaration) = self.typescript_class_declaration(child, child) {
            declarations.push(declaration);
          }
        }
        "interface_declaration" => {
          if let Some(declaration) = self.typescript_interface_declaration(child, child) {
            declarations.push(declaration);
          }
        }
        "enum_declaration" => {
          if let Some(declaration) = self.typescript_enum_declaration(child, child) {
            declarations.push(declaration);
          }
        }
        "type_alias_declaration" => {
          if let Some(declaration) = self.typescript_named_declaration(child, child, KIND_FIELD) {
            declarations.push(declaration);
          }
        }
        "function_declaration" | "generator_function_declaration" => {
          if let Some(declaration) = self.typescript_function_declaration(child, child, owner) {
            declarations.push(declaration);
          }
        }
        "lexical_declaration" | "variable_declaration" => {
          declarations.extend(self.typescript_variable_declarations(child, owner));
        }
        "expression_statement" => {
          if let Some(declaration) = self.typescript_structural_block(child, child) {
            declarations.push(declaration);
          }
        }
        "method_definition" | "abstract_method_signature" | "method_signature" => {
          if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface)
            && let Some(declaration) = self.typescript_method_declaration(child, owner)
          {
            declarations.push(declaration);
          }
        }
        "public_field_definition" | "field_definition" | "property_signature" => {
          if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface)
            && let Some(declaration) = self.typescript_field_declaration(child)
          {
            declarations.push(declaration);
          }
        }
        "enum_assignment" | "property_identifier" | "identifier" | "string" => {
          if matches!(owner, TypeScriptOwner::Enum)
            && let Some(declaration) = self.typescript_enum_member_declaration(child)
          {
            declarations.push(declaration);
          }
        }
        _ => {}
      }
    }
    declarations
  }

  fn typescript_export_declaration(&self, node: tree_sitter::Node<'_>, owner: TypeScriptOwner) -> Option<Declaration> {
    for child in self.named_children(node) {
      match child.kind() {
        "class_declaration" | "abstract_class_declaration" => {
          return self.typescript_class_declaration(child, node);
        }
        "interface_declaration" => {
          return self.typescript_interface_declaration(child, node);
        }
        "enum_declaration" => return self.typescript_enum_declaration(child, node),
        "type_alias_declaration" => {
          return self.typescript_named_declaration(child, node, KIND_FIELD);
        }
        "function_declaration" | "generator_function_declaration" => {
          return self.typescript_function_declaration(child, node, owner);
        }
        "lexical_declaration" | "variable_declaration" => {
          return self.typescript_variable_declarations(child, owner).into_iter().next();
        }
        _ => {}
      }
    }
    None
  }

  fn typescript_class_declaration(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
  ) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let mut declaration =
      self.declaration_from_node(range_node, KIND_CLASS, name.clone(), self.signature_header(range_node));
    self.attach_typescript_metadata(&mut declaration, range_node, &name);
    declaration.bases = self.typescript_bases(node);
    if let Some(body) = self.typescript_declaration_body(node) {
      declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Class);
    }
    Some(declaration)
  }

  fn typescript_interface_declaration(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
  ) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let mut declaration = self.declaration_from_node(
      range_node,
      KIND_INTERFACE,
      name.clone(),
      self.signature_header(range_node),
    );
    self.attach_typescript_metadata(&mut declaration, range_node, &name);
    declaration.bases = self.typescript_bases(node);
    if let Some(body) = self.typescript_declaration_body(node) {
      declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Interface);
    }
    Some(declaration)
  }

  fn typescript_enum_declaration(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
  ) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let mut declaration =
      self.declaration_from_node(range_node, KIND_ENUM, name.clone(), self.signature_header(range_node));
    self.attach_typescript_metadata(&mut declaration, range_node, &name);
    if let Some(body) = self.typescript_declaration_body(node) {
      declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Enum);
    }
    Some(declaration)
  }

  fn typescript_named_declaration(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
    kind: &str,
  ) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let mut declaration = self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(range_node));
    self.attach_typescript_metadata(&mut declaration, range_node, &name);
    Some(declaration)
  }

  fn typescript_function_declaration(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
    owner: TypeScriptOwner,
  ) -> Option<Declaration> {
    let name = self
      .field_text(node, "name")
      .or_else(|| self.first_identifier_text(node))?;
    let kind = if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface) {
      KIND_METHOD
    } else {
      KIND_FUNCTION
    };
    let mut declaration = self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(range_node));
    self.attach_typescript_metadata(&mut declaration, range_node, &name);
    Some(declaration)
  }

  fn typescript_method_declaration(&self, node: tree_sitter::Node<'_>, owner: TypeScriptOwner) -> Option<Declaration> {
    let name_node = node.child_by_field_name("name").or_else(|| {
      self
        .named_children(node)
        .into_iter()
        .find(|child| child.kind().ends_with("identifier"))
    })?;
    let name = clean_identifier(self.text_of(name_node));
    if name.is_empty() {
      return None;
    }
    let kind = if matches!(owner, TypeScriptOwner::Class) && name == "constructor" {
      KIND_CTOR
    } else {
      KIND_METHOD
    };
    let mut declaration = self.declaration_from_node(node, kind, name.clone(), self.signature_header(node));
    self.attach_typescript_metadata(&mut declaration, node, &name);
    Some(declaration)
  }

  fn typescript_field_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
    let name_node = node.child_by_field_name("name").or_else(|| {
      self.named_children(node).into_iter().find(|child| {
        matches!(
          child.kind(),
          "property_identifier" | "private_property_identifier" | "identifier"
        )
      })
    })?;
    let name = clean_identifier(self.text_of(name_node));
    if name.is_empty() {
      return None;
    }
    let mut declaration = self.declaration_from_node(node, KIND_FIELD, name.clone(), self.signature_header(node));
    self.attach_typescript_metadata(&mut declaration, node, &name);
    Some(declaration)
  }

  fn typescript_enum_member_declaration(&self, node: tree_sitter::Node<'_>) -> Option<Declaration> {
    let name = if node.kind() == "enum_assignment" {
      node
        .child_by_field_name("name")
        .map(|child| clean_identifier(self.text_of(child)))
        .or_else(|| self.first_identifier_text(node))?
    } else {
      clean_identifier(self.text_of(node))
    };
    if name.is_empty() || matches!(name.as_str(), "=" | ",") {
      return None;
    }
    Some(self.declaration_from_node(node, KIND_ENUM_MEMBER, name, self.signature_header(node)))
  }

  fn typescript_variable_declarations(&self, node: tree_sitter::Node<'_>, owner: TypeScriptOwner) -> Vec<Declaration> {
    let mut declarations = Vec::new();
    self.collect_typescript_variable_declarations(node, node, owner, &mut declarations);
    declarations
  }

  fn collect_typescript_variable_declarations(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
    owner: TypeScriptOwner,
    declarations: &mut Vec<Declaration>,
  ) {
    if node.kind() == "variable_declarator" {
      if let Some(declaration) = self.typescript_variable_declarator(node, range_node, owner) {
        declarations.push(declaration);
      }
      return;
    }
    for child in self.named_children(node) {
      self.collect_typescript_variable_declarations(child, range_node, owner, declarations);
    }
  }

  fn typescript_variable_declarator(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
    owner: TypeScriptOwner,
  ) -> Option<Declaration> {
    let name_node = node
      .child_by_field_name("name")
      .or_else(|| self.named_children(node).into_iter().next())?;
    let name = clean_identifier(self.text_of(name_node));
    if name.is_empty() {
      return None;
    }
    let value = node
      .child_by_field_name("value")
      .or_else(|| self.named_children(node).into_iter().next_back());
    if let Some(value) = value
      && self.is_typescript_function_value(value)
    {
      let kind = if matches!(owner, TypeScriptOwner::Class | TypeScriptOwner::Interface) {
        KIND_METHOD
      } else {
        KIND_FUNCTION
      };
      let mut declaration =
        self.declaration_from_node(range_node, kind, name.clone(), self.signature_header(range_node));
      self.attach_typescript_metadata(&mut declaration, range_node, &name);
      return Some(declaration);
    }
    if let Some(value) = value
      && let Some(mut block) = self.typescript_structural_block(value, range_node)
    {
      if block.name.is_empty() {
        block.name = name;
      }
      return Some(block);
    }
    let mut declaration =
      self.declaration_from_node(range_node, KIND_FIELD, name.clone(), self.signature_header(range_node));
    self.attach_typescript_metadata(&mut declaration, range_node, &name);
    Some(declaration)
  }

  fn is_typescript_function_value(&self, node: tree_sitter::Node<'_>) -> bool {
    matches!(
      node.kind(),
      "arrow_function" | "function" | "function_expression" | "generator_function"
    )
  }

  fn typescript_structural_block(
    &self,
    node: tree_sitter::Node<'_>,
    range_node: tree_sitter::Node<'_>,
  ) -> Option<Declaration> {
    let call = if node.kind() == "call_expression" {
      node
    } else {
      self
        .named_children(node)
        .into_iter()
        .find(|child| child.kind() == "call_expression")?
    };
    let callback = self.typescript_callback_body(call)?;
    let name = self.typescript_structural_block_name(call);
    let mut declaration = self.declaration_from_node(range_node, KIND_BLOCK, name, self.signature_header(range_node));
    if let Some(body) = callback {
      declaration.children = self.typescript_declarations_in_container(body, TypeScriptOwner::Module);
    }
    Some(declaration)
  }

  fn typescript_callback_body<'tree>(
    &self,
    node: tree_sitter::Node<'tree>,
  ) -> Option<Option<tree_sitter::Node<'tree>>> {
    for child in self.named_children(node) {
      if matches!(child.kind(), "arrow_function" | "function" | "function_expression") {
        return Some(self.typescript_declaration_body(child));
      }
      if let Some(found) = self.typescript_callback_body(child) {
        return Some(found);
      }
    }
    None
  }

  fn typescript_structural_block_name(&self, node: tree_sitter::Node<'_>) -> String {
    let call_text = self.text_of(node);
    let callee = call_text
      .split_once('(')
      .map(|(before, _)| before.trim())
      .unwrap_or(call_text.trim());
    if let Some(label) = self.first_typescript_string_literal(node) {
      format!("{callee} {label}")
    } else {
      callee.to_string()
    }
  }

  fn first_typescript_string_literal(&self, node: tree_sitter::Node<'_>) -> Option<String> {
    for child in self.named_children(node) {
      if matches!(child.kind(), "string" | "template_string") {
        return Some(clean_identifier(self.text_of(child)));
      }
      if let Some(found) = self.first_typescript_string_literal(child) {
        return Some(found);
      }
    }
    None
  }

  fn typescript_declaration_body<'tree>(&self, node: tree_sitter::Node<'tree>) -> Option<tree_sitter::Node<'tree>> {
    node.child_by_field_name("body").or_else(|| {
      self.named_children(node).into_iter().find(|child| {
        matches!(
          child.kind(),
          "class_body" | "interface_body" | "enum_body" | "statement_block"
        )
      })
    })
  }

  fn attach_typescript_metadata(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>, name: &str) {
    let signature = self.signature_header(node);
    declaration.visibility = if name.starts_with('#') || signature.contains("private ") {
      "private"
    } else if signature.contains("protected ") {
      "protected"
    } else if signature.contains("public ") {
      "public"
    } else {
      visibility_for_name(name)
    }
    .to_string();
    declaration.attrs.extend(
      self
        .named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "decorator")
        .map(|child| self.text_of(child).trim().to_string()),
    );
    self.attach_typescript_leading_comments(declaration, node);
  }

  fn attach_typescript_leading_comments(&self, declaration: &mut Declaration, node: tree_sitter::Node<'_>) {
    let before = self.text.get(..node.start_byte()).unwrap_or_default();
    let mut docs = Vec::new();
    let mut doc_start_byte = node.start_byte();
    let mut offset = before.len();
    for line in before.lines().rev() {
      offset = offset.saturating_sub(line.len());
      let trimmed = line.trim();
      if trimmed.is_empty() {
        break;
      }
      if trimmed.starts_with('@') {
        offset = offset.saturating_sub(1);
        continue;
      }
      if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
        docs.push(trimmed.to_string());
        doc_start_byte = offset;
        offset = offset.saturating_sub(1);
        continue;
      }
      break;
    }
    docs.reverse();
    declaration.docs.extend(docs);
    if !declaration.docs.is_empty() {
      declaration.doc_start_byte = doc_start_byte;
    }
  }

  fn typescript_bases(&self, node: tree_sitter::Node<'_>) -> Vec<String> {
    let mut bases = Vec::new();
    let header = self.signature_header(node);
    self.collect_typescript_bases_from_clause(&header, "extends", &mut bases);
    self.collect_typescript_bases_from_clause(&header, "implements", &mut bases);
    bases
  }

  fn collect_typescript_bases_from_clause(&self, header: &str, keyword: &str, bases: &mut Vec<String>) {
    let Some((_, rest)) = header.split_once(keyword) else {
      return;
    };
    let rest = rest
      .split(" implements ")
      .next()
      .unwrap_or(rest)
      .split('{')
      .next()
      .unwrap_or(rest);
    for base in rest.split(',') {
      let cleaned = base
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_matches(&['{', '}'][..])
        .to_string();
      if !cleaned.is_empty() && cleaned != keyword && !bases.contains(&cleaned) {
        bases.push(cleaned);
      }
    }
  }
}
