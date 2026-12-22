use super::FILES;

#[test]
fn every_schema_file_is_published() {
    vh_gear_support::testing::assert_lists_every_file(env!("CARGO_MANIFEST_DIR"), FILES);
}

#[tokio::test]
async fn the_registry_admits_every_document() {
    let documents = vh_gear_support::documents(FILES).unwrap();
    let mut extra = vh_gear_support::testing::election_type();
    extra.extend(vh_gear_support::testing::admin_provider_type());
    vh_gear_support::testing::admit("ballot-box", documents, extra)
        .await
        .unwrap();
}

#[test]
fn the_admin_types_and_provider_are_published() {
    vh_gear_support::testing::assert_admin_files(
        FILES,
        super::NAMESPACE,
        &[super::ADMIN_BALLOT_COUNTER],
    );
}
