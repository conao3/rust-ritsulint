//! The rules of `ritsulint`, a linter for Japanese statutes, as a library.
//!
//! [`Law::from_xml`] reads the e-Gov XML of a law and [`check_law`] runs every rule that needs
//! one law only. [`CHECKS`] lists the checks with the rules each gives warnings of.
//!
//! ```
//! let xml = r#"<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision>
//!   <Article Num="1"><Paragraph Num="1"><ParagraphSentence>次項の届出をする。</ParagraphSentence></Paragraph></Article>
//! </MainProvision></LawBody></Law>"#;
//! let law = ritsulint::Law::from_xml(xml, "999AC0000000001_20260101_000000000000000")?;
//! let warnings = ritsulint::check_law(&law).warnings;
//! assert_eq!(warnings[0].rule, ritsulint::Rule::RelativeRef);
//! assert_eq!(warnings[0].quoted, "次項");
//! # Ok::<(), String>(())
//! ```

pub mod check;
pub mod law;
pub mod read_as;
pub mod reading;

// What the command line needs beyond the checks of one law. Not part of the stable interface.
#[doc(hidden)]
pub mod external;
#[doc(hidden)]
pub mod findings;
#[doc(hidden)]
pub mod history;

#[cfg(test)]
mod fixture;
mod generated;
mod relative_ref;
mod structure;
mod terms;
mod text;

pub use check::{CHECKS, Check, LocalFindings, law as check_law};
pub use law::Law;
pub use read_as::{Confidence, Provision, Rule, Status, Warning};
