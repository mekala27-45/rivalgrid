# Architecture

rivalgrid is a single Rust crate with no external dependencies.
Parsing, scoring, and report rendering all sit on the standard
library so a build never needs the network.

## Modules

- `model` owns the dataset types, JSON and CSV ingest, and
  validation. Validation collects every problem before refusing,
  because fixing a comparison file one error at a time is how
  people give up and go back to a spreadsheet.
- `analyze` owns scoring. It is a pure function from dataset and
  config to analysis, which is what makes the property tests and
  the exact evaluation gates cheap to write.
- `report` renders text, Markdown, HTML, and JSON from one
  analysis value. Renderers never rescore, so formats cannot
  disagree with each other.
- `sample` embeds `examples/market.json` with `include_str!`, so
  the demo, the example file, and the evaluation gates always run
  on identical data.
- `eval` holds labeled gates with exact expected numbers. A
  scoring change that moves a headline number fails a gate and
  forces a deliberate update.
- `json` is a small insertion ordered JSON parser and writer.
  Object order survives a round trip, which keeps exports
  deterministic byte for byte.

## Decisions

### Evidence is part of the cell

A status without a source, a date, and a confidence is an opinion.
Every cell carries all three, verified coverage discounts by
confidence, and the verify queue ranks weak cells by how much
damage a wrong call would do. The alternative, treating every
checkmark as fact, is the failure mode this project exists to
avoid.

### Unknown is not missing

A sparse cell reads as unknown and the feature class becomes
unknown, with a verify action on the roadmap. Counting unknown as
missing would manufacture gaps; counting it as present would
manufacture parity. Both errors are worse than admitting the
evidence is incomplete. Coverage still scores unknown as zero,
and known share is reported beside it so the reader can see how
much of the score is evidence and how much is absence.

### Critical gap means table stakes

A gap is critical only when importance is at least 4 of 5, at
least half of rivals ship it in full, and home trails the best
rival by half a status step or more. That keeps the critical list
short enough to act on. Everything else is a ranked gap, not an
alarm.

### Whitespace before gap

When nobody ships a feature beyond partial and importance is
high, the call is whitespace even if a rival is a step ahead.
Chasing a partial rival feature and claiming an open space are
different roadmap conversations, and the label should say which
one to have.

### Priority is a product, not a sum

Gap priority multiplies importance, distance, prevalence, demand,
and evidence confidence. Multiplication means a near zero factor
damps the whole score: a huge gap nobody wants, or a wanted gap
backed by one shaky review site claim, cannot top the list on
the strength of a single term.

### Add-on counts 0.7

An add-on is real capability with a price and an integration
attached. Counting it as full hides the cost; counting it as
partial hides that it exists. When most rivals answer with an
add-on, the roadmap action becomes partner or integrate, because
the market has already voted on how this feature gets delivered.

## Tradeoffs

- One status per cell flattens plan tier gating. A feature locked
  in the top plan and a feature in the entry plan both read full.
  Tier gating is on the roadmap; until then, record the gating in
  the cell source note and discount confidence if it matters.
- Demand defaults to 0.6 per segment. A stated default beats a
  hidden zero, but features where segments disagree need explicit
  demand values or segment fit will understate the split.
- Effort is one number. Priority per effort ranks cheap wins
  early, which is useful for sequencing and wrong for estimating.
  The roadmap horizon still comes from priority, not from the
  ratio, so a trivial gap cannot jump a critical one.
