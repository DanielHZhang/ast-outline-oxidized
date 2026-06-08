mod common;

use ast_outline_oxidized::core::{KIND_CLASS, KIND_FUNCTION, KIND_NAMESPACE};
use common::{find_decl, parse_temp};

#[test]
fn ruby_collects_requires_modules_classes_and_methods() {
  let parsed = parse_temp(
    "user.rb",
    "require 'json'\n\nmodule Demo\n  class User\n    def save!\n    end\n  end\nend\n",
  );

  assert_eq!(parsed.language, "ruby");
  assert!(parsed.imports.iter().any(|import| import == "require 'json'"));
  assert_eq!(
    find_decl(&parsed.declarations, "Demo").unwrap().kind.as_str(),
    KIND_NAMESPACE
  );
  assert_eq!(
    find_decl(&parsed.declarations, "User").unwrap().kind.as_str(),
    KIND_CLASS
  );
  assert_eq!(
    find_decl(&parsed.declarations, "save!").unwrap().kind.as_str(),
    KIND_FUNCTION
  );
}

#[test]
fn ruby_basenames_are_supported() {
  let parsed = parse_temp("Rakefile", "require 'rake'\n\ndef build\nend\n");

  assert_eq!(parsed.language, "ruby");
  assert!(find_decl(&parsed.declarations, "build").is_some());
}
