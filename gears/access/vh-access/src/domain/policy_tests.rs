use super::{
    ASSIGNMENT, BALLOT, ELECTION, Grantee, LICENSE, TENANT, USER, permits, permits_any_user,
};
use toolkit_gts::gts_id;
use vh_access_sdk::models::Role;

const ADMIN_ELECTION: &str = gts_id!("vh.votehub.admin.election.v1~");
const SEALED_BALLOT: &str = gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~");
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
        assert!(may(role, ASSIGNMENT, "list"));
        assert!(!may(role, ASSIGNMENT, "create"));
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

#[test]
fn the_election_service_reads_and_publishes_and_changes_nothing_else() {
    let service = Grantee::parse("election_service").unwrap();
    assert!(service.crosses_barriers());
    let opened = gts_id!("cf.core.events.event.v1~vh.votehub.elections.opened.v1~");
    let accepted = gts_id!("cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~");
    assert!(permits(service, opened, "produce"));
    assert!(!permits(service, accepted, "produce"));
    assert!(permits(service, LICENSE, "allocate"));
    assert!(!permits(service, LICENSE, "update"));
    assert!(!permits(service, USER, "create"));
    assert!(!permits(service, ASSIGNMENT, "create"));
    for role in TENANT_ROLES {
        assert!(!may(role, LICENSE, "allocate"), "{role:?}");
        assert!(!may(role, opened, "produce"), "{role:?}");
    }
}

#[test]
fn the_ballot_service_only_publishes_accepted_ballots() {
    let service = Grantee::parse("ballot_service").unwrap();
    let opened = gts_id!("cf.core.events.event.v1~vh.votehub.elections.opened.v1~");
    let accepted = gts_id!("cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~");
    assert!(service.crosses_barriers());
    assert!(permits(service, accepted, "produce"));
    assert!(!permits(service, opened, "produce"));
    assert!(!permits(service, SEALED_BALLOT, "list"));
}

#[test]
fn nobody_reads_stored_ballots_or_their_events() {
    let accepted = gts_id!("cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~");
    for role in TENANT_ROLES
        .into_iter()
        .chain([Role::ProductAdmin, Role::ProductSupport])
    {
        for action in ["list", "count", "get"] {
            assert!(!may(role, SEALED_BALLOT, action), "{role:?} {action}");
        }
        for action in ["consume", "produce", "read"] {
            assert!(!may(role, accepted, action), "{role:?} {action}");
        }
    }
}

#[test]
fn the_results_service_counts_and_publishes_and_changes_nothing() {
    let service = Grantee::parse("results_service").unwrap();
    let ballots = gts_id!("cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1");
    let invitations = gts_id!("cf.core.events.topic.v1~vh.votehub.elections.invitations.v1");
    let reconciled = gts_id!("cf.core.events.event.v1~vh.votehub.results.reconciled.v1~");
    let accepted = gts_id!("cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~");
    assert!(service.crosses_barriers());
    for (resource, action) in [
        (SEALED_BALLOT, "count"),
        (SEALED_BALLOT, "list"),
        (ELECTION, "get"),
        (ballots, "consume"),
        (ballots, "consume_ignore_barrier"),
        // Asked for every seek, stream and look-up of the consumer group.
        (gts_id!("cf.core.events.request.v1~"), "consume"),
        (reconciled, "produce"),
    ] {
        assert!(permits(service, resource, action), "{resource} {action}");
    }
    for (resource, action) in [
        (BALLOT, "cast"),
        (ELECTION, "release"),
        (accepted, "produce"),
        (invitations, "consume"),
        (USER, "list"),
    ] {
        assert!(!permits(service, resource, action), "{resource} {action}");
    }
    for role in TENANT_ROLES {
        assert!(!may(role, ballots, "consume"), "{role:?}");
    }
}

#[test]
fn the_notification_service_reads_addresses_and_secrets_and_no_ballot() {
    let service = Grantee::parse("notification_service").unwrap();
    let ballots = gts_id!("cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1");
    let outcomes = gts_id!("cf.core.events.topic.v1~vh.votehub.results.outcomes.v1");
    let secret = gts_id!("cf.core.credstore.secret.v1~cf.core.credstore.generic.v1~");
    assert!(service.crosses_barriers());
    for (resource, action) in [
        (USER, "list"),
        (ELECTION, "get"),
        (secret, "read"),
        (outcomes, "consume_ignore_barrier"),
    ] {
        assert!(permits(service, resource, action), "{resource} {action}");
    }
    for (resource, action) in [
        (ballots, "consume"),
        (SEALED_BALLOT, "list"),
        (ELECTION, "release"),
        (USER, "update"),
    ] {
        assert!(!permits(service, resource, action), "{resource} {action}");
    }
    for role in TENANT_ROLES
        .into_iter()
        .chain([Role::ProductAdmin, Role::ProductSupport])
    {
        assert!(!may(role, secret, "read"), "{role:?}");
    }
}

#[test]
fn the_product_admin_service_reaches_admin_resources_and_nothing_else() {
    let service = Grantee::parse("product_admin_service").unwrap();
    let election = gts_id!("vh.votehub.admin.election.v1~");
    assert!(service.crosses_barriers());
    for action in ["list", "get", "update"] {
        assert!(permits(service, election, action), "{action}");
    }
    for (resource, action) in [
        (election, "delete"),
        (ELECTION, "get"),
        (ELECTION, "update"),
        (USER, "list"),
        (TENANT, "read"),
    ] {
        assert!(!permits(service, resource, action), "{resource} {action}");
    }
}
