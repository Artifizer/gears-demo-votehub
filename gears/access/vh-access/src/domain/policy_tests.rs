use super::{
    ASSIGNMENT, BALLOT, ELECTION, Grantee, LICENSE, TENANT, USER, permits, permits_any_user,
};
use toolkit_gts::gts_id;
use vh_access_sdk::models::Role;

const ADMIN_ELECTION: &str = gts_id!("vh.votehub.admin.election.v1~");
const TENANT_ROLES: [Role; 5] = [
    Role::TenantAdmin,
    Role::ElectionManager,
    Role::Voter,
    Role::Observer,
    Role::Auditor,
];

fn may(role: Role, resource: &str, action: &str) -> bool {
    permits(Grantee::Role(role), resource, action)
}

#[test]
fn only_a_voter_casts() {
    for role in TENANT_ROLES {
        assert_eq!(may(role, BALLOT, "cast"), role == Role::Voter, "{role:?}");
    }
    assert!(!may(Role::ProductAdmin, BALLOT, "cast"));
    assert!(!permits(Grantee::PlatformOperator, BALLOT, "cast"));
}

#[test]
fn only_a_tenant_admin_changes_people_roles_and_plan() {
    for role in TENANT_ROLES {
        let admin = role == Role::TenantAdmin;
        assert_eq!(may(role, USER, "create"), admin, "{role:?}");
        assert_eq!(may(role, ASSIGNMENT, "create"), admin, "{role:?}");
        assert_eq!(may(role, LICENSE, "update"), admin, "{role:?}");
    }
}

#[test]
fn product_roles_see_admin_resources_and_no_tenant_resources() {
    for role in [Role::ProductAdmin, Role::ProductSupport] {
        assert!(may(role, ADMIN_ELECTION, "list"));
        assert!(may(role, TENANT, "read"));
        assert!(!may(role, TENANT, "create"));
        assert!(!may(role, ELECTION, "list"));
        assert!(!may(role, ASSIGNMENT, "list"));
    }
    assert!(may(Role::ProductAdmin, ADMIN_ELECTION, "update"));
    assert!(!may(Role::ProductSupport, ADMIN_ELECTION, "update"));
    for role in TENANT_ROLES {
        assert!(!may(role, ADMIN_ELECTION, "list"), "{role:?}");
    }
}

#[test]
fn everyone_reads_the_catalog() {
    assert!(permits_any_user(
        gts_id!("vh.votehub.licensing.catalog.v1~"),
        "get"
    ));
    assert!(!permits_any_user(LICENSE, "get"));
}

#[test]
fn an_unknown_resource_or_role_is_refused() {
    assert!(!may(Role::TenantAdmin, "credstore.secret", "read"));
    assert_eq!(Grantee::parse("root"), None);
    assert_eq!(
        Grantee::parse("platform_operator"),
        Some(Grantee::PlatformOperator)
    );
}
