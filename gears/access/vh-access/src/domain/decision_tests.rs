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
    BOARD, COUNCIL, ENGINEERING, FakeDirectory, FakeStore, NORTH, ROOT, SCIENCES, SOUTH, STUDENTS,
    USER,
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
        [(
            USER,
            Held {
                grantee,
                tenant_id,
                collection_id: None,
            },
        )],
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

const LIVE: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.results.live.v1");
const INVITATIONS: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.elections.invitations.v1");
const TURNOUT: &str = gts_id!("cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~");
const TALLY: &str = gts_id!("cf.core.events.event.v1~vh.votehub.results.tally_updated.v1~");
const PUBLIC_TALLY: &str =
    gts_id!("cf.core.events.event.v1~vh.votehub.results.public_tally_updated.v1~");
const INVITED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.invited.v1~");

/// The Event Broker's question for a browser of a user of `home` that listens to the
/// organization `root` and everything below it.
fn listen(home: Uuid, root: Uuid, topic: &str) -> EvaluationRequest {
    let mut request = on(request(home, topic, "consume"), root);
    request.context.tenant_context = Some(TenantContext {
        mode: TenantMode::Subtree,
        root_id: Some(root),
        barrier_mode: BarrierMode::Respect,
        tenant_status: None,
    });
    request.context.supported_properties = [
        "owner_tenant_id",
        "owner_id",
        "event_type",
        "event_subject_type",
    ]
    .map(str::to_owned)
    .to_vec();
    request
}

/// Each permitted event type with its tenants and the recipient it is limited to.
async fn heard(
    point: &DecisionPoint,
    request: EvaluationRequest,
) -> Vec<(String, Vec<Uuid>, Option<Uuid>)> {
    let uuid = |value: &serde_json::Value| Uuid::parse_str(value.as_str().unwrap()).unwrap();
    let response = point.evaluate(&request).await.unwrap();
    assert_eq!(response.decision, !response.context.constraints.is_empty());
    let read = |constraint: &authz_resolver_sdk::Constraint| {
        let mut found = (String::new(), Vec::new(), None);
        for predicate in &constraint.predicates {
            match predicate {
                Predicate::In(p) if p.property == "owner_tenant_id" => {
                    found.1 = p.values.iter().map(uuid).collect();
                }
                Predicate::Eq(p) if p.property == "event_type" => {
                    found.0 = p.value.as_str().unwrap().to_owned();
                }
                Predicate::Eq(p) if p.property == "owner_id" => found.2 = Some(uuid(&p.value)),
                other => panic!("unexpected {other:?}"),
            }
        }
        found
    };
    response.context.constraints.iter().map(read).collect()
}

#[tokio::test]
async fn staff_hear_turnout_and_tallies_where_their_role_applies() {
    let faculty = vec![ENGINEERING];
    for role in [Role::TenantAdmin, Role::ElectionManager, Role::Observer] {
        let point = point(&[(role, ENGINEERING, PrincipalKind::User, USER)]);
        assert_eq!(
            heard(&point, listen(NORTH, NORTH, LIVE)).await,
            [
                (TURNOUT.to_owned(), faculty.clone(), None),
                (TALLY.to_owned(), faculty.clone(), None),
            ],
            "{role:?}"
        );
    }
    let auditor = point(&[(Role::Auditor, NORTH, PrincipalKind::User, USER)]);
    assert!(heard(&auditor, listen(NORTH, NORTH, LIVE)).await.is_empty());
}

#[tokio::test]
async fn a_voter_hears_public_tallies_only() {
    let point = point(&[(Role::Voter, NORTH, PrincipalKind::User, USER)]);
    let everywhere = vec![NORTH, ENGINEERING, SCIENCES];
    assert_eq!(
        heard(&point, listen(NORTH, NORTH, LIVE)).await,
        [(PUBLIC_TALLY.to_owned(), everywhere, None)]
    );
    assert!(heard(&point, listen(NORTH, SOUTH, LIVE)).await.is_empty());
}

#[tokio::test]
async fn a_user_hears_their_own_invitations_from_the_whole_organization() {
    let point = point(&[]);
    let heard_there = heard(&point, listen(ENGINEERING, NORTH, INVITATIONS)).await;
    let [(event_type, tenants, recipient)] = heard_there.as_slice() else {
        panic!("one type expected: {heard_there:?}");
    };
    assert_eq!(event_type, INVITED);
    assert_eq!(*recipient, Some(USER));
    assert!(tenants.contains(&NORTH) && !tenants.contains(&SOUTH));
    assert!(
        heard(&point, listen(ENGINEERING, SOUTH, INVITATIONS))
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn a_broker_that_cannot_tell_types_apart_gets_no_subscription() {
    let point = point(&[(Role::TenantAdmin, NORTH, PrincipalKind::User, USER)]);
    let mut request = listen(NORTH, NORTH, LIVE);
    request.context.supported_properties = vec!["owner_tenant_id".to_owned()];
    assert!(heard(&point, request).await.is_empty());
}

fn managing(limits: &[(Uuid, Option<Uuid>)]) -> DecisionPoint {
    DecisionPoint::new(
        Arc::new(FakeStore::managing(limits)),
        Arc::new(FakeDirectory::default()),
        [],
    )
}

/// The permitted (tenants, collection) pairs of an election question.
async fn limits(
    point: &DecisionPoint,
    mut request: EvaluationRequest,
) -> Vec<(Vec<Uuid>, Option<Uuid>)> {
    let uuid = |value: &serde_json::Value| Uuid::parse_str(value.as_str().unwrap()).unwrap();
    request
        .context
        .supported_properties
        .push("collection_id".to_owned());
    let response = point.evaluate(&request).await.unwrap();
    assert_eq!(response.decision, !response.context.constraints.is_empty());
    let read = |constraint: &authz_resolver_sdk::Constraint| match constraint.predicates.as_slice()
    {
        [Predicate::In(tenants)] => (tenants.values.iter().map(uuid).collect(), None),
        [Predicate::In(tenants), Predicate::Eq(collection)] => {
            assert_eq!(collection.property, "collection_id");
            let tenants = tenants.values.iter().map(uuid).collect();
            (tenants, Some(uuid(&collection.value)))
        }
        other => panic!("unexpected {other:?}"),
    };
    response.context.constraints.iter().map(read).collect()
}

#[tokio::test]
async fn a_limited_manager_reaches_the_elections_of_the_collections_only() {
    let point = managing(&[(NORTH, Some(COUNCIL)), (ENGINEERING, Some(BOARD))]);
    assert_eq!(
        limits(&point, request(NORTH, ELECTION, "list")).await,
        [
            (vec![NORTH, ENGINEERING, SCIENCES], Some(COUNCIL)),
            (vec![ENGINEERING], Some(BOARD)),
        ]
    );
    let create = |tenant| on(request(NORTH, ELECTION, "create"), tenant);
    assert_eq!(
        limits(&point, create(SCIENCES)).await,
        [(vec![SCIENCES], Some(COUNCIL))]
    );
    assert!(limits(&point, create(SOUTH)).await.is_empty());
}

#[tokio::test]
async fn a_limit_does_not_take_from_an_unlimited_assignment() {
    let point = managing(&[(NORTH, Some(COUNCIL)), (ENGINEERING, None)]);
    let found = limits(&point, request(NORTH, ELECTION, "list")).await;
    assert_eq!(
        found,
        [
            (vec![ENGINEERING], None),
            (vec![NORTH, ENGINEERING, SCIENCES], Some(COUNCIL)),
        ]
    );
}

#[tokio::test]
async fn a_resource_that_cannot_tell_collections_apart_is_refused_to_a_limited_manager() {
    let point = managing(&[(NORTH, Some(COUNCIL))]);
    let mut list = request(NORTH, ELECTION, "list");
    for require_constraints in [true, false] {
        list.context.require_constraints = require_constraints;
        assert_eq!(ask(&point, list.clone()).await, None);
    }
}

#[tokio::test]
async fn a_limited_manager_reads_the_directory_and_hears_no_figures() {
    let point = managing(&[(NORTH, Some(COUNCIL))]);
    let groups = request(NORTH, gts_id!("cf.core.rg.group.v1~"), "list");
    assert_eq!(
        ask(&point, groups).await,
        Some(vec![NORTH, ENGINEERING, SCIENCES])
    );
    assert!(heard(&point, listen(NORTH, NORTH, LIVE)).await.is_empty());
}
