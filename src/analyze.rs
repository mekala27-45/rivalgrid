//! Scoring: coverage, pricing, parity and gaps, segment fit,
//! evidence quality, positioning, and roadmap implications.
//!
//! Two coverage numbers run through every report. Raw coverage
//! weights each feature by importance and counts full as 1, add-on
//! as 0.7, partial as 0.5, missing and unknown as 0. Verified
//! coverage multiplies each cell by its evidence confidence, so a
//! claim nobody has checked cannot carry a positioning argument.

use crate::model::{date_days, Dataset, Status};

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub stale_days: i64,
    pub low_confidence: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            stale_days: 180,
            low_confidence: 0.6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProductScore {
    pub name: String,
    pub home: bool,
    pub raw_coverage: f64,
    pub verified_coverage: f64,
    pub mean_confidence: f64,
    pub known_share: f64,
    pub full: usize,
    pub partial: usize,
    pub addon: usize,
    pub missing: usize,
    pub unknown: usize,
    pub category_scores: Vec<(String, f64)>,
    pub entry_price: Option<f64>,
    pub top_price: Option<f64>,
    pub best_annual_discount: Option<f64>,
    pub value_index: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Differentiator,
    Parity,
    Gap,
    CriticalGap,
    Whitespace,
    Unknown,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Class::Differentiator => "differentiator",
            Class::Parity => "parity",
            Class::Gap => "gap",
            Class::CriticalGap => "critical gap",
            Class::Whitespace => "whitespace",
            Class::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeatureRow {
    pub feature: String,
    pub category: String,
    pub importance: f64,
    pub effort: f64,
    pub home_status: Status,
    pub best_rival_status: Status,
    pub best_rivals: Vec<String>,
    pub rival_full_share: f64,
    pub rival_present_share: f64,
    pub addon_share: f64,
    pub class: Class,
    pub unique: bool,
    pub gap_priority: f64,
    pub priority_per_effort: f64,
    pub weighted_demand: f64,
    pub statuses: Vec<(String, Status)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentFit {
    pub segment: String,
    pub weight: f64,
    pub scores: Vec<(String, f64)>,
    pub winner: String,
    pub home_score: f64,
    pub home_rank: usize,
    pub leader_gap: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pricing {
    pub home_entry: Option<f64>,
    pub rival_median_entry: Option<f64>,
    pub home_premium_pct: Option<f64>,
    pub cheapest: Option<String>,
    pub value_leader: Option<String>,
    pub flags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceItem {
    pub product: String,
    pub feature: String,
    pub confidence: f64,
    pub source: String,
    pub observed: String,
    pub age_days: Option<i64>,
    pub urgency: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub expected_cells: usize,
    pub recorded_cells: usize,
    pub known_cells: usize,
    pub missing_source: usize,
    pub low_confidence: Vec<EvidenceItem>,
    pub stale: Vec<EvidenceItem>,
    pub verify_queue: Vec<EvidenceItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CategoryPosition {
    pub category: String,
    pub home_score: f64,
    pub best_rival_score: f64,
    pub field_average: f64,
    pub mean_importance: f64,
    pub lead: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoadmapItem {
    pub feature: String,
    pub horizon: String,
    pub action: String,
    pub priority: f64,
    pub effort: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    pub as_of: String,
    pub home: String,
    pub product_count: usize,
    pub feature_count: usize,
    pub scores: Vec<ProductScore>,
    pub rows: Vec<FeatureRow>,
    pub gaps: Vec<FeatureRow>,
    pub differentiators: Vec<FeatureRow>,
    pub whitespace: Vec<FeatureRow>,
    pub segments: Vec<SegmentFit>,
    pub pricing: Pricing,
    pub evidence: Evidence,
    pub categories: Vec<CategoryPosition>,
    pub roadmap: Vec<RoadmapItem>,
    pub verdict: String,
}

pub fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn weighted_coverage(dataset: &Dataset, product: &str, verified: bool) -> f64 {
    let mut earned = 0.0;
    let mut possible = 0.0;
    for feature in &dataset.features {
        possible += feature.importance;
        if let Some(cell) = dataset.cell(product, &feature.name) {
            let factor = if verified { cell.confidence } else { 1.0 };
            earned += feature.importance * cell.status.value() * factor;
        }
    }
    if possible == 0.0 {
        0.0
    } else {
        round1(100.0 * earned / possible)
    }
}

fn category_coverage(dataset: &Dataset, product: &str, category: &str) -> f64 {
    let mut earned = 0.0;
    let mut possible = 0.0;
    for feature in dataset
        .features
        .iter()
        .filter(|f| f.category.eq_ignore_ascii_case(category))
    {
        possible += feature.importance;
        earned += feature.importance * dataset.status_of(product, &feature.name).value();
    }
    if possible == 0.0 {
        0.0
    } else {
        round1(100.0 * earned / possible)
    }
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some((values[mid - 1] + values[mid]) / 2.0)
    }
}

fn product_scores(dataset: &Dataset) -> Vec<ProductScore> {
    let categories = dataset.categories();
    dataset
        .products
        .iter()
        .map(|product| {
            let (mut full, mut partial, mut addon, mut missing, mut unknown) = (0, 0, 0, 0, 0);
            let mut confidence_sum = 0.0;
            let mut confidence_count = 0usize;
            for feature in &dataset.features {
                match dataset.cell(&product.name, &feature.name) {
                    Some(cell) => {
                        match cell.status {
                            Status::Full => full += 1,
                            Status::Partial => partial += 1,
                            Status::Addon => addon += 1,
                            Status::Missing => missing += 1,
                            Status::Unknown => unknown += 1,
                        }
                        if cell.status != Status::Unknown {
                            confidence_sum += cell.confidence;
                            confidence_count += 1;
                        }
                    }
                    None => unknown += 1,
                }
            }
            let entry_price = product
                .plans
                .iter()
                .map(|p| p.monthly)
                .fold(None::<f64>, |acc, price| {
                    Some(acc.map_or(price, |current| current.min(price)))
                });
            let top_price = product
                .plans
                .iter()
                .map(|p| p.monthly)
                .fold(None::<f64>, |acc, price| {
                    Some(acc.map_or(price, |current| current.max(price)))
                });
            let best_annual_discount = product
                .plans
                .iter()
                .filter_map(|plan| match plan.annual_monthly {
                    Some(annual) if plan.monthly > 0.0 => {
                        Some(round1(100.0 * (1.0 - annual / plan.monthly)))
                    }
                    _ => None,
                })
                .fold(None::<f64>, |acc, discount| {
                    Some(acc.map_or(discount, |current| current.max(discount)))
                });
            let verified = weighted_coverage(dataset, &product.name, true);
            let value_index = match entry_price {
                Some(price) if price > 0.0 => Some(round1(verified / price)),
                _ => None,
            };
            ProductScore {
                name: product.name.clone(),
                home: product.home,
                raw_coverage: weighted_coverage(dataset, &product.name, false),
                verified_coverage: verified,
                mean_confidence: if confidence_count == 0 {
                    0.0
                } else {
                    round1(100.0 * confidence_sum / confidence_count as f64) / 100.0
                },
                known_share: round1(
                    100.0 * (dataset.features.len() - unknown) as f64
                        / dataset.features.len().max(1) as f64,
                ),
                full,
                partial,
                addon,
                missing,
                unknown,
                category_scores: categories
                    .iter()
                    .map(|category| {
                        (
                            category.clone(),
                            category_coverage(dataset, &product.name, category),
                        )
                    })
                    .collect(),
                entry_price,
                top_price,
                best_annual_discount,
                value_index,
            }
        })
        .collect()
}

fn feature_rows(dataset: &Dataset) -> Vec<FeatureRow> {
    let home = dataset.home().name.clone();
    let rivals = dataset.rivals();
    let total_weight: f64 = dataset.segments.iter().map(|s| s.weight).sum();
    dataset
        .features
        .iter()
        .map(|feature| {
            let home_status = dataset.status_of(&home, &feature.name);
            let rival_statuses: Vec<(&str, Status)> = rivals
                .iter()
                .map(|rival| {
                    (
                        rival.name.as_str(),
                        dataset.status_of(&rival.name, &feature.name),
                    )
                })
                .collect();
            let known_rivals: Vec<(&str, Status)> = rival_statuses
                .iter()
                .copied()
                .filter(|(_, status)| *status != Status::Unknown)
                .collect();
            let best_value = known_rivals
                .iter()
                .map(|(_, status)| status.value())
                .fold(0.0_f64, f64::max);
            let best_rival_status = known_rivals
                .iter()
                .find(|(_, status)| (status.value() - best_value).abs() < f64::EPSILON)
                .map(|(_, status)| *status)
                .unwrap_or(Status::Unknown);
            let best_rivals: Vec<String> = known_rivals
                .iter()
                .filter(|(_, status)| (status.value() - best_value).abs() < f64::EPSILON)
                .map(|(name, _)| name.to_string())
                .collect();
            let rival_count = rivals.len().max(1) as f64;
            let full_share =
                rival_statuses.iter().filter(|(_, s)| *s == Status::Full).count() as f64
                    / rival_count;
            let present_share = rival_statuses
                .iter()
                .filter(|(_, s)| s.value() >= 0.5)
                .count() as f64
                / rival_count;
            let addon_share =
                rival_statuses.iter().filter(|(_, s)| *s == Status::Addon).count() as f64
                    / rival_count;
            let weighted_demand = if total_weight > 0.0 {
                dataset
                    .segments
                    .iter()
                    .map(|segment| segment.weight * feature.demand_for(&segment.name))
                    .sum::<f64>()
                    / total_weight
            } else {
                0.6
            };
            let home_value = home_status.value();
            let delta = best_value - home_value;
            let class = if home_status == Status::Unknown || known_rivals.is_empty() {
                Class::Unknown
            } else if home_status == Status::Full && home_value - best_value >= 0.25 {
                Class::Differentiator
            } else if delta >= 0.5 && feature.importance >= 4.0 && full_share >= 0.5 {
                Class::CriticalGap
            } else if home_value <= 0.5 && best_value <= 0.5 && feature.importance >= 3.5 {
                Class::Whitespace
            } else if delta >= 0.25 {
                Class::Gap
            } else {
                Class::Parity
            };
            let best_confidence = best_rivals
                .iter()
                .filter_map(|name| dataset.cell(name, &feature.name))
                .map(|cell| cell.confidence)
                .fold(0.0_f64, f64::max);
            let gap_priority = if matches!(class, Class::Gap | Class::CriticalGap) {
                round1(
                    100.0
                        * (feature.importance / 5.0)
                        * delta
                        * (0.4 + 0.6 * present_share)
                        * (0.5 + 0.5 * weighted_demand)
                        * (0.5 + 0.5 * best_confidence),
                )
            } else {
                0.0
            };
            FeatureRow {
                feature: feature.name.clone(),
                category: feature.category.clone(),
                importance: feature.importance,
                effort: feature.effort,
                home_status,
                best_rival_status,
                best_rivals,
                rival_full_share: round1(100.0 * full_share),
                rival_present_share: round1(100.0 * present_share),
                addon_share: round1(100.0 * addon_share),
                class,
                unique: home_status == Status::Full && full_share == 0.0,
                gap_priority,
                priority_per_effort: round1(gap_priority / feature.effort.max(0.1)),
                weighted_demand: round1(100.0 * weighted_demand),
                statuses: dataset
                    .products
                    .iter()
                    .map(|product| {
                        (
                            product.name.clone(),
                            dataset.status_of(&product.name, &feature.name),
                        )
                    })
                    .collect(),
            }
        })
        .collect()
}

fn segment_fits(dataset: &Dataset) -> Vec<SegmentFit> {
    let home = dataset.home().name.clone();
    dataset
        .segments
        .iter()
        .map(|segment| {
            let mut scores: Vec<(String, f64)> = dataset
                .products
                .iter()
                .map(|product| {
                    let mut earned = 0.0;
                    let mut possible = 0.0;
                    for feature in &dataset.features {
                        let weight = feature.importance * feature.demand_for(&segment.name);
                        possible += weight;
                        earned +=
                            weight * dataset.status_of(&product.name, &feature.name).value();
                    }
                    let score = if possible == 0.0 {
                        0.0
                    } else {
                        round1(100.0 * earned / possible)
                    };
                    (product.name.clone(), score)
                })
                .collect();
            scores.sort_by(|a, b| {
                b.1.partial_cmp(&a.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.0.cmp(&b.0))
            });
            let winner = scores
                .first()
                .map(|(name, _)| name.clone())
                .unwrap_or_default();
            let home_score = scores
                .iter()
                .find(|(name, _)| *name == home)
                .map(|(_, score)| *score)
                .unwrap_or(0.0);
            let home_rank = scores
                .iter()
                .position(|(name, _)| *name == home)
                .map(|index| index + 1)
                .unwrap_or(0);
            let leader_gap = round1(
                scores.first().map(|(_, score)| *score).unwrap_or(0.0) - home_score,
            );
            SegmentFit {
                segment: segment.name.clone(),
                weight: segment.weight,
                scores,
                winner,
                home_score,
                home_rank,
                leader_gap,
            }
        })
        .collect()
}

fn pricing(dataset: &Dataset, scores: &[ProductScore]) -> Pricing {
    let home_score = scores.iter().find(|s| s.home);
    let home_entry = home_score.and_then(|s| s.entry_price);
    let mut rival_entries: Vec<f64> = scores
        .iter()
        .filter(|s| !s.home)
        .filter_map(|s| s.entry_price)
        .collect();
    let rival_median_entry = median(&mut rival_entries).map(round1);
    let home_premium_pct = match (home_entry, rival_median_entry) {
        (Some(home), Some(median)) if median > 0.0 => {
            Some(round1(100.0 * (home / median - 1.0)))
        }
        _ => None,
    };
    let cheapest = scores
        .iter()
        .filter_map(|s| s.entry_price.map(|price| (s.name.clone(), price)))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(name, _)| name);
    let value_leader = scores
        .iter()
        .filter_map(|s| s.value_index.map(|value| (s.name.clone(), value)))
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(name, _)| name);

    let mut flags = Vec::new();
    if let (Some(premium), Some(home)) = (home_premium_pct, home_score) {
        let leader_coverage = scores
            .iter()
            .map(|s| s.verified_coverage)
            .fold(0.0_f64, f64::max);
        if premium > 25.0 && home.verified_coverage < leader_coverage {
            flags.push(format!(
                "{} entry price sits {:.1} percent above the rival median while verified coverage trails the leader. Expect price pressure in deals.",
                home.name, premium
            ));
        }
        if premium < -10.0 && home.verified_coverage >= leader_coverage - 5.0 {
            flags.push(format!(
                "{} undercuts the rival median entry price by {:.1} percent with near leader coverage. There is room to test a higher entry price.",
                home.name, -premium
            ));
        }
    }
    if let Some(leader) = &value_leader {
        if let Some(home) = home_score {
            if *leader == home.name {
                flags.push(format!(
                    "{} leads on verified coverage per entry dollar. Lead with value in comparisons.",
                    home.name
                ));
            }
        }
    }
    for score in scores {
        if score.entry_price == Some(0.0) {
            flags.push(format!(
                "{} has a free entry plan. Compare paid tiers before drawing price conclusions.",
                score.name
            ));
        }
        if score.entry_price.is_none() {
            flags.push(format!(
                "{} publishes no plan prices in this dataset. Pricing position is unknown.",
                score.name
            ));
        }
    }
    let _ = dataset;
    Pricing {
        home_entry,
        rival_median_entry,
        home_premium_pct,
        cheapest,
        value_leader,
        flags,
    }
}

fn evidence(dataset: &Dataset, config: &Config) -> Evidence {
    let as_of_days = date_days(&dataset.as_of);
    let importance_of = |feature: &str| {
        dataset
            .features
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(feature))
            .map(|f| f.importance)
            .unwrap_or(3.0)
    };
    let mut low_confidence = Vec::new();
    let mut stale = Vec::new();
    let mut verify_queue = Vec::new();
    let mut known_cells = 0usize;
    let mut missing_source = 0usize;
    for cell in &dataset.cells {
        if cell.status == Status::Unknown {
            continue;
        }
        known_cells += 1;
        if cell.source.trim().is_empty() {
            missing_source += 1;
        }
        let age_days = match (as_of_days, date_days(&cell.observed)) {
            (Some(as_of), Some(observed)) => Some(as_of - observed),
            _ => None,
        };
        let is_stale = age_days.map(|age| age > config.stale_days).unwrap_or(false);
        let is_low = cell.confidence < config.low_confidence;
        if is_low || is_stale || cell.source.trim().is_empty() {
            let urgency = round1(
                importance_of(&cell.feature) * (1.0 - cell.confidence) * 10.0
                    + if is_stale { 10.0 } else { 0.0 }
                    + if cell.source.trim().is_empty() {
                        5.0
                    } else {
                        0.0
                    },
            );
            let item = EvidenceItem {
                product: cell.product.clone(),
                feature: cell.feature.clone(),
                confidence: cell.confidence,
                source: cell.source.clone(),
                observed: cell.observed.clone(),
                age_days,
                urgency,
            };
            if is_low {
                low_confidence.push(item.clone());
            }
            if is_stale {
                stale.push(item.clone());
            }
            verify_queue.push(item);
        }
    }
    let by_urgency = |a: &EvidenceItem, b: &EvidenceItem| {
        b.urgency
            .partial_cmp(&a.urgency)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.product.cmp(&b.product))
            .then_with(|| a.feature.cmp(&b.feature))
    };
    low_confidence.sort_by(by_urgency);
    stale.sort_by(by_urgency);
    verify_queue.sort_by(by_urgency);
    Evidence {
        expected_cells: dataset.products.len() * dataset.features.len(),
        recorded_cells: dataset.cells.len(),
        known_cells,
        missing_source,
        low_confidence,
        stale,
        verify_queue,
    }
}

fn category_positions(dataset: &Dataset, scores: &[ProductScore]) -> Vec<CategoryPosition> {
    dataset
        .categories()
        .iter()
        .map(|category| {
            let home_score = scores
                .iter()
                .find(|s| s.home)
                .and_then(|s| {
                    s.category_scores
                        .iter()
                        .find(|(name, _)| name == category)
                        .map(|(_, score)| *score)
                })
                .unwrap_or(0.0);
            let rival_scores: Vec<f64> = scores
                .iter()
                .filter(|s| !s.home)
                .filter_map(|s| {
                    s.category_scores
                        .iter()
                        .find(|(name, _)| name == category)
                        .map(|(_, score)| *score)
                })
                .collect();
            let best_rival_score = rival_scores.iter().copied().fold(0.0_f64, f64::max);
            let all_scores: Vec<f64> = scores
                .iter()
                .filter_map(|s| {
                    s.category_scores
                        .iter()
                        .find(|(name, _)| name == category)
                        .map(|(_, score)| *score)
                })
                .collect();
            let field_average = if all_scores.is_empty() {
                0.0
            } else {
                round1(all_scores.iter().sum::<f64>() / all_scores.len() as f64)
            };
            let category_features: Vec<f64> = dataset
                .features
                .iter()
                .filter(|f| f.category.eq_ignore_ascii_case(category))
                .map(|f| f.importance)
                .collect();
            let mean_importance = if category_features.is_empty() {
                0.0
            } else {
                round1(
                    category_features.iter().sum::<f64>() / category_features.len() as f64,
                )
            };
            CategoryPosition {
                category: category.clone(),
                home_score,
                best_rival_score,
                field_average,
                mean_importance,
                lead: round1(home_score - best_rival_score),
            }
        })
        .collect()
}

fn roadmap(rows: &[FeatureRow]) -> Vec<RoadmapItem> {
    let mut items: Vec<RoadmapItem> = Vec::new();
    for row in rows {
        match row.class {
            Class::CriticalGap | Class::Gap => {
                let horizon = if row.class == Class::CriticalGap || row.gap_priority >= 35.0 {
                    "Now"
                } else if row.gap_priority >= 18.0 {
                    "Next"
                } else {
                    "Later"
                };
                let action = if row.addon_share >= 50.0 {
                    "Partner or integrate"
                } else if row.gap_priority < 10.0 {
                    "Monitor"
                } else {
                    "Build"
                };
                items.push(RoadmapItem {
                    feature: row.feature.clone(),
                    horizon: horizon.to_string(),
                    action: action.to_string(),
                    priority: row.gap_priority,
                    effort: row.effort,
                    reason: format!(
                        "{} is {} at home while {} reach {} and {:.0} percent of rivals ship it in full.",
                        row.feature,
                        row.home_status.label(),
                        row.best_rivals.join(", "),
                        row.best_rival_status.label(),
                        row.rival_full_share
                    ),
                });
            }
            Class::Differentiator => items.push(RoadmapItem {
                feature: row.feature.clone(),
                horizon: "Now".to_string(),
                action: "Market and defend".to_string(),
                priority: round1(row.importance * 10.0),
                effort: row.effort,
                reason: format!(
                    "{} is full at home and no rival matches it in full. Put it in comparisons before rivals close it.",
                    row.feature
                ),
            }),
            Class::Whitespace => items.push(RoadmapItem {
                feature: row.feature.clone(),
                horizon: "Next".to_string(),
                action: "Explore".to_string(),
                priority: round1(row.importance * 6.0),
                effort: row.effort,
                reason: format!(
                    "Nobody ships {} in full and importance is {:.0} of 5. Validate demand before rivals claim the space.",
                    row.feature, row.importance
                ),
            }),
            Class::Unknown => items.push(RoadmapItem {
                feature: row.feature.clone(),
                horizon: "Now".to_string(),
                action: "Verify evidence".to_string(),
                priority: round1(row.importance * 4.0),
                effort: row.effort,
                reason: format!(
                    "Evidence for {} is incomplete, so parity cannot be called. Check sources before planning around it.",
                    row.feature
                ),
            }),
            Class::Parity => {}
        }
    }
    let horizon_rank = |horizon: &str| match horizon {
        "Now" => 0,
        "Next" => 1,
        _ => 2,
    };
    items.sort_by(|a, b| {
        horizon_rank(&a.horizon)
            .cmp(&horizon_rank(&b.horizon))
            .then_with(|| {
                b.priority
                    .partial_cmp(&a.priority)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.feature.cmp(&b.feature))
    });
    items
}

pub fn analyze(dataset: &Dataset, config: &Config) -> Analysis {
    let scores = product_scores(dataset);
    let rows = feature_rows(dataset);
    let mut gaps: Vec<FeatureRow> = rows
        .iter()
        .filter(|row| matches!(row.class, Class::Gap | Class::CriticalGap))
        .cloned()
        .collect();
    gaps.sort_by(|a, b| {
        b.gap_priority
            .partial_cmp(&a.gap_priority)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.feature.cmp(&b.feature))
    });
    let differentiators: Vec<FeatureRow> = rows
        .iter()
        .filter(|row| row.class == Class::Differentiator)
        .cloned()
        .collect();
    let whitespace: Vec<FeatureRow> = rows
        .iter()
        .filter(|row| row.class == Class::Whitespace)
        .cloned()
        .collect();
    let segments = segment_fits(dataset);
    let pricing = pricing(dataset, &scores);
    let evidence = evidence(dataset, config);
    let categories = category_positions(dataset, &scores);
    let roadmap = roadmap(&rows);

    let home = dataset.home().name.clone();
    let home_score = scores.iter().find(|s| s.home);
    let leader = scores
        .iter()
        .max_by(|a, b| {
            a.verified_coverage
                .partial_cmp(&b.verified_coverage)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let critical = gaps
        .iter()
        .filter(|row| row.class == Class::CriticalGap)
        .count();
    let verdict = match home_score {
        Some(score) => format!(
            "{} verified coverage is {:.1} percent against leader {}. {} critical gap{}, {} differentiator{}, {} whitespace opening{}.",
            home,
            score.verified_coverage,
            leader,
            critical,
            if critical == 1 { "" } else { "s" },
            differentiators.len(),
            if differentiators.len() == 1 { "" } else { "s" },
            whitespace.len(),
            if whitespace.len() == 1 { "" } else { "s" }
        ),
        None => "No home product scored.".to_string(),
    };

    Analysis {
        as_of: dataset.as_of.clone(),
        home,
        product_count: dataset.products.len(),
        feature_count: dataset.features.len(),
        scores,
        rows,
        gaps,
        differentiators,
        whitespace,
        segments,
        pricing,
        evidence,
        categories,
        roadmap,
        verdict,
    }
}
