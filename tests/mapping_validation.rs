#[path = "../build_support/validation.rs"]
mod validation;

use validation::validate_mappings;

#[test]
fn compound_extensions_and_structured_subtypes_are_valid() {
    validate_mappings(&[("exe.config", &["text/xml"]), ("svg", &["image/svg+xml"])]);
}

#[test]
#[should_panic(expected = "invalid extension \"3dmL\"")]
fn uppercase_extension_cannot_leak_into_reverse_lookup() {
    validate_mappings(&[("3dmL", &["text/plain"])]);
}

#[test]
#[should_panic(expected = "xml: expected a concrete media type")]
fn subtype_range_is_not_a_file_type() {
    validate_mappings(&[("xml", &["application/*"])]);
}

#[test]
#[should_panic(expected = "xml: expected a concrete media type")]
fn wildcard_top_level_is_not_a_file_type() {
    validate_mappings(&[("xml", &["*/xml"])]);
}

#[test]
#[should_panic(expected = "xml: expected a concrete media type")]
fn structured_wildcard_is_not_a_file_type() {
    validate_mappings(&[("xml", &["application/*+xml"])]);
}

#[test]
#[should_panic(expected = "xml: expected a bare media type")]
fn aliases_must_not_carry_parameters() {
    validate_mappings(&[("xml", &["text/xml", "application/xml; charset=utf-8"])]);
}

#[test]
#[should_panic(expected = "xml: duplicate media type")]
fn case_insensitive_duplicate_aliases_are_rejected() {
    validate_mappings(&[("xml", &["text/xml", "TEXT/XML"])]);
}
