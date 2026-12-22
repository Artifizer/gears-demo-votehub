//! Released results as a CSV file (VH-RES-016): one row per option, sums only.

use vh_elections_sdk::models::Election;
use vh_results_sdk::models::ElectionResults;

const HEADER: [&str; 13] = [
    "election",
    "released_at",
    "eligible",
    "participated",
    "quorum_met",
    "suppressed",
    "question_number",
    "question",
    "option",
    "votes",
    "answers",
    "percent",
    "average",
];

/// The results with the texts of the election. The figures of a tally that is held back stay
/// empty.
pub fn csv(election: &Election, results: &ElectionResults) -> String {
    let mut file = String::new();
    line(&mut file, &HEADER.map(str::to_owned));
    let released_at = results.released_at.map(|at| at.to_rfc3339());
    for (index, question) in election.questions.iter().enumerate() {
        let outcome = results
            .questions
            .iter()
            .find(|tally| tally.question_id == question.id)
            .map(|tally| &tally.outcome);
        for option in &question.options {
            let id = option.id.to_string();
            let votes = outcome.and_then(|outcome| outcome["counts"][&id].as_u64());
            let answers = outcome.and_then(|outcome| outcome["total"].as_u64());
            // Of a rating, the average tells the result, not the share of voters who rated.
            let is_rating = outcome.is_some_and(|outcome| outcome["averages"].is_object());
            let average = outcome.and_then(|outcome| outcome["averages"][&id].as_f64());
            let percent = votes
                .zip(answers.filter(|answers| *answers > 0 && !is_rating))
                .map(|(votes, answers)| share(votes, answers));
            line(
                &mut file,
                &[
                    text(&election.title),
                    released_at.clone().unwrap_or_default(),
                    results.turnout.eligible.to_string(),
                    results.turnout.participated.to_string(),
                    results.quorum_met.to_string(),
                    results.suppressed.to_string(),
                    (index + 1).to_string(),
                    text(&question.title),
                    text(&option.label),
                    number(votes),
                    number(answers),
                    percent.unwrap_or_default(),
                    average
                        .map(|average| format!("{average:.2}"))
                        .unwrap_or_default(),
                ],
            );
        }
    }
    file
}

#[allow(
    clippy::cast_precision_loss,
    reason = "numbers of voters stay far below 2^52"
)]
fn share(votes: u64, answers: u64) -> String {
    format!("{:.2}", votes as f64 / answers as f64 * 100.0)
}

fn number(value: Option<u64>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

/// Text that people wrote. A spreadsheet runs a cell that starts like a formula, also with a
/// full-width sign, so such a cell gets an apostrophe in front, which makes it text.
fn text(value: &str) -> String {
    let is_formula = value.trim_start().starts_with([
        '=', '+', '-', '@', '\u{ff1d}', '\u{ff0b}', '\u{ff0d}', '\u{ff20}',
    ]) || value.starts_with(['\t', '\r', '\n']);
    if is_formula {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

/// Adds a line, with quotes where RFC 4180 needs them.
fn line(file: &mut String, cells: &[String]) {
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            file.push(',');
        }
        if cell.contains([',', '"', '\n', '\r']) {
            file.push('"');
            file.push_str(&cell.replace('"', "\"\""));
            file.push('"');
        } else {
            file.push_str(cell);
        }
    }
    file.push_str("\r\n");
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod export_tests;
