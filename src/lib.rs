//! rivalgrid: competitor feature matrix analysis.
//!
//! Reads a product comparison dataset (JSON or CSV), then scores
//! coverage, pricing position, parity, gaps, differentiators,
//! segment fit, and evidence quality, and turns the result into
//! roadmap implications a product team can argue with.

pub mod analyze;
pub mod eval;
pub mod model;
pub mod report;
pub mod sample;
pub mod json;
