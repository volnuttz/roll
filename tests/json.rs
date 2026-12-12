//! The `--json` documents printed by the `roll` executable.

use serde_json::Value;
use std::process::Command;

/// Run `roll` with `args` and parse its standard output as one JSON document.
fn roll_json(args: &[&str]) -> (Value, bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_roll"))
        .args(args)
        .arg("--json")
        .env("SIMS", "2000")
        .output()
        .expect("roll runs");
    let doc = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    (doc, output.status.success())
}

#[test]
fn roll_lists_every_die_and_the_chosen_attempt() {
    let (doc, ok) = roll_json(&["4d6kh3+2"]);
    assert!(ok);
    assert_eq!(doc["mode"], "roll");
    assert_eq!(doc["expression"], "4d6kh3+2");
    assert_eq!(doc["flat_bonus"], 2);
    assert_eq!(doc["chosen"], 0);
    let attempts = doc["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    let dice = attempts[0]["dice"].as_array().unwrap();
    assert_eq!(dice.len(), 4);
    let kept: Vec<i64> = dice
        .iter()
        .filter(|d| d["kept"] == true)
        .map(|d| d["value"].as_i64().unwrap())
        .collect();
    assert_eq!(kept.len(), 3);
    let total = kept.iter().sum::<i64>() + 2;
    assert_eq!(doc["total"], total);
    assert_eq!(attempts[0]["total"], total);
    assert!(doc.get("stats").is_none(), "stats only with --stats");
}

#[test]
fn advantage_has_two_attempts() {
    let (doc, _) = roll_json(&["adv", "d20+5", "--stats"]);
    let attempts = doc["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    let chosen = usize::try_from(doc["chosen"].as_u64().unwrap()).unwrap();
    assert_eq!(attempts[chosen]["total"], doc["total"]);
    assert_eq!(doc["stats"]["min"], 6);
    assert_eq!(doc["stats"]["max"], 25);
}

#[test]
fn distribution_rows_are_in_total_order() {
    let (doc, _) = roll_json(&["2d6", "--dist"]);
    assert_eq!(doc["mode"], "distribution");
    assert_eq!(doc["simulations"], 2000);
    let rows = doc["distribution"].as_array().unwrap();
    let totals: Vec<i64> = rows.iter().map(|r| r["total"].as_i64().unwrap()).collect();
    let mut sorted = totals.clone();
    sorted.sort_unstable();
    assert_eq!(totals, sorted);
    let counted: u64 = rows.iter().map(|r| r["count"].as_u64().unwrap()).sum();
    assert_eq!(counted, 2000);
}

#[test]
fn exact_and_simulated_probabilities() {
    let (doc, _) = roll_json(&["d20", "--prob-ge", "15"]);
    assert_eq!(doc["mode"], "probability");
    assert_eq!(
        doc["query"],
        serde_json::json!({ "operator": ">=", "value": 15 })
    );
    assert_eq!(doc["probability"], 0.3);
    assert_eq!(doc["exact"], true);
    assert!(doc.get("simulations").is_none());

    let (doc, _) = roll_json(&["2d6", "--prob-range", "3..5"]);
    assert_eq!(
        doc["query"],
        serde_json::json!({ "operator": "in", "min": 3, "max": 5 })
    );
    assert_eq!(doc["probability"], 0.25);

    let (doc, _) = roll_json(&["adv", "d20", "--prob-ge", "15"]);
    assert_eq!(doc["exact"], false);
    assert_eq!(doc["simulations"], 2000);
}

#[test]
fn a_bad_expression_is_a_json_error_and_fails() {
    let (doc, ok) = roll_json(&["2x9"]);
    assert!(!ok);
    assert!(doc["error"].as_str().unwrap().contains("2x9"));
}
