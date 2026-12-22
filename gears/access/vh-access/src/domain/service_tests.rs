use std::sync::Arc;

use authz_resolver_sdk::{
    AuthZResolverApi, EvaluationBatchRequest, EvaluationBatchResponse, EvaluationRequest,
    EvaluationResponse, PolicyEnforcer,
};
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::{PlatformSecurityContext, SecurityContext};
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, PrincipalKind, Role, RoleHolderQuery};

use super::AccessService;
use crate::domain::DecisionPoint;
use crate::domain::test_support::{
    BOARD, COUNCIL, ENGINEERING, FakeDirectory, FakeStore, NORTH, SCIENCES, SOUTH,
    SOUTH_COLLECTION, SOUTH_GROUP, STUDENTS, USER,
};

/// The real decision point behind the enforcer, as in the server.
struct Resolver(Arc<DecisionPoint>);

#[async_trait::async_trait]
impl AuthZResolverApi for Resolver {
    async fn evaluate(
        &self,
        _ctx: PlatformSecurityContext,
        request: EvaluationRequest,
    ) -> Result<EvaluationResponse, CanonicalError> {
        self.0
            .evaluate(&request)
            .await
            .map_err(|_| CanonicalError::service_unavailable().create())
    }

    async fn evaluate_batch(
        &self,
        _ctx: PlatformSecurityContext,
        _request: EvaluationBatchRequest,
    ) -> Result<EvaluationBatchResponse, CanonicalError> {
        Err(CanonicalError::internal("not used").create())
    }
}

fn service(assignments: &[(Role, Uuid, PrincipalKind, Uuid)]) -> AccessService {
    over(FakeStore::with(assignments))
}

fn over(store: FakeStore) -> AccessService {
    let store = Arc::new(store);
    let directory = Arc::new(FakeDirectory::default());
    let decisions = Arc::new(DecisionPoint::new(store.clone(), directory.clone(), []));
    AccessService::new(
        PolicyEnforcer::new(Arc::new(Resolver(Arc::clone(&decisions)))),
        decisions,
        store,
        directory,
    )
}

fn user() -> SecurityContext {
    SecurityContext::builder()
        .subject_id(USER)
        .subject_tenant_id(NORTH)
        .build()
        .unwrap()
}

fn assignment(role: Role, tenant_id: Uuid) -> NewRoleAssignment {
    NewRoleAssignment {
        tenant_id,
        role,
        principal_kind: PrincipalKind::User,
        principal_id: Uuid::from_u128(0x999),
        collection_id: None,
    }
}

const FACULTY_ADMIN: (Role, Uuid, PrincipalKind, Uuid) =
    (Role::TenantAdmin, ENGINEERING, PrincipalKind::User, USER);

#[tokio::test]
async fn my_access_lists_the_home_tenant_first_and_inherited_roles() {
    let service = service(&[
        (Role::Voter, NORTH, PrincipalKind::User, USER),
        FACULTY_ADMIN,
    ]);
    let access = service.my_access(&user()).await.unwrap();
    assert_eq!(access.groups[0].name, "Students");
    assert_eq!(access.tenants[0].tenant_id, NORTH);
    assert_eq!(access.tenants[0].parent_id, None, "the root is not visible");
    let engineering = access
        .tenants
        .iter()
        .find(|t| t.tenant_id == ENGINEERING)
        .unwrap();
    assert_eq!(engineering.roles, [Role::TenantAdmin, Role::Voter]);
    assert_eq!(engineering.parent_id, Some(NORTH));
}

#[tokio::test]
async fn my_access_shows_the_home_tenant_without_any_role() {
    let access = service(&[]).my_access(&user()).await.unwrap();
    assert_eq!(access.tenants.len(), 1);
    assert!(access.tenants[0].roles.is_empty());
}

#[tokio::test]
async fn an_admin_assigns_in_the_own_faculty_only() {
    let service = service(&[FACULTY_ADMIN]);
    let made = service
        .assign(&user(), assignment(Role::Voter, ENGINEERING))
        .await
        .unwrap();
    assert_eq!(made.role, Role::Voter);
    for tenant in [NORTH, SCIENCES, SOUTH] {
        let refused = service
            .assign(&user(), assignment(Role::Voter, tenant))
            .await;
        assert!(
            matches!(refused, Err(CanonicalError::PermissionDenied { .. })),
            "{refused:?}"
        );
    }
}

#[tokio::test]
async fn a_product_role_is_refused() {
    let service = service(&[FACULTY_ADMIN]);
    let refused = service
        .assign(&user(), assignment(Role::ProductAdmin, ENGINEERING))
        .await;
    assert!(
        matches!(refused, Err(CanonicalError::InvalidArgument { .. })),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_group_must_belong_to_the_organization() {
    let service = service(&[FACULTY_ADMIN]);
    for (group, accepted) in [(STUDENTS, true), (SOUTH_GROUP, false), (USER, false)] {
        let result = service
            .assign(
                &user(),
                NewRoleAssignment {
                    principal_kind: PrincipalKind::Group,
                    principal_id: group,
                    ..assignment(Role::Voter, ENGINEERING)
                },
            )
            .await;
        assert_eq!(result.is_ok(), accepted, "{result:?}");
    }
}

#[tokio::test]
async fn listing_and_revoking_stay_in_scope() {
    let service = service(&[
        FACULTY_ADMIN,
        (Role::Voter, SOUTH, PrincipalKind::User, Uuid::from_u128(5)),
    ]);
    let listed = service.list(&user(), None).await.unwrap().items;
    assert_eq!(listed.len(), 1);
    let gone = service.revoke(&user(), Uuid::from_u128(7)).await;
    assert!(
        matches!(gone, Err(CanonicalError::NotFound { .. })),
        "{gone:?}"
    );
    service.revoke(&user(), listed[0].id).await.unwrap();
    let after = service.list(&user(), None).await;
    assert!(
        matches!(after, Err(CanonicalError::PermissionDenied { .. })),
        "the withdrawn role was the caller's own: {after:?}"
    );
}

#[tokio::test]
async fn a_malformed_tenant_filter_is_refused() {
    let result = service(&[FACULTY_ADMIN]).list(&user(), Some("north")).await;
    assert!(
        matches!(result, Err(CanonicalError::InvalidArgument { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn role_holders_come_from_the_tenant_its_parents_and_groups() {
    let direct = Uuid::from_u128(0x101);
    let elsewhere = Uuid::from_u128(0x102);
    let api = service(&[
        (Role::TenantAdmin, NORTH, PrincipalKind::User, USER),
        (Role::Voter, NORTH, PrincipalKind::Group, STUDENTS),
        (Role::Voter, ENGINEERING, PrincipalKind::User, direct),
        (Role::Voter, SCIENCES, PrincipalKind::User, elsewhere),
    ]);
    let ask = |tenant: Uuid, role: &str| RoleHolderQuery {
        tenant_id: tenant.to_string(),
        role: role.to_owned(),
    };
    let voters = api.role_holders(&user(), &ask(ENGINEERING, "voter")).await;
    assert_eq!(voters.unwrap().user_ids, [USER, direct]);
    let refused = api.role_holders(&user(), &ask(SOUTH, "voter")).await;
    assert!(matches!(
        refused,
        Err(CanonicalError::PermissionDenied { .. })
    ));
    let unknown = api
        .role_holders(&user(), &ask(NORTH, "product_admin"))
        .await;
    assert!(matches!(
        unknown,
        Err(CanonicalError::InvalidArgument { .. })
    ));
}

#[tokio::test]
async fn only_a_manager_is_limited_and_to_a_collection_of_the_organization() {
    let service = service(&[FACULTY_ADMIN]);
    for (role, collection, accepted) in [
        (Role::ElectionManager, COUNCIL, true),
        (Role::Voter, COUNCIL, false),
        (Role::ElectionManager, SOUTH_COLLECTION, false),
        (Role::ElectionManager, STUDENTS, false),
    ] {
        let limited = NewRoleAssignment {
            collection_id: Some(collection),
            ..assignment(role, ENGINEERING)
        };
        let result = service.assign(&user(), limited).await;
        assert_eq!(result.is_ok(), accepted, "{role:?}: {result:?}");
    }
}

#[tokio::test]
async fn my_access_names_the_collections_a_manager_is_limited_to() {
    let limits = [
        (NORTH, Some(COUNCIL)),
        (SCIENCES, Some(BOARD)),
        (ENGINEERING, None),
    ];
    let mine = over(FakeStore::managing(&limits))
        .my_access(&user())
        .await
        .unwrap();
    let collections = |tenant| {
        let found = mine.tenants.iter().find(|t| t.tenant_id == tenant).unwrap();
        found.collections.clone()
    };
    assert_eq!(collections(NORTH), [COUNCIL]);
    assert_eq!(collections(SCIENCES), [COUNCIL, BOARD]);
    assert!(collections(ENGINEERING).is_empty());
}
