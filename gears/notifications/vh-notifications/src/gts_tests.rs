use super::FILES;

#[test]
fn every_schema_file_is_published() {
    vh_gear_support::testing::assert_lists_every_file(env!("CARGO_MANIFEST_DIR"), FILES);
}

#[tokio::test]
async fn the_registry_admits_every_document() {
    let documents = vh_gear_support::documents(FILES).unwrap();
    vh_gear_support::testing::admit(
        "notifications",
        documents,
        vh_gear_support::testing::admin_provider_type(),
    )
    .await
    .unwrap();
}

#[test]
fn the_admin_types_and_provider_are_published() {
    vh_gear_support::testing::assert_admin_files(
        FILES,
        super::NAMESPACE,
        &[super::ADMIN_WEBHOOK, super::ADMIN_DELIVERY],
    );
}
