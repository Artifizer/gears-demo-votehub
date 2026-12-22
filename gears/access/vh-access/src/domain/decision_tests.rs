//! Inheritance, barriers, groups, bootstrap roles and fail-closed behaviour.

use std::collections::HashMap;
use std::sync::Arc;

use authz_resolver_sdk::{
    Action, BarrierMode, EvaluationRequest, EvaluationRequestContext, EvaluationResponse,
    Predicate, Resource, Subject, TenantContext, TenantMode,
};
use serde_json::json;
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_access_sdk::models::{PrincipalKind, Role};

use super::{AM_SYSTEM, DecisionPoint, Held};
use crate::domain::policy::Grantee;
use crate::domain::test_support::{
    ENGINEERING, FakeDirectory, FakeStore, NORTH, ROOT, SCIENCES, SOUTH, STUDENTS, USER,
};

const TENANT: &str = gts_id!("cf.core.am.tenant.v1~");
const ELECTION: &str = gts_id!("vh.votehub.elections.election.v1~");

fn point(assignments: &[(Role, Uuid, PrincipalKind, Uuid)]) -> DecisionPoint {
    DecisionPoint::new(
        Arc::new(FakeStore::with(assignments)),
        Arc::new(FakeDirectory::default()),
        [],
    )
}

fn request(home: Uuid, resource_type: &str, action: &str) -> EvaluationRequest {
    EvaluationRequest {
        subject: Subject {
            id: USER,
            subject_type: None,
            properties: HashMap::from([("tenant_id".to_owned(), json!(home))]),
        },
        action: Action {
            name: action.to_owned(),
        },
        resource: Resource {
            resource_type: resource_type.to_owned(),
            id: None,
            properties: HashMap::new(),
        },
        context: EvaluationRequestContext {
            tenant_context: None,
            token_scopes: Vec::new(),
            require_constraints: true,
            capabilities: Vec::new(),
            supported_properties: vec!["owner_tenant_id".to_owned(), "id".to_owned()],
            bearer_token: None,
        },
    }
}

fn on(mut request: EvaluationRequest, owner: Uuid) -> EvaluationRequest {
    request
        .resource
        .properties
        .insert("owner_tenant_id".to_owned(), json!(owner));
    request
}

/// The tenants of a permit, `None` for a refusal.
fn tenants(response: &EvaluationResponse) -> Option<Vec<Uuid>> {
    if !response.decision {
        return None;
    }
    let constraints = response.context.constraints.as_slice();
    let [constraint, others @ ..] = constraints else {
        panic!("a constraint expected: {response:?}");
    };
    for other in others {
        let (Predicate::In(one), Predicate::In(two)) =
            (&constraint.predicates[0], &other.predicates[0])
        else {
            panic!("In predicates expected: {response:?}");
        };
        assert_eq!(
            one.values, two.values,
            "alternatives reach the same tenants"
        );
        assert_ne!(one.property, two.property);
    }
    let [Predicate::In(predicate)] = constraint.predicates.as_slice() else {
        panic!("one In predicate expected: {response:?}");
    };
    assert!(["owner_tenant_id", "id"].contains(&predicate.property.as_str()));
    Some(
        predicate
            .values
            .iter()
            .map(|v| Uuid::parse_str(v.as_str().unwrap()).unwrap())
            .collect(),
    )
}

async fn ask(point: &DecisionPoint, request: EvaluationRequest) -> Option<Vec<Uuid>> {
    tenants(&point.evaluate(&request).await.unwrap())
}

#[tokio::test]
async fn a_role_applies_below_its_tenant_and_not_above_or_beside_it() {
    let at_university = point(&[(Role::TenantAdmin, NORTH, PrincipalKind::User, USER)]);
    assert_eq!(
        ask(&at_university, request(NORTH, ELECTION, "list")).await,
        Some(vec![NORTH, ENGINEERING, SCIENCES])
    );
    let at_faculty = point(&[(Role::TenantAdmin, ENGINEERING, PrincipalKind::User, USER)]);
    for (owner, permitted) in [(ENGINEERING, true), (NORTH, false), (SCIENCES, false)] {
        let answer = ask(&at_faculty, on(request(NORTH, ELECTION, "get"), owner)).await;
        assert_eq!(answer.is_some(), permitted, "{owner}");
    }
}

#[tokio::test]
async fn a_user_without_the_role_is_refused() {
    assert_eq!(
        ask(&point(&[]), request(NORTH, ELECTION, "list")).await,
        None
    );
    let voter = point(&[(Role::Voter, NORTH, PrincipalKind::User, USER)]);
    assert_eq!(ask(&voter, request(NORTH, ELECTION, "list")).await, None);
}

#[tokio::test]
async fn a_role_of_a_parent_group_reaches_its_members() {
    let point = point(&[(
        Role::ElectionManager,
        ENGINEERING,
        PrincipalKind::Group,
        STUDENTS,
    )]);
    assert_eq!(
        ask(&point, request(NORTH, ELECTION, "create")).await,
        Some(vec![ENGINEERING])
    );
}

#[tokio::test]
async fn an_assignment_of_another_organization_is_ignored() {
    let point = point(&[(Role::TenantAdmin, SOUTH, PrincipalKind::User, USER)]);
    assert_eq!(ask(&point, request(NORTH, ELECTION, "list")).await, None);
}

#[tokio::test]
async fn a_root_tenant_role_stops_at_the_universities() {
    let point = point(&[(Role::TenantAdmin, ROOT, PrincipalKind::User, USER)]);
    assert_eq!(
        ask(&point, request(ROOT, TENANT, "read")).await,
        Some(vec![ROOT])
    );
}

fn with_bootstrap(grantee: Grantee, tenant_id: Uuid) -> DecisionPoint {
    DecisionPoint::new(
        Arc::new(FakeStore::default()),
        Arc::new(FakeDirectory::default()),
        [(USER, Held { grantee, tenant_id })],
    )
}

#[tokio::test]
async fn a_product_role_crosses_barriers_only_from_the_root() {
    let admin = Grantee::Role(Role::ProductAdmin);
    let at_root = with_bootstrap(admin, ROOT);
    let all = ask(&at_root, request(ROOT, TENANT, "read")).await.unwrap();
    assert!(all.contains(&NORTH) && all.contains(&SOUTH), "{all:?}");
    assert_eq!(ask(&at_root, request(ROOT, ELECTION, "list")).await, None);
    let elsewhere = with_bootstrap(admin, NORTH);
    assert_eq!(ask(&elsewhere, request(NORTH, TENANT, "read")).await, None);
}

#[tokio::test]
async fn a_stored_product_role_is_ignored() {
    let point = point(&[(Role::ProductAdmin, ROOT, PrincipalKind::User, USER)]);
    assert_eq!(ask(&point, request(ROOT, TENANT, "read")).await, None);
}

#[tokio::test]
async fn the_request_cannot_ignore_barriers_for_a_tenant_role() {
    let point = point(&[(Role::TenantAdmin, ROOT, PrincipalKind::User, USER)]);
    let mut wide = request(ROOT, TENANT, "read");
    wide.context.tenant_context = Some(TenantContext {
        mode: TenantMode::Subtree,
        root_id: None,
        barrier_mode: BarrierMode::Ignore,
        tenant_status: None,
    });
    assert_eq!(ask(&point, wide).await, Some(vec![ROOT]));
}

#[tokio::test]
async fn the_tenant_context_narrows_the_answer() {
    let point = point(&[(Role::TenantAdmin, NORTH, PrincipalKind::User, USER)]);
    let mut narrow = request(NORTH, ELECTION, "list");
    narrow.context.tenant_context = Some(TenantContext {
        mode: TenantMode::RootOnly,
        root_id: Some(SCIENCES),
        barrier_mode: BarrierMode::Respect,
        tenant_status: None,
    });
    assert_eq!(ask(&point, narrow.clone()).await, Some(vec![SCIENCES]));
    if let Some(context) = &mut narrow.context.tenant_context {
        context.root_id = Some(SOUTH);
        context.mode = TenantMode::Subtree;
    }
    assert_eq!(ask(&point, narrow).await, None);
}

#[tokio::test]
async fn a_malformed_owner_is_refused() {
    let point = point(&[(Role::TenantAdmin, NORTH, PrincipalKind::User, USER)]);
    let mut malformed = request(NORTH, ELECTION, "get");
    malformed
        .resource
        .properties
        .insert("owner_tenant_id".to_owned(), json!("north"));
    assert_eq!(ask(&point, malformed).await, None);
}

#[tokio::test]
async fn a_subject_without_a_tenant_is_refused() {
    let point = point(&[(Role::TenantAdmin, NORTH, PrincipalKind::User, USER)]);
    assert_eq!(
        ask(&point, request(Uuid::nil(), ELECTION, "list")).await,
        None
    );
}

#[tokio::test]
async fn the_account_management_system_identity_needs_both_its_id_and_type() {
    let point = point(&[]);
    let mut system = request(Uuid::nil(), TENANT, "delete");
    system.subject.subject_type = Some(AM_SYSTEM.0.to_owned());
    assert_eq!(ask(&point, system.clone()).await, None);
    system.subject.id = AM_SYSTEM.1;
    let all = ask(&point, system).await.unwrap();
    assert!(all.contains(&SOUTH), "{all:?}");
}

#[tokio::test]
async fn a_failed_dependency_is_an_error_not_a_permit() {
    let point = DecisionPoint::new(
        Arc::new(FakeStore::default()),
        Arc::new(FakeDirectory { down: true }),
        [],
    );
    let result = point.evaluate(&request(NORTH, ELECTION, "list")).await;
    assert!(result.is_err(), "{result:?}");
}

#[tokio::test]
async fn tenants_are_constrained_by_their_own_id_and_the_whole_reach() {
    let point = point(&[(Role::TenantAdmin, NORTH, PrincipalKind::User, USER)]);
    let children = on(request(NORTH, TENANT, "list_children"), NORTH);
    let response = point.evaluate(&children).await.unwrap();
    let properties: Vec<_> = response
        .context
        .constraints
        .iter()
        .map(|constraint| match constraint.predicates.as_slice() {
            [Predicate::In(predicate)] => predicate.property.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(properties, ["id", "owner_tenant_id"]);
    assert_eq!(tenants(&response), Some(vec![NORTH, ENGINEERING, SCIENCES]));
    let foreign = on(request(NORTH, TENANT, "list_children"), SOUTH);
    assert_eq!(ask(&point, foreign).await, None);
}

/// The Event Broker's question before it takes an event: the type is the resource, the
/// context is the publisher's own tenant, the owner is the event's tenant.
fn publish(home: Uuid, event_tenant: Uuid) -> EvaluationRequest {
    const OPENED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.opened.v1~");
    let mut request = on(request(home, OPENED, "produce"), event_tenant);
    request.context.tenant_context = Some(TenantContext {
        mode: TenantMode::RootOnly,
        root_id: Some(home),
        barrier_mode: BarrierMode::Respect,
        tenant_status: None,
    });
    request.context.require_constraints = false;
    request
}

#[tokio::test]
async fn the_election_service_publishes_for_every_organization() {
    let point = with_bootstrap(Grantee::ElectionService, ROOT);
    for tenant in [NORTH, SCIENCES, SOUTH] {
        assert_eq!(ask(&point, publish(ROOT, tenant)).await, Some(vec![tenant]));
    }
    assert_eq!(ask(&point, publish(ROOT, Uuid::from_u128(999))).await, None);
}

#[tokio::test]
async fn a_tenant_role_does_not_publish_election_events() {
    let point = point(&[(Role::TenantAdmin, USER, PrincipalKind::User, NORTH)]);
    assert_eq!(ask(&point, publish(NORTH, NORTH)).await, None);
}

/// The Event Broker's question at a JOIN: the root of the subtree is both the context and
/// the owner.
fn consume(home: Uuid, mode: TenantMode) -> EvaluationRequest {
    const BALLOTS: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1");
    let mut request = on(request(home, BALLOTS, "consume"), home);
    request.context.tenant_context = Some(TenantContext {
        mode,
        root_id: Some(home),
        barrier_mode: BarrierMode::Ignore,
        tenant_status: None,
    });
    request
}

#[tokio::test]
async fn the_results_service_consumes_the_events_of_every_organization() {
    let point = with_bootstrap(Grantee::ResultsService, ROOT);
    let all = ask(&point, consume(ROOT, TenantMode::Subtree))
        .await
        .unwrap();
    for tenant in [ROOT, NORTH, SCIENCES, SOUTH] {
        assert!(all.contains(&tenant), "{tenant}");
    }
    let root = ask(&point, consume(ROOT, TenantMode::RootOnly)).await;
    assert_eq!(root, Some(vec![ROOT]));
}
