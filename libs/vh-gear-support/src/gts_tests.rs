use super::*;
use toolkit_gts::gts_id;

#[test]
fn a_type_schema_is_named_by_its_dollar_id() {
    let files: &[GtsFile] = &[(
        "schemas/types/gts.vh.votehub.elections.election.v1~.schema.json",
        r#"{"$id": "gts://gts.vh.votehub.elections.election.v1~", "type": "object"}"#,
    )];
    let docs = documents(files).unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(
        docs[0].0.as_ref(),
        gts_id!("vh.votehub.elections.election.v1~")
    );
}

#[test]
fn an_instance_is_named_by_its_id() {
    let files: &[GtsFile] = &[(
        "schemas/instances/gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1.json",
        r#"{"id": "gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1", "description": "x"}"#,
    )];
    assert_eq!(documents(files).unwrap().len(), 1);
}

#[test]
fn a_file_named_after_another_id_is_refused() {
    let files: &[GtsFile] = &[(
        "schemas/types/gts.vh.votehub.elections.other.v1~.schema.json",
        r#"{"$id": "gts://gts.vh.votehub.elections.election.v1~"}"#,
    )];
    let err = documents(files).unwrap_err().to_string();
    assert!(err.contains("does not match"), "{err}");
}

#[test]
fn a_document_without_an_identifier_is_refused() {
    let files: &[GtsFile] = &[("schemas/types/x.json", r#"{"type": "object"}"#)];
    assert!(documents(files).is_err());
}

#[test]
fn invalid_json_is_refused() {
    let files: &[GtsFile] = &[("schemas/types/x.json", "{")];
    assert!(documents(files).is_err());
}
