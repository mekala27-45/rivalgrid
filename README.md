# rivalgrid

Competitor feature matrix in Rust, standard library only, zero
external crates. Record what each rival actually ships, how sure
you are, and where you saw it, then get coverage, pricing position,
parity and gap calls, segment fit, and roadmap implications that
cite the evidence behind them.

Live demo: https://mekala27-45.github.io/rivalgrid/

## Why

Competitor grids usually die as spreadsheets of checkmarks. A
checkmark from a pricing page checked yesterday and a checkmark
from a review site read last year look identical, a missing cell
quietly becomes a no, and nobody can say which gap matters for
which segment. rivalgrid keeps the evidence attached to every
cell and refuses to call parity on data it does not have.

## What it does

- Ingest from JSON (full form: products, pricing plans, features,
  segments, evidence cells) or long format CSV (one row per cell,
  delimiter sniffed, plan columns deduplicated).
- Validation that collects every problem and refuses the file:
  duplicate names, zero or multiple home products, importance or
  confidence out of range, negative prices, unknown product or
  feature references, duplicate cells, impossible dates.
- Two coverage scores per product. Raw coverage weights feature
  importance and counts full as 1, add-on as 0.7, partial as 0.5.
  Verified coverage multiplies each cell by its evidence
  confidence, so an unchecked claim cannot carry a positioning
  argument.
- Pricing position: entry price, top plan, best annual discount,
  home premium against the rival median entry price, cheapest
  rival, and a value index of verified coverage per entry dollar,
  with flags for price pressure, headroom, and free tiers.
- A call per feature: differentiator, parity, gap, critical gap
  (table stakes: high importance, most rivals full, home behind),
  whitespace (nobody ships it, demand is real), or unknown when
  evidence is incomplete.
- Gap priority from importance, distance to the best rival, rival
  prevalence, segment weighted demand, and rival evidence
  confidence, plus priority per effort point.
- Segment fit: a demand weighted score per product per segment,
  the winner, home rank, and the leader gap, so a gap can be
  priced against the segment it actually hurts.
- Category positioning: home score, best rival, and field average
  per category, with the lead in points.
- Evidence quality: recorded against expected cells, low
  confidence and stale cells listed, and a verify queue ranked by
  importance, doubt, age, and missing sources.
- Roadmap implications in Now, Next, and Later horizons. Add-on
  heavy gaps route to partner or integrate, low priority gaps to
  monitor, differentiators to market and defend, whitespace to
  explore, unknown evidence to verify before planning.
- Text, Markdown, HTML, and JSON reports, deterministic byte for
  byte. HTML escapes every dataset field and ships no scripts.
- A self contained demo page with gradient hero, stat cards, a
  filterable feature matrix, gap priority bars, segment cards, and
  roadmap cards. Sample data matches the verified demo run.

## Run it

```sh
cargo run -- demo
cargo run -- eval
cargo run -- analyze --input examples/market.json
cargo run -- analyze --input examples/matrix.csv --format markdown
cargo run -- analyze --input examples/market.json --out report-dir
```

Exit codes: 0 ok, 1 evaluation failure, 2 refused input or bad
flags. `--stale-days` and `--low-confidence` tune the evidence
thresholds.

## Dataset shape

```json
{
  "as_of": "2026-12-15",
  "segments": [{"name": "Enterprise", "weight": 3}],
  "products": [
    {"name": "Loopboard", "home": true,
     "plans": [{"name": "Starter", "monthly": 9, "annual_monthly": 7}]},
    {"name": "Taskly",
     "plans": [{"name": "Basic", "monthly": 12, "annual_monthly": 10}]}
  ],
  "features": [
    {"name": "SSO SAML", "category": "Security", "importance": 5,
     "effort": 5, "demand": {"Enterprise": 1.0}}
  ],
  "cells": [
    {"product": "Loopboard", "feature": "SSO SAML", "status": "missing",
     "confidence": 0.9, "source": "help center", "observed": "2026-12-01"},
    {"product": "Taskly", "feature": "SSO SAML", "status": "full",
     "confidence": 0.9, "source": "pricing page", "observed": "2026-12-01"}
  ]
}
```

Statuses: `full`, `partial`, `addon`, `missing`, `unknown`, with
aliases such as `yes`, `beta`, `add-on`, and `no`. A missing cell
reads as unknown. Demand per segment runs 0 to 1 and defaults to
0.6 when a feature does not name a segment.

## Sample result

Loopboard against four fictional rivals, 16 features, 80 evidence
cells. Verified coverage 52.3 percent against leader Taskly at
65.1 percent. Two critical gaps, SSO SAML first at priority 81.5,
and workflow automations. Two unique differentiators, offline
mobile and focus mode. One whitespace opening, resource
forecasting. Entry price $9 against a rival median of $11.
Loopboard wins small teams at 72.8 percent and ranks last in
enterprise at 53.6 percent. Four cells sit below the confidence
line and two are stale, so the verify queue leads with the
Flowbase SSO add-on claim from a review site.

## Architecture

See [ARCHITECTURE.md](ARCHITECTURE.md) for module boundaries,
scoring decisions, and tradeoffs.

## Limits

- Statuses are only as honest as the evidence recorded. The
  confidence discount and verify queue surface weak cells, but
  rivalgrid cannot check a rival pricing page for you.
- Pricing compares published entry plans. Seat minimums are
  recorded, but negotiated enterprise pricing is out of scope.
- Effort is a single point estimate per feature. Priority per
  effort is a ranking aid, not a delivery plan.
- Segment demand defaults to 0.6 when unstated. Name demand per
  segment for features where segments disagree.

## Roadmap

- Cell history so a rival shipping a feature shows as movement,
  not a silent edit.
- Win and loss tags per gap, so priority can learn from deals.
- Plan tier gating: which plan unlocks each feature, priced into
  the comparison.
