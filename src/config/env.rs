//! Environment and `.lenv` configuration helpers.
//!
//! Built on the published [`lino-arguments`](https://docs.rs/lino-arguments)
//! crate (Links Platform's unified configuration library), which resolves
//! values with the priority chain CLI → environment → `.lenv` → `.env` →
//! defaults. The lookups are case-insensitive: `getenv("API_KEY", …)` also
//! matches `apiKey`, `api-key`, and `api_key`.
//!
//! This module adds the typed getters the upstream crate does not provide
//! yet (`u64`, `Decimal`) plus the trader-bot `.lenv` auto-load search order.

use std::path::PathBuf;

use rust_decimal::Decimal;

pub use lino_arguments::{getenv, getenv_bool, getenv_int, init, load_lenv_file};

/// Gets an environment variable as an unsigned 64-bit integer.
///
/// Returns `default` when the variable is unset or cannot be parsed.
///
/// # Examples
///
/// ```
/// use trader_bot::config::getenv_u64;
///
/// let interval = getenv_u64("TRADER_BOT_UNSET_INTERVAL_XYZ", 15);
/// assert_eq!(interval, 15);
/// ```
#[must_use]
pub fn getenv_u64(key: &str, default: u64) -> u64 {
    let value = getenv(key, "");
    if value.is_empty() {
        return default;
    }
    value.parse().unwrap_or(default)
}

/// Gets an environment variable as a [`Decimal`].
///
/// Returns `default` when the variable is unset or cannot be parsed.
///
/// # Examples
///
/// ```
/// use rust_decimal_macros::dec;
/// use trader_bot::config::getenv_decimal;
///
/// let threshold = getenv_decimal("TRADER_BOT_UNSET_THRESHOLD_XYZ", dec!(0.5));
/// assert_eq!(threshold, dec!(0.5));
/// ```
#[must_use]
pub fn getenv_decimal(key: &str, default: Decimal) -> Decimal {
    let value = getenv(key, "");
    if value.is_empty() {
        return default;
    }
    value.parse().unwrap_or(default)
}

/// Loads `.lenv` configuration into the process environment.
///
/// Existing environment variables are never overwritten, so real env vars
/// keep precedence over file values. Search order (first match wins):
///
/// 1. `--lenv <path>` / `-l <path>` / `--lenv=<path>` CLI argument
/// 2. `LENV_FILE` environment variable
/// 3. `.lenv` (and `.env`) in the current directory, via [`lino_arguments::init`]
/// 4. `.lenv` in the home directory
///
/// Parsing errors are logged nowhere by design: a missing or unreadable file
/// simply means "no file values", matching the previous in-tree behavior.
pub fn auto_load_lenv() {
    // 1. Explicit --lenv CLI argument.
    let args: Vec<String> = std::env::args().collect();
    for i in 0..args.len() {
        if (args[i] == "--lenv" || args[i] == "-l") && i + 1 < args.len() {
            let _ = load_lenv_file(&args[i + 1]);
            return;
        }
        if let Some(path) = args[i].strip_prefix("--lenv=") {
            let _ = load_lenv_file(path);
            return;
        }
    }

    // 2. LENV_FILE environment variable.
    if let Ok(path) = std::env::var("LENV_FILE") {
        if PathBuf::from(&path).exists() {
            let _ = load_lenv_file(&path);
            return;
        }
    }

    // 3. Current directory: the published init() loads `.lenv` then `.env`
    //    without overwriting existing variables.
    if PathBuf::new().join(".lenv").exists() {
        init();
        return;
    }

    // 4. Home directory.
    if let Some(home_lenv) = home_lenv_path() {
        let _ = load_lenv_file(&home_lenv.to_string_lossy());
    }
}

/// Resolves `~/.lenv` from `HOME` or `USERPROFILE`.
fn home_lenv_path() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(PathBuf::from)
        .or_else(|| std::env::var("USERPROFILE").ok().map(PathBuf::from))
        .map(|home| home.join(".lenv"))
        .filter(|path| path.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn getenv_u64_returns_default_when_unset() {
        assert_eq!(getenv_u64("TRADER_BOT_TEST_UNSET_U64_XYZ", 42), 42);
    }

    #[test]
    fn getenv_u64_returns_default_on_parse_failure() {
        std::env::set_var("TRADER_BOT_TEST_BAD_U64_XYZ", "not-a-number");
        assert_eq!(getenv_u64("TRADER_BOT_TEST_BAD_U64_XYZ", 7), 7);
        std::env::remove_var("TRADER_BOT_TEST_BAD_U64_XYZ");
    }

    #[test]
    fn getenv_u64_parses_valid_value() {
        std::env::set_var("TRADER_BOT_TEST_GOOD_U64_XYZ", "99");
        assert_eq!(getenv_u64("TRADER_BOT_TEST_GOOD_U64_XYZ", 1), 99);
        std::env::remove_var("TRADER_BOT_TEST_GOOD_U64_XYZ");
    }

    #[test]
    fn getenv_decimal_returns_default_when_unset() {
        use rust_decimal_macros::dec;
        assert_eq!(
            getenv_decimal("TRADER_BOT_TEST_UNSET_DEC_XYZ", dec!(0.25)),
            dec!(0.25),
        );
    }

    #[test]
    fn getenv_decimal_parses_valid_value() {
        use rust_decimal_macros::dec;
        std::env::set_var("TRADER_BOT_TEST_GOOD_DEC_XYZ", "1.5");
        assert_eq!(
            getenv_decimal("TRADER_BOT_TEST_GOOD_DEC_XYZ", dec!(0.5)),
            dec!(1.5),
        );
        std::env::remove_var("TRADER_BOT_TEST_GOOD_DEC_XYZ");
    }

    #[test]
    fn getenv_is_case_insensitive() {
        std::env::set_var("TRADER_BOT_TEST_CASE_XYZ", "yes");
        assert_eq!(getenv("trader-bot-test-case-xyz", ""), "yes");
        std::env::remove_var("TRADER_BOT_TEST_CASE_XYZ");
    }
}
