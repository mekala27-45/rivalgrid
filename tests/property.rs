use rivalgrid::analyze::{analyze, Config};
use rivalgrid::model::{Cell, Dataset, Feature, Plan, Product, Segment, Status};
use rivalgrid::report::text_report;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
    fn unit(&mut self) -> f64 {
        self.below(1001) as f64 / 1000.0
    }
}

fn random_dataset(seed: u64) -> Dataset {
    let mut rng = Lcg(seed);
    let product_count = 2 + rng.below(4) as usize;
    let feature_count = 1 + rng.below(12) as usize;
    let segments = vec![
        Segment {
            name: "Small".to_string(),
            weight: 1.0 + rng.below(3) as f64,
        },
        Segment {
            name: "Large".to_string(),
            weight: 1.0 + rng.below(3) as f64,
        },
    ];
    let products: Vec<Product> = (0..product_count)
        .map(|i| Product {
            name: format!("Product{}", i),
            home: i == 0,
            positioning: String::new(),
            plans: vec![Plan {
                name: "Base".to_string(),
                monthly: 5.0 + rng.below(40) as f64,
                annual_monthly: None,
                min_seats: None,
            }],
        })
        .collect();
    let features: Vec<Feature> = (0..feature_count)
        .map(|i| Feature {
            name: format!("Feature{}", i),
            category: format!("Category{}", i % 3),
            importance: 1.0 + rng.below(5) as f64,
            effort: 1.0 + rng.below(13) as f64,
            demand: vec![
                ("Small".to_string(), rng.unit()),
                ("Large".to_string(), rng.unit()),
            ],
        })
        .collect();
    let statuses = [
        Status::Full,
        Status::Partial,
        Status::Addon,
        Status::Missing,
        Status::Unknown,
    ];
    let mut cells = Vec::new();
    for product in &products {
        for feature in &features {
            if rng.below(10) == 0 {
                continue; // sparse cell reads as unknown
            }
            cells.push(Cell {
                product: product.name.clone(),
                feature: feature.name.clone(),
                status: statuses[rng.below(5) as usize],
                confidence: rng.unit(),
                source: "help center".to_string(),
                observed: "2026-12-01".to_string(),
            });
        }
    }
    Dataset {
        as_of: "2026-12-15".to_string(),
        products,
        features,
        segments,
        cells,
    }
}

#[test]
fn scores_stay_in_bounds_and_deterministic() {
    for seed in 1..=60u64 {
        let dataset = random_dataset(seed * 7919);
        let first = analyze(&dataset, &Config::default());
        let second = analyze(&dataset, &Config::default());
        assert_eq!(text_report(&first), text_report(&second));
        for score in &first.scores {
            assert!((0.0..=100.0).contains(&score.raw_coverage), "seed {}", seed);
            assert!(score.verified_coverage <= score.raw_coverage + 0.05);
            assert!((0.0..=100.0).contains(&score.known_share));
        }
        for segment in &first.segments {
            for (_, score) in &segment.scores {
                assert!((0.0..=100.0).contains(score), "seed {}", seed);
            }
            assert!((1..=first.scores.len()).contains(&segment.home_rank));
        }
        for pair in first.gaps.windows(2) {
            assert!(pair[0].gap_priority >= pair[1].gap_priority);
        }
        assert_eq!(first.rows.len(), dataset.features.len());
    }
}

#[test]
fn improving_home_status_never_lowers_coverage() {
    for seed in 1..=40u64 {
        let mut dataset = random_dataset(seed * 104729);
        let before = analyze(&dataset, &Config::default())
            .scores
            .iter()
            .find(|score| score.home)
            .unwrap()
            .raw_coverage;
        let home_name = dataset.home().name.clone();
        for cell in dataset.cells.iter_mut() {
            if cell.product == home_name {
                cell.status = Status::Full;
                cell.confidence = 1.0;
            }
        }
        // Fill any sparse home cells as full too.
        for feature in &dataset.features {
            if dataset.cell(&home_name, &feature.name).is_none() {
                dataset.cells.push(Cell {
                    product: home_name.clone(),
                    feature: feature.name.clone(),
                    status: Status::Full,
                    confidence: 1.0,
                    source: "help center".to_string(),
                    observed: "2026-12-01".to_string(),
                });
            }
        }
        let after = analyze(&dataset, &Config::default())
            .scores
            .iter()
            .find(|score| score.home)
            .unwrap()
            .raw_coverage;
        assert!(after >= before, "seed {}", seed);
        assert!((after - 100.0).abs() < 0.05, "seed {}", seed);
    }
}
