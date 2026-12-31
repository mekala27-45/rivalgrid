//! Deterministic text, Markdown, HTML, and JSON reports.
//! HTML escapes every dataset field and ships no scripts.

use crate::analyze::{Analysis, Class, FeatureRow};
use crate::json::Json;
use crate::model::Status;

fn money(value: Option<f64>) -> String {
    match value {
        Some(price) => format!("${:.0}", price),
        None => "n/a".to_string(),
    }
}

fn status_mark(status: Status) -> &'static str {
    match status {
        Status::Full => "full",
        Status::Partial => "partial",
        Status::Addon => "add-on",
        Status::Missing => "missing",
        Status::Unknown => "unknown",
    }
}

pub fn text_report(analysis: &Analysis) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "rivalgrid competitor matrix for {} (as of {})\n",
        analysis.home,
        if analysis.as_of.is_empty() {
            "undated"
        } else {
            &analysis.as_of
        }
    ));
    out.push_str(&format!(
        "{} products, {} features\n{}\n\n",
        analysis.product_count, analysis.feature_count, analysis.verdict
    ));

    out.push_str("Coverage and pricing\n");
    for score in &analysis.scores {
        out.push_str(&format!(
            "- {}{}: raw {:.1} percent, verified {:.1} percent, mean confidence {:.2}, known {:.1} percent, entry {}, value index {}\n",
            score.name,
            if score.home { " (home)" } else { "" },
            score.raw_coverage,
            score.verified_coverage,
            score.mean_confidence,
            score.known_share,
            money(score.entry_price),
            score
                .value_index
                .map(|v| format!("{:.1}", v))
                .unwrap_or_else(|| "n/a".to_string())
        ));
    }
    out.push_str(&format!(
        "Home entry {}, rival median entry {}, home premium {}\n",
        money(analysis.pricing.home_entry),
        money(analysis.pricing.rival_median_entry),
        analysis
            .pricing
            .home_premium_pct
            .map(|v| format!("{:.1} percent", v))
            .unwrap_or_else(|| "n/a".to_string())
    ));
    for flag in &analysis.pricing.flags {
        out.push_str(&format!("- {}\n", flag));
    }

    out.push_str("\nGaps by priority\n");
    if analysis.gaps.is_empty() {
        out.push_str("- none\n");
    }
    for row in &analysis.gaps {
        out.push_str(&format!(
            "- {} [{}] priority {:.1}, per effort {:.1}, home {}, best rival {} ({}), {:.0} percent of rivals full, weighted demand {:.0} percent\n",
            row.feature,
            row.class.label(),
            row.gap_priority,
            row.priority_per_effort,
            status_mark(row.home_status),
            status_mark(row.best_rival_status),
            row.best_rivals.join(", "),
            row.rival_full_share,
            row.weighted_demand
        ));
    }

    out.push_str("\nDifferentiators\n");
    if analysis.differentiators.is_empty() {
        out.push_str("- none\n");
    }
    for row in &analysis.differentiators {
        out.push_str(&format!(
            "- {}{} in {}, importance {:.0} of 5, weighted demand {:.0} percent\n",
            row.feature,
            if row.unique { " (unique)" } else { "" },
            row.category,
            row.importance,
            row.weighted_demand
        ));
    }

    out.push_str("\nWhitespace\n");
    if analysis.whitespace.is_empty() {
        out.push_str("- none\n");
    }
    for row in &analysis.whitespace {
        out.push_str(&format!(
            "- {} in {}, importance {:.0} of 5, best rival {}\n",
            row.feature,
            row.category,
            row.importance,
            status_mark(row.best_rival_status)
        ));
    }

    out.push_str("\nSegment fit\n");
    for segment in &analysis.segments {
        out.push_str(&format!(
            "- {}: winner {}, {} {:.1} percent at rank {}, leader gap {:.1} points\n",
            segment.segment,
            segment.winner,
            analysis.home,
            segment.home_score,
            segment.home_rank,
            segment.leader_gap
        ));
    }

    out.push_str("\nCategory position\n");
    for category in &analysis.categories {
        out.push_str(&format!(
            "- {}: home {:.1} percent, best rival {:.1} percent, field average {:.1} percent, lead {:.1} points\n",
            category.category,
            category.home_score,
            category.best_rival_score,
            category.field_average,
            category.lead
        ));
    }

    out.push_str("\nRoadmap implications\n");
    for item in &analysis.roadmap {
        out.push_str(&format!(
            "- [{}] {}: {} (priority {:.1}, effort {:.0}) {}\n",
            item.horizon, item.action, item.feature, item.priority, item.effort, item.reason
        ));
    }

    out.push_str(&format!(
        "\nEvidence: {} of {} cells recorded, {} known, {} without a source, {} low confidence, {} stale\n",
        analysis.evidence.recorded_cells,
        analysis.evidence.expected_cells,
        analysis.evidence.known_cells,
        analysis.evidence.missing_source,
        analysis.evidence.low_confidence.len(),
        analysis.evidence.stale.len()
    ));
    for item in analysis.evidence.verify_queue.iter().take(8) {
        out.push_str(&format!(
            "- verify {} / {} confidence {:.2}, source {}, observed {}\n",
            item.product,
            item.feature,
            item.confidence,
            if item.source.is_empty() {
                "none"
            } else {
                &item.source
            },
            if item.observed.is_empty() {
                "undated"
            } else {
                &item.observed
            }
        ));
    }
    out
}

fn row_line(row: &FeatureRow) -> String {
    format!(
        "| {} | {} | {:.0} | {} | {} | {} | {:.1} |",
        row.feature,
        row.category,
        row.importance,
        status_mark(row.home_status),
        status_mark(row.best_rival_status),
        row.class.label(),
        row.gap_priority
    )
}

pub fn markdown_report(analysis: &Analysis) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Competitor matrix for {}\n\nAs of {}. {}\n\n",
        analysis.home,
        if analysis.as_of.is_empty() {
            "undated"
        } else {
            &analysis.as_of
        },
        analysis.verdict
    ));
    out.push_str("## Coverage and pricing\n\n");
    out.push_str("| Product | Raw coverage | Verified coverage | Mean confidence | Entry price | Value index |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: |\n");
    for score in &analysis.scores {
        out.push_str(&format!(
            "| {}{} | {:.1}% | {:.1}% | {:.2} | {} | {} |\n",
            score.name,
            if score.home { " (home)" } else { "" },
            score.raw_coverage,
            score.verified_coverage,
            score.mean_confidence,
            money(score.entry_price),
            score
                .value_index
                .map(|v| format!("{:.1}", v))
                .unwrap_or_else(|| "n/a".to_string())
        ));
    }
    for flag in &analysis.pricing.flags {
        out.push_str(&format!("\n- {}", flag));
    }
    out.push_str("\n\n## Feature matrix\n\n");
    out.push_str("| Feature | Category | Importance | Home | Best rival | Class | Gap priority |\n");
    out.push_str("| --- | --- | ---: | --- | --- | --- | ---: |\n");
    for row in &analysis.rows {
        out.push_str(&row_line(row));
        out.push('\n');
    }
    out.push_str("\n## Segment fit\n\n");
    for segment in &analysis.segments {
        out.push_str(&format!(
            "- **{}**: winner {}, {} at {:.1}% (rank {}, leader gap {:.1} points)\n",
            segment.segment,
            segment.winner,
            analysis.home,
            segment.home_score,
            segment.home_rank,
            segment.leader_gap
        ));
    }
    out.push_str("\n## Roadmap implications\n\n");
    for item in &analysis.roadmap {
        out.push_str(&format!(
            "- **{} / {}**: {} (priority {:.1}, effort {:.0}). {}\n",
            item.horizon, item.action, item.feature, item.priority, item.effort, item.reason
        ));
    }
    out.push_str(&format!(
        "\n## Evidence\n\n{} of {} cells recorded, {} known, {} low confidence, {} stale.\n",
        analysis.evidence.recorded_cells,
        analysis.evidence.expected_cells,
        analysis.evidence.known_cells,
        analysis.evidence.low_confidence.len(),
        analysis.evidence.stale.len()
    ));
    out
}

pub fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn html_report(analysis: &Analysis) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str(&format!(
        "<title>Competitor matrix for {}</title>\n",
        escape_html(&analysis.home)
    ));
    out.push_str("<style>body{font-family:system-ui,sans-serif;margin:2rem;line-height:1.5;color:#17202b}table{border-collapse:collapse;margin:1rem 0}th,td{border:1px solid #c9d2dc;padding:.4rem .7rem;text-align:left}.critical{color:#b42318;font-weight:700}.diff{color:#027a48;font-weight:700}</style>\n</head>\n<body>\n");
    out.push_str(&format!(
        "<h1>Competitor matrix for {}</h1>\n<p>{}</p>\n",
        escape_html(&analysis.home),
        escape_html(&analysis.verdict)
    ));
    out.push_str("<h2>Coverage and pricing</h2>\n<table>\n<tr><th>Product</th><th>Raw</th><th>Verified</th><th>Entry</th></tr>\n");
    for score in &analysis.scores {
        out.push_str(&format!(
            "<tr><td>{}{}</td><td>{:.1}%</td><td>{:.1}%</td><td>{}</td></tr>\n",
            escape_html(&score.name),
            if score.home { " (home)" } else { "" },
            score.raw_coverage,
            score.verified_coverage,
            money(score.entry_price)
        ));
    }
    out.push_str("</table>\n<h2>Feature matrix</h2>\n<table>\n<tr><th>Feature</th><th>Category</th><th>Home</th><th>Best rival</th><th>Class</th><th>Priority</th></tr>\n");
    for row in &analysis.rows {
        let class_attr = match row.class {
            Class::CriticalGap => " class=\"critical\"",
            Class::Differentiator => " class=\"diff\"",
            _ => "",
        };
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td{}>{}</td><td>{:.1}</td></tr>\n",
            escape_html(&row.feature),
            escape_html(&row.category),
            status_mark(row.home_status),
            status_mark(row.best_rival_status),
            class_attr,
            row.class.label(),
            row.gap_priority
        ));
    }
    out.push_str("</table>\n<h2>Roadmap implications</h2>\n<ul>\n");
    for item in &analysis.roadmap {
        out.push_str(&format!(
            "<li><strong>{} / {}</strong>: {} (priority {:.1}). {}</li>\n",
            escape_html(&item.horizon),
            escape_html(&item.action),
            escape_html(&item.feature),
            item.priority,
            escape_html(&item.reason)
        ));
    }
    out.push_str("</ul>\n</body>\n</html>\n");
    out
}

fn num(value: f64) -> Json {
    Json::Num(value)
}

fn opt_num(value: Option<f64>) -> Json {
    value.map(Json::Num).unwrap_or(Json::Null)
}

fn text(value: &str) -> Json {
    Json::Str(value.to_string())
}

pub fn json_report(analysis: &Analysis) -> String {
    let scores = Json::Arr(
        analysis
            .scores
            .iter()
            .map(|score| {
                Json::Obj(vec![
                    ("name".into(), text(&score.name)),
                    ("home".into(), Json::Bool(score.home)),
                    ("raw_coverage".into(), num(score.raw_coverage)),
                    ("verified_coverage".into(), num(score.verified_coverage)),
                    ("mean_confidence".into(), num(score.mean_confidence)),
                    ("known_share".into(), num(score.known_share)),
                    ("entry_price".into(), opt_num(score.entry_price)),
                    ("value_index".into(), opt_num(score.value_index)),
                ])
            })
            .collect(),
    );
    let rows = Json::Arr(
        analysis
            .rows
            .iter()
            .map(|row| {
                Json::Obj(vec![
                    ("feature".into(), text(&row.feature)),
                    ("category".into(), text(&row.category)),
                    ("importance".into(), num(row.importance)),
                    ("home_status".into(), text(status_mark(row.home_status))),
                    (
                        "best_rival_status".into(),
                        text(status_mark(row.best_rival_status)),
                    ),
                    (
                        "best_rivals".into(),
                        Json::Arr(row.best_rivals.iter().map(|name| text(name)).collect()),
                    ),
                    ("class".into(), text(row.class.label())),
                    ("unique".into(), Json::Bool(row.unique)),
                    ("gap_priority".into(), num(row.gap_priority)),
                    ("rival_full_share".into(), num(row.rival_full_share)),
                    ("weighted_demand".into(), num(row.weighted_demand)),
                ])
            })
            .collect(),
    );
    let segments = Json::Arr(
        analysis
            .segments
            .iter()
            .map(|segment| {
                Json::Obj(vec![
                    ("segment".into(), text(&segment.segment)),
                    ("winner".into(), text(&segment.winner)),
                    ("home_score".into(), num(segment.home_score)),
                    ("home_rank".into(), num(segment.home_rank as f64)),
                    ("leader_gap".into(), num(segment.leader_gap)),
                    (
                        "scores".into(),
                        Json::Arr(
                            segment
                                .scores
                                .iter()
                                .map(|(name, score)| {
                                    Json::Obj(vec![
                                        ("product".into(), text(name)),
                                        ("score".into(), num(*score)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    );
    let roadmap = Json::Arr(
        analysis
            .roadmap
            .iter()
            .map(|item| {
                Json::Obj(vec![
                    ("feature".into(), text(&item.feature)),
                    ("horizon".into(), text(&item.horizon)),
                    ("action".into(), text(&item.action)),
                    ("priority".into(), num(item.priority)),
                    ("effort".into(), num(item.effort)),
                    ("reason".into(), text(&item.reason)),
                ])
            })
            .collect(),
    );
    Json::Obj(vec![
        ("home".into(), text(&analysis.home)),
        ("as_of".into(), text(&analysis.as_of)),
        ("verdict".into(), text(&analysis.verdict)),
        ("scores".into(), scores),
        ("features".into(), rows),
        ("segments".into(), segments),
        (
            "pricing".into(),
            Json::Obj(vec![
                ("home_entry".into(), opt_num(analysis.pricing.home_entry)),
                (
                    "rival_median_entry".into(),
                    opt_num(analysis.pricing.rival_median_entry),
                ),
                (
                    "home_premium_pct".into(),
                    opt_num(analysis.pricing.home_premium_pct),
                ),
                (
                    "flags".into(),
                    Json::Arr(
                        analysis
                            .pricing
                            .flags
                            .iter()
                            .map(|flag| text(flag))
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "evidence".into(),
            Json::Obj(vec![
                (
                    "expected_cells".into(),
                    num(analysis.evidence.expected_cells as f64),
                ),
                (
                    "recorded_cells".into(),
                    num(analysis.evidence.recorded_cells as f64),
                ),
                (
                    "known_cells".into(),
                    num(analysis.evidence.known_cells as f64),
                ),
                (
                    "low_confidence".into(),
                    num(analysis.evidence.low_confidence.len() as f64),
                ),
                ("stale".into(), num(analysis.evidence.stale.len() as f64)),
            ]),
        ),
        ("roadmap".into(), roadmap),
    ])
    .render()
}
