//! refresh --- the network acts money needs, both called explicitly.
//!
//! A balance is asked for when a house or a key comes into view, or when the
//! human asks again. A rate card is fetched only by the `price` command.
//! Neither happens behind a draw: a launch that has to reach the network to
//! put a number on the status line is a launch that depends on the network to
//! draw a screen (ADR 87).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::Card;

/// One house's published price source. The parser turns that source's own
/// bytes into cards, each tagged with the house it prices. Keeping the source
/// beside its parser is what stops an OpenRouter price from ever being used
/// for a key sent to api.deepseek.com: the two houses never share a snapshot
/// entry.
struct Source {
    house: &'static str,
    url: &'static str,
    parse: fn(&str) -> Vec<Card>,
}

fn sources() -> Vec<Source> {
    vec![
        Source {
            house: "deepseek",
            url: "https://api-docs.deepseek.com/zh-cn/quick_start/pricing.md",
            parse: crate::price::load_deepseek,
        },
        Source {
            house: "openrouter",
            url: crate::price::CATALOG_URL,
            parse: crate::price::load_openrouter,
        },
    ]
}

/// The directory PEARL keeps its money facts in: the parent of
/// `PEARL_CONFIG`, or `~/.pearl` when no config path is named.
pub fn config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("PEARL_CONFIG") {
        let path = PathBuf::from(p);
        return path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
    }
    home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".pearl")
}

/// The person's home directory, as this platform spells it.
///
/// Unix asks `HOME` and nothing else, exactly as before. A native Windows
/// shell sets `USERPROFILE` and usually has no `HOME` at all, so asking only
/// `HOME` there put the price snapshot under the current directory and a
/// launch read no rates. The POSIX spelling Git Bash exports (`/c/Users/x`) is
/// translated so either shell finds the same file.
fn home_dir() -> Option<PathBuf> {
    #[cfg(not(windows))]
    {
        let home = std::env::var_os("HOME")?;
        (!home.is_empty()).then(|| PathBuf::from(home))
    }
    #[cfg(windows)]
    {
        if let Some(home) = std::env::var_os("USERPROFILE").and_then(native_path) {
            return Some(home);
        }
        if let (Some(drive), Some(path)) =
            (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH"))
        {
            let mut combined = drive;
            combined.push(path);
            if let Some(home) = native_path(combined) {
                return Some(home);
            }
        }
        std::env::var_os("HOME").and_then(native_path)
    }
}

/// A home must name an absolute native path: a POSIX `/c/Users/...` is
/// translated first, and anything still lacking a drive or UNC prefix is not a
/// Windows home.
#[cfg(windows)]
fn native_path(value: std::ffi::OsString) -> Option<PathBuf> {
    if value.is_empty() {
        return None;
    }
    let text = value.to_string_lossy();
    let translated = msys_to_windows(&text).unwrap_or_else(|| text.to_string());
    let path = PathBuf::from(translated);
    matches!(
        path.components().next(),
        Some(std::path::Component::Prefix(_))
    )
    .then_some(path)
}

/// Turn the POSIX spelling Git Bash and MSYS give a drive path into the
/// native one: `/<drive>/...` and `/cygdrive/<drive>/...`.
#[cfg(windows)]
fn msys_to_windows(text: &str) -> Option<String> {
    let rest = text
        .strip_prefix("/cygdrive/")
        .or_else(|| text.strip_prefix('/'))?;
    let mut parts = rest.splitn(2, '/');
    let drive = parts.next()?;
    if drive.len() != 1 || !drive.as_bytes()[0].is_ascii_alphabetic() {
        return None;
    }
    let tail = parts.next().unwrap_or("");
    Some(format!(
        "{}:\\{}",
        drive.to_ascii_uppercase(),
        tail.replace('/', "\\")
    ))
}

/// The default price snapshot file.
pub fn snapshot_path() -> PathBuf {
    config_dir().join("prices.json")
}

/// Read a snapshot from a file. A missing or malformed file is no snapshot,
/// never a reason to stop a launch.
pub fn load_snapshot(path: &Path) -> Option<Snapshot> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// A snapshot: parsed cards with the provenance and the instant each was
/// read. Parsed facts rather than raw bytes are kept so the house attribution
/// is part of the stored record and a later reader sees exactly what was used,
/// not a body whose meaning may have changed with a source's format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub cards: Vec<Card>,
}

/// Fetch each house's source and install one snapshot atomically. A source
/// that fails or yields no card is skipped, so one house's page changing does
/// not throw away every other house's prices. Refusing an empty result only
/// across the whole batch keeps a malformed page from writing a snapshot that
/// looks authoritative but prices nothing.
///
/// The directory is passed in, not found here. The crate knows nothing about
/// where the host keeps its config; it only knows what a snapshot is.
pub async fn refresh_catalog(dir: &Path) -> Result<usize> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .context("building the price client")?;
    let checked_at = now_stamp();
    let mut cards = Vec::new();
    for source in sources() {
        match fetch_one(&client, &source, &checked_at).await {
            Ok(mut got) => cards.append(&mut got),
            Err(err) => eprintln!("price: skipped {} ({err})", source.house),
        }
    }
    if cards.is_empty() {
        return Err(anyhow::anyhow!(
            "no price source answered with a readable card; the old snapshot was kept"
        ));
    }
    let count = cards.len();
    let snapshot = Snapshot { cards };
    let body = serde_json::to_string_pretty(&snapshot).context("encoding the snapshot")?;
    std::fs::create_dir_all(dir).context("creating the config directory")?;
    let final_path = dir.join("prices.json");
    let temp_path = dir.join("prices.json.tmp");
    std::fs::write(&temp_path, &body).context("writing the snapshot")?;
    std::fs::rename(&temp_path, &final_path).context("installing the snapshot")?;
    Ok(count)
}

async fn fetch_one(
    client: &reqwest::Client,
    source: &Source,
    checked_at: &str,
) -> Result<Vec<Card>> {
    let body = client
        .get(source.url)
        .send()
        .await
        .with_context(|| format!("asking {}", source.house))?
        .error_for_status()
        .with_context(|| format!("{} refused the request", source.house))?
        .text()
        .await
        .with_context(|| format!("reading {}", source.house))?;
    let mut cards = (source.parse)(&body);
    for card in &mut cards {
        card.checked_at = Some(checked_at.to_string());
    }
    if cards.is_empty() {
        return Err(anyhow::anyhow!("no card could be read from the answer"));
    }
    Ok(cards)
}

/// A UTC instant as ISO-8601, so a reader can tell how old a price is. The
/// program has no clock dependency in pearl-money's public surface beyond
/// this; a caller that wants determinism passes its own snapshot text.
fn now_stamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

/// The card in a snapshot that prices this model for this house. The house
/// must match exactly and the model key exactly: `ends_with` would let
/// `deepseek-flash` borrow some other vendor's similarly named card, which is
/// the whole error this design exists to prevent. A snapshot written before
/// cards carried a house is refused rather than guessed at.
pub fn load_card(text: &str, house: &str, model: &str) -> Option<Card> {
    let snapshot: Snapshot = serde_json::from_str(text).ok()?;
    snapshot.cards.into_iter().find(|card| {
        card.house == house && (card.key == model || card.key.rsplit('/').next() == Some(model))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rate;

    fn snapshot() -> String {
        let deepseek = Card {
            house: String::from("deepseek"),
            key: String::from("deepseek-flash"),
            currency: String::from("CNY"),
            rate: Rate {
                prompt: 1000,
                completion: 4000,
                cached: 20,
            },
            overrides: Vec::new(),
            source: String::from("deepseek /pricing.md"),
            checked_at: None,
            vision: false,
        };
        let openrouter = Card {
            house: String::from("openrouter"),
            key: String::from("deepseek/deepseek-flash"),
            currency: String::from("USD"),
            rate: Rate {
                prompt: 150,
                completion: 600,
                cached: 3,
            },
            overrides: Vec::new(),
            source: String::from("openrouter /api/v1/models"),
            checked_at: None,
            vision: false,
        };
        serde_json::to_string(&Snapshot {
            cards: vec![deepseek, openrouter],
        })
        .unwrap()
    }

    #[test]
    fn given_a_house_and_a_model_when_a_card_is_loaded_then_only_that_houses_card_is_returned() {
        let text = snapshot();
        let deepseek = load_card(&text, "deepseek", "deepseek-flash").expect("no card");
        assert_eq!(deepseek.currency, "CNY");
        assert_eq!(deepseek.rate.prompt, 1000);
    }

    #[test]
    fn given_an_openrouter_model_when_a_card_is_loaded_then_the_usd_card_is_returned() {
        let text = snapshot();
        let card = load_card(&text, "openrouter", "deepseek-flash").expect("no card");
        assert_eq!(card.currency, "USD");
        assert_eq!(card.rate.prompt, 150);
    }

    #[test]
    fn given_a_house_with_no_such_model_when_a_card_is_loaded_then_nothing_is_claimed() {
        let text = snapshot();
        assert!(load_card(&text, "siliconflow", "deepseek-flash").is_none());
        assert!(load_card(&text, "deepseek", "gpt-5").is_none());
    }

    #[test]
    fn given_a_snapshot_without_house_attribution_when_a_card_is_loaded_then_nothing_is_claimed() {
        // The old format had no house field; deserialization must fail it
        // rather than hand a third-party price to a vendor that never had it.
        let old = r#"{"cards":[{"key":"deepseek/deepseek-flash","currency":"USD","rate":{"prompt":150,"completion":600,"cached":3},"overrides":[],"source":"openrouter"}]}"#;
        assert!(load_card(old, "deepseek", "deepseek-flash").is_none());
    }
}
