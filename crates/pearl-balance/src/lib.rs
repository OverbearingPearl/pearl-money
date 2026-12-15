//! pearl-balance --- what a house says is left, in money or credits.
//!
//! A balance belongs to a house and an account or key, not to a model or a
//! protocol. No currency is converted and no two houses are summed. A house
//! with no published balance endpoint stays silent instead of reporting zero.

pub mod balance;

pub use balance::{
    Balance, BalanceState, Fetcher, Resolve, Signal, Slot, TTL_MS, balance_url, changed, due,
    fetch, parse, spawn_driver, supports,
};
