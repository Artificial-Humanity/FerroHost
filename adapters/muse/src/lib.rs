//! Muse Code's implementation of FerroHost adapter contracts.

mod catalog;
mod doctor;

pub use catalog::{
    MUSE_BUILT_IN_EFFORTS, MUSE_DEFAULT_MODEL, MuseCatalogAdapter, TIER_ORDER, WITHHELD_TIERS,
};
pub use doctor::MuseVersionAdapter;
