use rivalgrid::analyze::{analyze, Class, Config};
use rivalgrid::model::{date_days, ingest, Status};
use rivalgrid::report::{html_report, json_report, markdown_report, text_report};
use rivalgrid::sample::SAMPLE_JSON;

#[test]
fn sample_analysis_shape() {
    let dataset = ingest(SAMPLE_JSON).unwrap();
    let analysis = analyze(&dataset, &Config::default());
    assert_eq!(analysis.home, "Loopboard");
    assert_eq!(analysis.scores.len(), 5);
    assert_eq!(analysis.rows.len(), 16);
    assert_eq!(analysis.segments.len(), 3);
    let classes: Vec<Class> = analysis.rows.iter().map(|row| row.class).collect();
    assert_eq!(
        classes.iter().filter(|c| **c == Class::CriticalGap).count(),
        2
    );
    assert_eq!(
        classes.iter().filter(|c| **c == Class::Differentiator).count(),
        2
    );
    assert_eq!(
        classes.iter().filter(|c| **c == Class::Whitespace).count(),
        1
    );
}

#[test]
fn gaps_sorted_by_priority() {
    let dataset = ingest(SAMPLE_JSON).unwrap();
    let analysis = analyze(&dataset, &Config::default());
    for pair in analysis.gaps.windows(2) {
        assert!(pair[0].gap_priority >= pair[1].gap_priority);
    }
    assert_eq!(analysis.gaps[0].feature, "SSO SAML");
}

#[test]
fn verified_never_exceeds_raw() {
    let dataset = ingest(SAMPLE_JSON).unwrap();
    let analysis = analyze(&dataset, &Config::default());
    for score in &analysis.scores {
        assert!(score.verified_coverage <= score.raw_coverage + 0.05);
        assert!((0.0..=100.0).contains(&score.raw_coverage));
    }
}

#[test]
fn csv_example_ingests() {
    let csv = include_str!("../examples/matrix.csv");
    let dataset = ingest(csv).unwrap();
    assert_eq!(dataset.products.len(), 5);
    assert_eq!(dataset.features.len(), 6);
    assert_eq!(dataset.home().name, "Loopboard");
    let analysis = analyze(&dataset, &Config::default());
    assert_eq!(analysis.pricing.home_entry, Some(9.0));
}

#[test]
fn status_aliases_parse() {
    assert_eq!(Status::parse("yes"), Some(Status::Full));
    assert_eq!(Status::parse("beta"), Some(Status::Partial));
    assert_eq!(Status::parse("add-on"), Some(Status::Addon));
    assert_eq!(Status::parse("no"), Some(Status::Missing));
    assert_eq!(Status::parse("maybe"), None);
}

#[test]
fn date_validation() {
    assert!(date_days("2026-02-29").is_none());
    assert!(date_days("2024-02-29").is_some());
    assert_eq!(
        date_days("2026-12-15").unwrap() - date_days("2026-12-01").unwrap(),
        14
    );
    assert!(date_days("15-12-2026").is_none());
}

#[test]
fn refusal_collects_problems() {
    let problems = ingest(
        r#"{"products":[{"name":"A","home":true},{"name":"a","home":true}],
            "features":[{"name":"F","importance":0}],
            "cells":[{"product":"B","feature":"F","status":"full","confidence":2}]}"#,
    )
    .unwrap_err();
    assert!(problems.len() >= 4, "{:?}", problems);
}

#[test]
fn empty_and_garbage_refused() {
    assert!(ingest("").is_err());
    assert!(ingest("{not json").is_err());
    assert!(ingest("a,b,c\n1,2,3\n").is_err());
}

#[test]
fn reports_render_all_formats() {
    let dataset = ingest(SAMPLE_JSON).unwrap();
    let analysis = analyze(&dataset, &Config::default());
    assert!(text_report(&analysis).contains("SSO SAML"));
    assert!(markdown_report(&analysis).contains("| Loopboard (home) |"));
    assert!(html_report(&analysis).contains("<table>"));
    let json = json_report(&analysis);
    assert!(json.contains("\"home\": \"Loopboard\""));
    // Rendered JSON parses back with the crate parser.
    assert!(rivalgrid::json::parse(&json).is_ok());
}

#[test]
fn stale_threshold_is_configurable() {
    let dataset = ingest(SAMPLE_JSON).unwrap();
    let strict = analyze(
        &dataset,
        &Config {
            stale_days: 30,
            low_confidence: 0.6,
        },
    );
    let relaxed = analyze(
        &dataset,
        &Config {
            stale_days: 3650,
            low_confidence: 0.6,
        },
    );
    assert!(strict.evidence.stale.len() > relaxed.evidence.stale.len());
    assert_eq!(relaxed.evidence.stale.len(), 0);
}

#[test]
fn free_entry_plan_flagged() {
    let dataset = ingest(
        r#"{"products":[{"name":"Home","home":true,"plans":[{"name":"Free","monthly":0}]},
                        {"name":"Rival","plans":[{"name":"Base","monthly":20}]}],
            "features":[{"name":"Boards","importance":5}],
            "cells":[{"product":"Home","feature":"Boards","status":"full","confidence":0.9},
                     {"product":"Rival","feature":"Boards","status":"partial","confidence":0.9}]}"#,
    )
    .unwrap();
    let analysis = analyze(&dataset, &Config::default());
    assert!(analysis
        .pricing
        .flags
        .iter()
        .any(|flag| flag.contains("free entry plan")));
    let home = analysis.scores.iter().find(|s| s.home).unwrap();
    assert_eq!(home.value_index, None);
}
