//! pearl-money --- query model prices, discounts, and account balances.
//!
//! Two questions about a house, answered from the shared money crates:
//! `price` reads the local price snapshot and estimates a bill from tokens;
//! `balance` resolves a house credential and asks its published endpoint.
//! Neither downloads a snapshot behind the human's back.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use clap::{Args, Parser, Subcommand};
use pearl_balance::Balance;
use pearl_price::{Card, Usage};
use pearl_provider::Houses;
use pearl_provider::auth;
use serde_json::json;

#[derive(Debug, Parser)]
#[command(
    name = "pearl-money",
    version,
    about = "Query model prices, discounts, and account balances."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show a model's rate card and optional token estimate.
    Price(PriceArgs),
    /// Ask a house for the balance of the resolved account or key.
    Balance(BalanceArgs),
}

#[derive(Debug, Args)]
struct PriceArgs {
    /// Model id as the price snapshot names it.
    model: String,

    /// House (vendor) that prices the model; derived from the base URL
    /// when omitted.
    #[arg(long)]
    house: Option<String>,

    /// Prompt tokens to price.
    #[arg(long, default_value_t = 0)]
    input_tokens: u32,

    /// Completion tokens to price.
    #[arg(long, default_value_t = 0)]
    output_tokens: u32,

    /// Prompt tokens served from cache.
    #[arg(long, default_value_t = 0)]
    cached_tokens: u32,

    /// Unix millisecond clock for time-dependent discounts; defaults to now.
    #[arg(long)]
    at: Option<i64>,

    /// Snapshot file; defaults to the shared PEARL price snapshot.
    #[arg(long)]
    prices: Option<PathBuf>,

    /// Print the card and estimate as JSON.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
struct BalanceArgs {
    /// House (vendor) whose balance is asked; derived from the base URL
    /// when omitted.
    #[arg(long)]
    house: Option<String>,

    /// Base URL used to derive the house when --house is omitted.
    #[arg(long)]
    base_url: Option<String>,

    /// Print the balance as JSON.
    #[arg(long)]
    json: bool,
}

fn base_url() -> String {
    std::env::var("PEARL_BASE_URL")
        .ok()
        .filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| String::from("https://api.deepseek.com"))
}

fn house_for(base: &str, explicit: Option<&str>) -> String {
    explicit.map(str::to_string).unwrap_or_else(|| {
        let host = auth::host_of(base);
        auth::provider_name(&host)
    })
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn price_command(args: PriceArgs) -> Result<()> {
    let house = house_for(&base_url(), args.house.as_deref());
    let path = args.prices.unwrap_or_else(pearl_price::snapshot_path);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading the price snapshot at {}", path.display()))?;
    let card = pearl_price::load_card(&text, &house, &args.model).ok_or_else(|| {
        anyhow!(
            "no price card for {house}/{} in {}",
            args.model,
            path.display()
        )
    })?;
    let usage = Usage {
        prompt_tokens: args.input_tokens,
        completion_tokens: args.output_tokens,
        cached_tokens: args.cached_tokens,
        rounds: 1,
        ..Usage::default()
    };
    let estimate = pearl_price::estimate(&card, &usage, args.at.unwrap_or_else(now_millis));
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "house": house,
                "model": args.model,
                "card": card,
                "estimate": estimate,
            }))?
        );
        return Ok(());
    }
    print_card(&card);
    match estimate {
        Some(estimate) => println!("estimate: {estimate}"),
        None => println!("estimate: unavailable (empty bill or model not priceable)"),
    }
    Ok(())
}

fn print_card(card: &Card) {
    let per_million =
        |rate: u64| pearl_price::money(&format!("{}", rate as f64 / 1000.0), &card.currency);
    println!("house: {}", card.house);
    println!("model: {}", card.key);
    println!("currency: {}", card.currency);
    println!(
        "rate per 1M tokens: prompt={} completion={} cached={}",
        per_million(card.rate.prompt),
        per_million(card.rate.completion),
        per_million(card.rate.cached),
    );
    println!("vision: {}", if card.vision { "yes" } else { "no" });
    println!("source: {}", card.source);
    if let Some(checked_at) = &card.checked_at {
        println!("checked_at: {checked_at}");
    }
    if !card.overrides.is_empty() {
        println!("overrides/discounts: {}", card.overrides.len());
        for rule in &card.overrides {
            println!(
                "  {}",
                serde_json::to_string(rule).unwrap_or_else(|_| String::from("{}"))
            );
        }
    }
}

async fn balance_command(args: BalanceArgs) -> Result<()> {
    let house = house_for(
        &args.base_url.unwrap_or_else(base_url),
        args.house.as_deref(),
    );
    let url = pearl_balance::balance_url(&house)
        .ok_or_else(|| anyhow!("{house} has no published balance endpoint"))?;
    let houses = Houses::new(url, String::new);
    let key = houses
        .credential()
        .map(|credential| credential.key)
        .ok_or_else(|| anyhow!("no key found for {house}"))?;
    let balance = pearl_balance::fetch(&house, &key)
        .await
        .map_err(anyhow::Error::msg)?;
    print_balance(&balance, args.json)
}

fn print_balance(balance: &Balance, as_json: bool) -> Result<()> {
    let display = pearl_price::money(&balance.value, &balance.unit);
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "house": balance.house,
                "value": balance.value,
                "unit": balance.unit,
                "scope": balance.scope,
                "display": display,
            }))?
        );
    } else {
        println!(
            "{}: {} ({}, {})",
            balance.house, display, balance.unit, balance.scope
        );
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Price(args) => price_command(args),
        Command::Balance(args) => balance_command(args).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_base_url_when_no_house_is_named_then_the_house_is_derived_from_it() {
        assert_eq!(house_for("https://api.deepseek.com", None), "deepseek");
        assert_eq!(house_for("http://127.0.0.1:11434/v1", None), "127");
    }

    #[test]
    fn given_an_explicit_house_when_it_is_resolved_then_it_wins() {
        assert_eq!(
            house_for("https://api.deepseek.com", Some("openrouter")),
            "openrouter"
        );
    }

    #[test]
    fn given_a_balance_when_it_is_printed_as_json_then_the_vendor_fields_are_kept() {
        let balance = Balance::new("deepseek", "110.00", "CNY");
        assert_eq!(balance.value, "110.00");
        assert!(print_balance(&balance, true).is_ok());
    }
}
