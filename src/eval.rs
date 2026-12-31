//! Labeled evaluation gates over the planted sample market and
//! small hand built datasets. Every gate states an exact expected
//! result, so a scoring change that moves a number fails loudly.

use crate::analyze::{analyze, Class, Config};
use crate::model::ingest;
use crate::report::{html_report, json_report, markdown_report, text_report};
use crate::sample::SAMPLE_JSON;

pub struct Gate {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

fn gate(name: &str, passed: bool, detail: String) -> Gate {
    Gate {
        name: name.to_string(),
        passed,
        detail,
    }
}

fn names(rows: &[crate::analyze::FeatureRow]) -> Vec<String> {
    let mut out: Vec<String> = rows.iter().map(|row| row.feature.clone()).collect();
    out.sort();
    out
}

pub fn run_eval() -> Vec<Gate> {
    let mut gates = Vec::new();
    let dataset = ingest(SAMPLE_JSON).expect("sample parses");
    let analysis = analyze(&dataset, &Config::default());
    let home = analysis
        .scores
        .iter()
        .find(|score| score.home)
        .expect("home scored");

    gates.push(gate(
        "sample shape",
        analysis.product_count == 5
            && analysis.feature_count == 16
            && analysis.evidence.recorded_cells == 80
            && analysis.evidence.known_cells == 80,
        format!(
            "{} products, {} features, {} cells",
            analysis.product_count, analysis.feature_count, analysis.evidence.recorded_cells
        ),
    ));
    gates.push(gate(
        "home coverage exact",
        (home.raw_coverage - 59.0).abs() < 0.05
            && (home.verified_coverage - 52.3).abs() < 0.05,
        format!(
            "raw {:.1}, verified {:.1}",
            home.raw_coverage, home.verified_coverage
        ),
    ));
    let critical: Vec<String> = names(
        &analysis
            .gaps
            .iter()
            .filter(|row| row.class == Class::CriticalGap)
            .cloned()
            .collect::<Vec<_>>(),
    );
    gates.push(gate(
        "critical gaps exact",
        critical == vec!["SSO SAML".to_string(), "Workflow automations".to_string()],
        format!("{:?}", critical),
    ));
    gates.push(gate(
        "top gap is SSO SAML",
        analysis
            .gaps
            .first()
            .map(|row| row.feature.as_str())
            == Some("SSO SAML"),
        format!(
            "top gap {} at {:.1}",
            analysis
                .gaps
                .first()
                .map(|row| row.feature.clone())
                .unwrap_or_default(),
            analysis.gaps.first().map(|row| row.gap_priority).unwrap_or(0.0)
        ),
    ));
    gates.push(gate(
        "differentiators exact",
        names(&analysis.differentiators)
            == vec!["Focus mode".to_string(), "Offline mobile".to_string()]
            && analysis.differentiators.iter().all(|row| row.unique),
        format!("{:?}", names(&analysis.differentiators)),
    ));
    gates.push(gate(
        "whitespace exact",
        names(&analysis.whitespace) == vec!["Resource forecasting".to_string()],
        format!("{:?}", names(&analysis.whitespace)),
    ));
    let enterprise = analysis
        .segments
        .iter()
        .find(|segment| segment.segment == "Enterprise");
    gates.push(gate(
        "enterprise winner is Taskly, home last",
        enterprise.map(|segment| segment.winner.as_str()) == Some("Taskly")
            && enterprise.map(|segment| segment.home_rank).unwrap_or(0) == 5,
        format!(
            "winner {}, home rank {}",
            enterprise.map(|s| s.winner.clone()).unwrap_or_default(),
            enterprise.map(|s| s.home_rank).unwrap_or(0)
        ),
    ));
    let small = analysis
        .segments
        .iter()
        .find(|segment| segment.segment == "Small teams");
    gates.push(gate(
        "small teams home leads",
        small.map(|segment| segment.winner.as_str()) == Some("Loopboard"),
        format!(
            "winner {}, home {:.1}",
            small.map(|s| s.winner.clone()).unwrap_or_default(),
            small.map(|s| s.home_score).unwrap_or(0.0)
        ),
    ));
    gates.push(gate(
        "pricing position exact",
        analysis.pricing.home_entry == Some(9.0)
            && analysis.pricing.rival_median_entry == Some(11.0)
            && analysis
                .pricing
                .home_premium_pct
                .map(|premium| (premium + 18.2).abs() < 0.05)
                .unwrap_or(false),
        format!(
            "home {:?}, median {:?}, premium {:?}",
            analysis.pricing.home_entry,
            analysis.pricing.rival_median_entry,
            analysis.pricing.home_premium_pct
        ),
    ));
    gates.push(gate(
        "evidence flags exact",
        analysis.evidence.low_confidence.len() == 4 && analysis.evidence.stale.len() == 2,
        format!(
            "{} low confidence, {} stale",
            analysis.evidence.low_confidence.len(),
            analysis.evidence.stale.len()
        ),
    ));
    gates.push(gate(
        "roadmap starts with critical gaps",
        analysis
            .roadmap
            .first()
            .map(|item| item.feature.as_str())
            == Some("SSO SAML")
            && analysis
                .roadmap
                .iter()
                .any(|item| item.action == "Market and defend" && item.feature == "Offline mobile"),
        format!(
            "first {}",
            analysis
                .roadmap
                .first()
                .map(|item| item.feature.clone())
                .unwrap_or_default()
        ),
    ));
    gates.push(gate(
        "reports deterministic",
        text_report(&analysis) == text_report(&analysis)
            && markdown_report(&analysis).contains("SSO SAML")
            && json_report(&analysis).contains("\"critical gap\"")
            && html_report(&analysis).contains("Offline mobile"),
        "text, markdown, html, and json render".to_string(),
    ));

    // Add-on prevalence should route to partner or integrate.
    let addon_dataset = ingest(
        r#"{
          "as_of": "2026-12-15",
          "products": [
            {"name": "Home", "home": true, "plans": [{"name": "Base", "monthly": 10}]},
            {"name": "Rival A", "plans": [{"name": "Base", "monthly": 12}]},
            {"name": "Rival B", "plans": [{"name": "Base", "monthly": 14}]}
          ],
          "features": [
            {"name": "Payments", "category": "Money", "importance": 4, "effort": 5},
            {"name": "Boards", "category": "Core", "importance": 5, "effort": 5}
          ],
          "cells": [
            {"product": "Home", "feature": "Payments", "status": "missing", "confidence": 0.9, "source": "help center", "observed": "2026-12-01"},
            {"product": "Rival A", "feature": "Payments", "status": "addon", "confidence": 0.9, "source": "pricing page", "observed": "2026-12-01"},
            {"product": "Rival B", "feature": "Payments", "status": "addon", "confidence": 0.9, "source": "pricing page", "observed": "2026-12-01"},
            {"product": "Home", "feature": "Boards", "status": "full", "confidence": 0.9, "source": "help center", "observed": "2026-12-01"},
            {"product": "Rival A", "feature": "Boards", "status": "full", "confidence": 0.9, "source": "help center", "observed": "2026-12-01"},
            {"product": "Rival B", "feature": "Boards", "status": "partial", "confidence": 0.9, "source": "help center", "observed": "2026-12-01"}
          ]
        }"#,
    )
    .expect("addon dataset parses");
    let addon_analysis = analyze(&addon_dataset, &Config::default());
    gates.push(gate(
        "add-on gap routes to partner",
        addon_analysis.roadmap.iter().any(|item| {
            item.feature == "Payments" && item.action == "Partner or integrate"
        }),
        format!("{:?}", addon_analysis.roadmap),
    ));

    // Unknown evidence must not be called parity.
    let unknown_dataset = ingest(
        "product,home,feature,category,importance,effort,status,confidence,source,observed\n\
         Home,true,Boards,Core,5,5,full,0.9,help center,2026-12-01\n\
         Rival,false,Boards,Core,5,5,unknown,0.2,,2026-12-01\n",
    )
    .expect("csv dataset parses");
    let unknown_analysis = analyze(&unknown_dataset, &Config::default());
    gates.push(gate(
        "csv ingest and unknown class",
        unknown_analysis.rows.len() == 1
            && unknown_analysis.rows[0].class == Class::Unknown
            && unknown_analysis
                .roadmap
                .iter()
                .any(|item| item.action == "Verify evidence"),
        format!("class {}", unknown_analysis.rows[0].class.label()),
    ));

    // Refusals list every problem.
    let refused = ingest(
        r#"{
          "products": [
            {"name": "Home", "home": true, "plans": [{"name": "Base", "monthly": -5}]},
            {"name": "Other", "home": true}
          ],
          "features": [{"name": "Boards", "importance": 9}],
          "cells": [
            {"product": "Ghost", "feature": "Boards", "status": "full", "confidence": 1.5},
            {"product": "Home", "feature": "Boards", "status": "full", "confidence": 0.9},
            {"product": "Home", "feature": "Boards", "status": "partial", "confidence": 0.9}
          ]
        }"#,
    );
    let problem_count = refused.as_ref().map(|_| 0).unwrap_or_else(|p| p.len());
    gates.push(gate(
        "invalid dataset refused with all problems",
        problem_count >= 5,
        format!("{} problems listed", problem_count),
    ));

    // HTML escaping.
    let escape_dataset = ingest(
        r#"{
          "products": [
            {"name": "<Home>", "home": true},
            {"name": "Rival & Co"}
          ],
          "features": [{"name": "Boards <beta>", "importance": 3}],
          "cells": [
            {"product": "<Home>", "feature": "Boards <beta>", "status": "full", "confidence": 0.9},
            {"product": "Rival & Co", "feature": "Boards <beta>", "status": "missing", "confidence": 0.9}
          ]
        }"#,
    )
    .expect("escape dataset parses");
    let escape_html = html_report(&analyze(&escape_dataset, &Config::default()));
    gates.push(gate(
        "html escapes dataset fields",
        escape_html.contains("&lt;Home&gt;") && !escape_html.contains("<Home>"),
        "angle brackets escaped".to_string(),
    ));

    gates
}
