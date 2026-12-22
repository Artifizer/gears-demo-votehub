//! The CSV file: its figures, and the texts people wrote.

use serde_json::json;
use vh_elections_sdk::models::Secrecy;
use vh_results_sdk::models::{ElectionResults, QuestionTally, ResultsStage, Turnout};

use super::super::test_support::{ADA, CHAIR, ELECTION, FOOD, GRACE, SOUP, election, noon};
use super::csv;

fn results(questions: Vec<QuestionTally>) -> ElectionResults {
    ElectionResults {
        election_id: ELECTION,
        stage: ResultsStage::Released,
        quorum_met: true,
        turnout: Turnout {
            election_id: ELECTION,
            eligible: 5,
            participated: 3,
            percent: 60.0,
            updated_at: noon(),
        },
        suppressed: questions.is_empty(),
        questions,
        reconciliation: None,
        released_at: Some(noon()),
    }
}

fn counted() -> ElectionResults {
    results(vec![
        QuestionTally {
            question_id: CHAIR,
            method_type: String::new(),
            outcome: json!({"counts": {(ADA.to_string()): 2, (GRACE.to_string()): 1}, "total": 3}),
        },
        QuestionTally {
            question_id: FOOD,
            method_type: String::new(),
            outcome: json!({
                "averages": {(SOUP.to_string()): 13.0 / 3.0},
                "counts": {(SOUP.to_string()): 3},
                "total": 3,
            }),
        },
    ])
}

#[test]
fn every_option_has_a_row() {
    let file = csv(&election(Secrecy::Open), &counted());
    let start = "Council,2026-05-04T12:00:00+00:00,5,3,true,false";
    let expected = [
        "election,released_at,eligible,participated,quorum_met,suppressed,\
         question_number,question,option,votes,answers,percent,average"
            .to_owned(),
        format!("{start},1,Chair?,Ada,2,3,66.67,"),
        format!("{start},1,Chair?,Grace,1,3,33.33,"),
        format!("{start},2,Food?,Soup,3,3,,4.33"),
    ];
    assert_eq!(file.lines().collect::<Vec<_>>(), expected);
    assert!(file.ends_with("\r\n"));
}

#[test]
fn figures_that_are_held_back_stay_empty() {
    let file = csv(&election(Secrecy::Secret), &results(Vec::new()));
    let rows: Vec<_> = file.lines().skip(1).collect();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert!(row.contains(",true,true,"), "{row}");
        assert!(row.ends_with(",,,,"), "{row}");
    }
}

#[test]
fn texts_neither_break_the_table_nor_run_as_formulas() {
    let mut election = election(Secrecy::Open);
    election.questions[0].options[0].label = "Ada, \"the\nfirst\"".to_owned();
    election.questions[0].options[1].label = "=HYPERLINK(\"http://x\")".to_owned();
    election.questions[1].options[0].label = "-1".to_owned();
    let file = csv(&election, &counted());
    assert!(file.contains(",\"Ada, \"\"the\nfirst\"\"\",2,"), "{file}");
    assert!(
        file.contains(",\"'=HYPERLINK(\"\"http://x\"\")\",1,"),
        "{file}"
    );
    assert!(file.contains(",'-1,3,"), "{file}");
}
