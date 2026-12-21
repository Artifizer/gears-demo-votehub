use super::FILES;

#[test]
fn every_schema_file_is_published() {
    vh_gear_support::testing::assert_lists_every_file(env!("CARGO_MANIFEST_DIR"), FILES);
}

#[tokio::test]
async fn the_registry_admits_every_document() {
    let documents = vh_gear_support::documents(FILES).unwrap();
    vh_gear_support::testing::admit("onboarding", documents, Vec::new())
        .await
        .unwrap();
}
