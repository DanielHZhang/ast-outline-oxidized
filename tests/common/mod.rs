#![allow(dead_code)]

use std::fs;

use ast_outline_oxidized::adapters::AdapterRegistry;
use ast_outline_oxidized::core::{Declaration, ParseResult};

pub fn parse_temp(file_name: &str, source: &str) -> ParseResult {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join(file_name);
  fs::write(&path, source).unwrap();
  AdapterRegistry::parse_file(&path).unwrap()
}

pub fn find_decl<'a>(declarations: &'a [Declaration], name: &str) -> Option<&'a Declaration> {
  declarations.iter().find_map(|declaration| {
    if declaration.name == name {
      Some(declaration)
    } else {
      find_decl(&declaration.children, name)
    }
  })
}
