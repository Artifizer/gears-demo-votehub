use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;

use super::split_action;

#[test]
fn an_action_suffix_is_split_off_the_id() {
    let id = Uuid::from_u128(42);
    for action in super::LIFECYCLE_ACTIONS {
        assert_eq!(
            split_action(&format!("{id}:{action}")).unwrap(),
            (id, *action)
        );
    }
}

#[test]
fn a_bad_segment_is_an_invalid_argument() {
    for segment in [
        "no-colon",
        "00000000-0000-0000-0000-00000000002a:explode",
        "not-a-uuid:open",
    ] {
        assert!(
            matches!(
                split_action(segment),
                Err(CanonicalError::InvalidArgument { .. })
            ),
            "{segment}"
        );
    }
}
