//! pearl-price --- what a model's tokens cost, before and after discounts.
//!
//! A rate card is a dated snapshot of prices with the conditions under which
//! each rate applied. Nothing here invents a rate: a card comes from a source
//! and says when it was checked; without one the caller shows tokens and says
//! no more. No currency is converted and no two houses are summed.

pub mod price;
pub mod refresh;

pub use price::{
    CATALOG_URL, Card, Override, Rate, Usage, actual, brief, estimate, estimate_nano,
    load_deepseek, load_openrouter, money, rate_at, symbol,
};
pub use refresh::{Snapshot, config_dir, load_card, load_snapshot, refresh_catalog, snapshot_path};
