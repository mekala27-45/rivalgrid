//! Dataset model, ingest, and validation.
//!
//! A dataset names one home product and its rivals, the features
//! being compared, the customer segments that care about them, and
//! one evidence cell per product and feature pair. Validation
//! collects every problem and refuses the file. Nothing is dropped
//! quietly and no status is invented for a missing cell: a missing
//! cell reads as unknown.

use crate::json::{parse as parse_json, Json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Full,
    Partial,
    Addon,
    Missing,
    Unknown,
}

impl Status {
    pub fn value(self) -> f64 {
        match self {
            Status::Full => 1.0,
            Status::Addon => 0.7,
            Status::Partial => 0.5,
            Status::Missing => 0.0,
            Status::Unknown => 0.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Status::Full => "full",
            Status::Partial => "partial",
            Status::Addon => "add-on",
            Status::Missing => "missing",
            Status::Unknown => "unknown",
        }
    }
    pub fn parse(raw: &str) -> Option<Status> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "full" | "yes" | "available" | "included" | "native" => Some(Status::Full),
            "partial" | "limited" | "beta" | "basic" => Some(Status::Partial),
            "addon" | "add-on" | "add on" | "paid" | "partner" => Some(Status::Addon),
            "missing" | "no" | "absent" | "none" => Some(Status::Missing),
            "unknown" | "?" | "" => Some(Status::Unknown),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub name: String,
    pub monthly: f64,
    pub annual_monthly: Option<f64>,
    pub min_seats: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Product {
    pub name: String,
    pub home: bool,
    pub positioning: String,
    pub plans: Vec<Plan>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    pub name: String,
    pub category: String,
    pub importance: f64,
    pub effort: f64,
    /// Demand per segment name, 0 to 1. Missing entries read as 0.6.
    pub demand: Vec<(String, f64)>,
}

impl Feature {
    pub fn demand_for(&self, segment: &str) -> f64 {
        self.demand
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(segment))
            .map(|(_, value)| *value)
            .unwrap_or(0.6)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub name: String,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub product: String,
    pub feature: String,
    pub status: Status,
    pub confidence: f64,
    pub source: String,
    pub observed: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dataset {
    pub as_of: String,
    pub products: Vec<Product>,
    pub features: Vec<Feature>,
    pub segments: Vec<Segment>,
    pub cells: Vec<Cell>,
}

impl Dataset {
    pub fn home(&self) -> &Product {
        self.products
            .iter()
            .find(|p| p.home)
            .expect("validated dataset has a home product")
    }
    pub fn rivals(&self) -> Vec<&Product> {
        self.products.iter().filter(|p| !p.home).collect()
    }
    pub fn cell(&self, product: &str, feature: &str) -> Option<&Cell> {
        self.cells.iter().find(|c| {
            c.product.eq_ignore_ascii_case(product) && c.feature.eq_ignore_ascii_case(feature)
        })
    }
    pub fn status_of(&self, product: &str, feature: &str) -> Status {
        self.cell(product, feature)
            .map(|c| c.status)
            .unwrap_or(Status::Unknown)
    }
    pub fn categories(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for feature in &self.features {
            if !out.iter().any(|c| c.eq_ignore_ascii_case(&feature.category)) {
                out.push(feature.category.clone());
            }
        }
        out
    }
}

/// Days since 1970-01-01 for a YYYY-MM-DD date, or None when the
/// date is malformed or impossible.
pub fn date_days(raw: &str) -> Option<i64> {
    let parts: Vec<&str> = raw.trim().split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let year: i64 = parts[0].parse().ok()?;
    let month: i64 = parts[1].parse().ok()?;
    let day: i64 = parts[2].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 1970 || year > 2100 {
        return None;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31, 30, 31, 30, 31, 31, 30, 31, 30, 31,
    ];
    if day > month_days[(month - 1) as usize] {
        return None;
    }
    // Civil date to days, Howard Hinnant algorithm.
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

fn str_field(obj: &Json, key: &str) -> String {
    obj.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn num_field(obj: &Json, key: &str) -> Option<f64> {
    obj.get(key).and_then(|v| v.as_num())
}

fn bool_field(obj: &Json, key: &str) -> bool {
    matches!(obj.get(key), Some(Json::Bool(true)))
}

/// Parse a dataset from JSON or CSV text. Format is sniffed from the
/// first non space character.
pub fn ingest(input: &str) -> Result<Dataset, Vec<String>> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return Err(vec!["input is empty".to_string()]);
    }
    let dataset = if trimmed.starts_with('{') {
        ingest_json(input)?
    } else {
        ingest_csv(input)?
    };
    let problems = validate(&dataset);
    if problems.is_empty() {
        Ok(dataset)
    } else {
        Err(problems)
    }
}

fn ingest_json(input: &str) -> Result<Dataset, Vec<String>> {
    let root = parse_json(input).map_err(|e| vec![format!("invalid JSON: {}", e)])?;
    let mut problems: Vec<String> = Vec::new();
    if let Json::Obj(pairs) = &root {
        for (key, _) in pairs {
            if !matches!(
                key.as_str(),
                "as_of" | "segments" | "products" | "features" | "cells"
            ) {
                problems.push(format!("unknown top level field: {}", key));
            }
        }
    } else {
        return Err(vec!["top level value must be an object".to_string()]);
    }

    let mut segments = Vec::new();
    if let Some(items) = root.get("segments").and_then(|v| v.as_arr()) {
        for item in items {
            segments.push(Segment {
                name: str_field(item, "name"),
                weight: num_field(item, "weight").unwrap_or(1.0),
            });
        }
    }
    if segments.is_empty() {
        segments.push(Segment {
            name: "All customers".to_string(),
            weight: 1.0,
        });
    }

    let mut products = Vec::new();
    match root.get("products").and_then(|v| v.as_arr()) {
        Some(items) => {
            for item in items {
                let mut plans = Vec::new();
                if let Some(plan_items) = item.get("plans").and_then(|v| v.as_arr()) {
                    for plan in plan_items {
                        plans.push(Plan {
                            name: str_field(plan, "name"),
                            monthly: num_field(plan, "monthly").unwrap_or(-1.0),
                            annual_monthly: num_field(plan, "annual_monthly"),
                            min_seats: num_field(plan, "min_seats"),
                        });
                    }
                }
                products.push(Product {
                    name: str_field(item, "name"),
                    home: bool_field(item, "home"),
                    positioning: str_field(item, "positioning"),
                    plans,
                });
            }
        }
        None => problems.push("products array is missing".to_string()),
    }

    let mut features = Vec::new();
    match root.get("features").and_then(|v| v.as_arr()) {
        Some(items) => {
            for item in items {
                let mut demand = Vec::new();
                if let Some(Json::Obj(pairs)) = item.get("demand") {
                    for (segment, value) in pairs {
                        demand.push((segment.clone(), value.as_num().unwrap_or(-1.0)));
                    }
                }
                let category = str_field(item, "category");
                features.push(Feature {
                    name: str_field(item, "name"),
                    category: if category.is_empty() {
                        "General".to_string()
                    } else {
                        category
                    },
                    importance: num_field(item, "importance").unwrap_or(3.0),
                    effort: num_field(item, "effort").unwrap_or(3.0),
                    demand,
                });
            }
        }
        None => problems.push("features array is missing".to_string()),
    }

    let mut cells = Vec::new();
    match root.get("cells").and_then(|v| v.as_arr()) {
        Some(items) => {
            for item in items {
                let raw_status = str_field(item, "status");
                let status = match Status::parse(&raw_status) {
                    Some(status) => status,
                    None => {
                        problems.push(format!(
                            "unknown status {} for {} / {}",
                            raw_status,
                            str_field(item, "product"),
                            str_field(item, "feature")
                        ));
                        Status::Unknown
                    }
                };
                cells.push(Cell {
                    product: str_field(item, "product"),
                    feature: str_field(item, "feature"),
                    status,
                    confidence: num_field(item, "confidence").unwrap_or(0.5),
                    source: str_field(item, "source"),
                    observed: str_field(item, "observed"),
                });
            }
        }
        None => problems.push("cells array is missing".to_string()),
    }

    let mut as_of = str_field(&root, "as_of");
    if as_of.is_empty() {
        as_of = cells
            .iter()
            .map(|c| c.observed.clone())
            .filter(|d| date_days(d).is_some())
            .max()
            .unwrap_or_default();
    }

    if problems.is_empty() {
        Ok(Dataset {
            as_of,
            products,
            features,
            segments,
            cells,
        })
    } else {
        Err(problems)
    }
}

/// Split one CSV record, honouring quoted fields and doubled quotes.
fn csv_record(line: &str, delimiter: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                current.push(c);
            }
        } else if c == '"' && current.trim().is_empty() {
            quoted = true;
            current.clear();
        } else if c == delimiter {
            fields.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(c);
        }
    }
    fields.push(current.trim().to_string());
    fields
}

/// Long format CSV: one row per evidence cell.
/// Columns: product, home, feature, category, importance, effort,
/// status, confidence, source, observed, plan, monthly,
/// annual_monthly. Plan columns repeat per row and are deduplicated.
/// Segments and per segment demand need the JSON form.
fn ingest_csv(input: &str) -> Result<Dataset, Vec<String>> {
    let mut lines = input.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or_else(|| vec!["input is empty".to_string()])?;
    let delimiter = [',', '\t', ';', '|']
        .into_iter()
        .max_by_key(|d| header_line.matches(*d).count())
        .unwrap_or(',');
    let header: Vec<String> = csv_record(header_line, delimiter)
        .into_iter()
        .map(|h| h.to_ascii_lowercase().replace(' ', "_"))
        .collect();
    let col = |name: &str| header.iter().position(|h| h == name);
    let (Some(p_product), Some(p_feature), Some(p_status)) =
        (col("product"), col("feature"), col("status"))
    else {
        return Err(vec![
            "CSV header needs product, feature, and status columns".to_string(),
        ]);
    };
    let get = |row: &[String], name: &str| -> String {
        col(name)
            .and_then(|i| row.get(i))
            .cloned()
            .unwrap_or_default()
    };

    let mut problems = Vec::new();
    let mut products: Vec<Product> = Vec::new();
    let mut features: Vec<Feature> = Vec::new();
    let mut cells = Vec::new();

    for (index, line) in lines.enumerate() {
        let row = csv_record(line, delimiter);
        if row.len() != header.len() {
            problems.push(format!(
                "row {} has {} fields, header has {}",
                index + 2,
                row.len(),
                header.len()
            ));
            continue;
        }
        let product_name = row[p_product].clone();
        let feature_name = row[p_feature].clone();
        let home = matches!(
            get(&row, "home").to_ascii_lowercase().as_str(),
            "true" | "yes" | "1" | "home"
        );
        if !products
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&product_name))
        {
            products.push(Product {
                name: product_name.clone(),
                home,
                positioning: get(&row, "positioning"),
                plans: Vec::new(),
            });
        } else if home {
            if let Some(product) = products
                .iter_mut()
                .find(|p| p.name.eq_ignore_ascii_case(&product_name))
            {
                product.home = true;
            }
        }
        let plan_name = get(&row, "plan");
        if !plan_name.is_empty() {
            if let Some(product) = products
                .iter_mut()
                .find(|p| p.name.eq_ignore_ascii_case(&product_name))
            {
                if !product
                    .plans
                    .iter()
                    .any(|p| p.name.eq_ignore_ascii_case(&plan_name))
                {
                    product.plans.push(Plan {
                        name: plan_name,
                        monthly: get(&row, "monthly").parse().unwrap_or(-1.0),
                        annual_monthly: get(&row, "annual_monthly").parse().ok(),
                        min_seats: get(&row, "min_seats").parse().ok(),
                    });
                }
            }
        }
        if !features
            .iter()
            .any(|f| f.name.eq_ignore_ascii_case(&feature_name))
        {
            let category = get(&row, "category");
            features.push(Feature {
                name: feature_name.clone(),
                category: if category.is_empty() {
                    "General".to_string()
                } else {
                    category
                },
                importance: get(&row, "importance").parse().unwrap_or(3.0),
                effort: get(&row, "effort").parse().unwrap_or(3.0),
                demand: Vec::new(),
            });
        }
        let raw_status = row[p_status].clone();
        let status = match Status::parse(&raw_status) {
            Some(status) => status,
            None => {
                problems.push(format!(
                    "row {} has unknown status {}",
                    index + 2,
                    raw_status
                ));
                Status::Unknown
            }
        };
        cells.push(Cell {
            product: product_name,
            feature: feature_name,
            status,
            confidence: get(&row, "confidence").parse().unwrap_or(0.5),
            source: get(&row, "source"),
            observed: get(&row, "observed"),
        });
    }

    let as_of = cells
        .iter()
        .map(|c| c.observed.clone())
        .filter(|d| date_days(d).is_some())
        .max()
        .unwrap_or_default();

    if problems.is_empty() {
        Ok(Dataset {
            as_of,
            products,
            features,
            segments: vec![Segment {
                name: "All customers".to_string(),
                weight: 1.0,
            }],
            cells,
        })
    } else {
        Err(problems)
    }
}

fn duplicates(names: &[String], kind: &str, problems: &mut Vec<String>) {
    for (i, name) in names.iter().enumerate() {
        if name.trim().is_empty() {
            problems.push(format!("{} {} has an empty name", kind, i + 1));
        }
        if names[..i]
            .iter()
            .any(|earlier| earlier.eq_ignore_ascii_case(name))
        {
            problems.push(format!("duplicate {} name: {}", kind, name));
        }
    }
}

pub fn validate(dataset: &Dataset) -> Vec<String> {
    let mut problems = Vec::new();
    if dataset.products.len() < 2 {
        problems.push("at least two products are required".to_string());
    }
    if dataset.features.is_empty() {
        problems.push("at least one feature is required".to_string());
    }
    let homes = dataset.products.iter().filter(|p| p.home).count();
    if homes != 1 {
        problems.push(format!(
            "exactly one home product is required, found {}",
            homes
        ));
    }
    duplicates(
        &dataset.products.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
        "product",
        &mut problems,
    );
    duplicates(
        &dataset.features.iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
        "feature",
        &mut problems,
    );
    duplicates(
        &dataset.segments.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
        "segment",
        &mut problems,
    );
    for segment in &dataset.segments {
        if !(segment.weight > 0.0) || !segment.weight.is_finite() {
            problems.push(format!("segment {} weight must be positive", segment.name));
        }
    }
    for product in &dataset.products {
        duplicates(
            &product.plans.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
            "plan",
            &mut problems,
        );
        for plan in &product.plans {
            if !(plan.monthly >= 0.0) || !plan.monthly.is_finite() {
                problems.push(format!(
                    "plan {} of {} needs a monthly price of zero or more",
                    plan.name, product.name
                ));
            }
            if let Some(annual) = plan.annual_monthly {
                if !(annual >= 0.0) || !annual.is_finite() {
                    problems.push(format!(
                        "plan {} of {} has a negative annual price",
                        plan.name, product.name
                    ));
                }
            }
            if let Some(seats) = plan.min_seats {
                if !(seats > 0.0) {
                    problems.push(format!(
                        "plan {} of {} has a non positive seat minimum",
                        plan.name, product.name
                    ));
                }
            }
        }
    }
    for feature in &dataset.features {
        if !(feature.importance > 0.0 && feature.importance <= 5.0) {
            problems.push(format!(
                "feature {} importance must be above 0 and at most 5",
                feature.name
            ));
        }
        if !(feature.effort > 0.0 && feature.effort <= 100.0) {
            problems.push(format!(
                "feature {} effort must be above 0 and at most 100",
                feature.name
            ));
        }
        for (segment, demand) in &feature.demand {
            if !dataset
                .segments
                .iter()
                .any(|s| s.name.eq_ignore_ascii_case(segment))
            {
                problems.push(format!(
                    "feature {} names unknown segment {}",
                    feature.name, segment
                ));
            }
            if !(0.0..=1.0).contains(demand) {
                problems.push(format!(
                    "feature {} demand for {} must be between 0 and 1",
                    feature.name, segment
                ));
            }
        }
    }
    if !dataset.as_of.is_empty() && date_days(&dataset.as_of).is_none() {
        problems.push(format!("as_of date {} is not a valid YYYY-MM-DD date", dataset.as_of));
    }
    for (i, cell) in dataset.cells.iter().enumerate() {
        if !dataset
            .products
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&cell.product))
        {
            problems.push(format!("cell names unknown product {}", cell.product));
        }
        if !dataset
            .features
            .iter()
            .any(|f| f.name.eq_ignore_ascii_case(&cell.feature))
        {
            problems.push(format!("cell names unknown feature {}", cell.feature));
        }
        if dataset.cells[..i].iter().any(|earlier| {
            earlier.product.eq_ignore_ascii_case(&cell.product)
                && earlier.feature.eq_ignore_ascii_case(&cell.feature)
        }) {
            problems.push(format!(
                "duplicate cell for {} / {}",
                cell.product, cell.feature
            ));
        }
        if !(0.0..=1.0).contains(&cell.confidence) {
            problems.push(format!(
                "cell {} / {} confidence must be between 0 and 1",
                cell.product, cell.feature
            ));
        }
        if !cell.observed.is_empty() && date_days(&cell.observed).is_none() {
            problems.push(format!(
                "cell {} / {} observed date {} is not a valid YYYY-MM-DD date",
                cell.product, cell.feature, cell.observed
            ));
        }
    }
    problems
}
