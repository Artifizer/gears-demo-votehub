use super::FILES;

#[test]
fn every_schema_file_is_published() {
    vh_gear_support::testing::assert_lists_every_file(env!("CARGO_MANIFEST_DIR"), FILES);
}

#[test]
fn every_document_parses() {
    assert_eq!(
        vh_gear_support::documents(FILES).unwrap().len(),
        FILES.len()
    );
}
