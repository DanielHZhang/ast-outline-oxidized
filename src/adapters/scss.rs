use super::{ParseParts, css};

pub(super) fn parse(text: &str) -> ParseParts {
  css::parse(text)
}
