//! Grok's implementation of FerroHost adapter contracts.

mod catalog;
mod doctor;

pub use catalog::GrokCatalogAdapter;
pub use doctor::GrokVersionAdapter;
