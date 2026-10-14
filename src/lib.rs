//! Rendering-independent Torment engines and application orchestration.
//!
//! Combat is simulated headlessly; native rendering is an optional feature.

pub mod app;
pub mod catalog;
pub mod domain;
pub mod fight;
pub mod persistence;
pub mod town;

#[cfg(feature = "view")]
pub mod view;
