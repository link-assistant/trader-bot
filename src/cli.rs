//! Command-line interface for the trading bot.
//!
//! Uses clap for argument parsing with Links Notation configuration support.
//! Configuration is loaded with the following priority:
//!
//! 1. CLI arguments (highest priority)
//! 2. Environment variables
//! 3. Configuration file (--config or TRADER_BOT_CONFIG)
//! 4. Default values

use crate::config::{auto_load_lenv, getenv, getenv_bool, getenv_u64};
use crate::config::{AppConfig, ConfigError};
use clap::Parser;
use std::path::PathBuf;
use tracing::Level;

/// Trader Bot - A configurable trading bot with multi-strategy support.
#[derive(Parser, Debug)]
#[command(
    name = "trader-bot",
    version,
    about = "A configurable trading bot with multi-exchange support, portfolio balancing, scalping strategies, and multi-account management"
)]
#[allow(clippy::struct_excessive_bools)]
pub struct Cli {
    /// Path to configuration file (JSON format).
    #[arg(short, long, env = "TRADER_BOT_CONFIG")]
    pub config: Option<PathBuf>,

    /// Path to lenv file for environment variables.
    #[arg(short, long, env = "LENV_FILE")]
    pub lenv: Option<PathBuf>,

    /// Log level (trace, debug, info, warn, error).
    #[arg(long, default_value = "info", env = "TRADER_BOT_LOG_LEVEL")]
    pub log_level: String,

    /// Enable verbose output.
    #[arg(short, long, default_value = "false", env = "TRADER_BOT_VERBOSE")]
    pub verbose: bool,

    /// Run in dry-run mode (no actual trades).
    #[arg(long, default_value = "false", env = "TRADER_BOT_DRY_RUN")]
    pub dry_run: bool,

    /// Run in plan mode - connect to real market, calculate orders but don't execute them.
    /// Displays detailed information about what orders would be placed.
    #[arg(long, default_value = "false", env = "TRADER_BOT_PLAN")]
    pub plan: bool,

    /// Account ID to use (if not specified, uses all configured accounts).
    #[arg(short, long, env = "TRADER_BOT_ACCOUNT")]
    pub account: Option<String>,

    /// User ID to use (for multi-user setups).
    #[arg(short, long, env = "TRADER_BOT_USER")]
    pub user: Option<String>,

    /// Rebalancing interval in seconds (overrides config).
    #[arg(long, env = "TRADER_BOT_BALANCE_INTERVAL")]
    pub balance_interval: Option<u64>,

    /// Delay between orders in milliseconds.
    #[arg(long, env = "TRADER_BOT_ORDER_DELAY")]
    pub order_delay: Option<u64>,

    /// Run once and exit (instead of continuous operation).
    #[arg(long, default_value = "false", env = "TRADER_BOT_RUN_ONCE")]
    pub run_once: bool,

    /// Run demo mode with simulated exchange.
    #[arg(long, default_value = "false")]
    pub demo: bool,

    /// Run the monitoring web view: exchange prices vs prediction markets.
    /// Serves the web view and refreshes data on an interval (issue #14).
    #[arg(long, default_value = "false", env = "TRADER_BOT_MONITOR")]
    pub monitor: bool,

    /// Address the monitoring web view binds to.
    #[arg(long, default_value = "127.0.0.1", env = "TRADER_BOT_MONITOR_BIND")]
    pub monitor_bind: String,

    /// Port the monitoring web view listens on.
    #[arg(long, default_value = "3000", env = "TRADER_BOT_MONITOR_PORT")]
    pub monitor_port: u16,

    /// Refresh interval in seconds for the monitoring loop.
    #[arg(long, env = "TRADER_BOT_MONITOR_INTERVAL")]
    pub monitor_interval: Option<u64>,

    /// Prediction venue for the monitoring web view: "simulated", "manifold",
    /// "polymarket", or "aggregated" (Manifold + Polymarket, REQ-005).
    #[arg(long, default_value = "simulated", env = "TRADER_BOT_MONITOR_VENUE")]
    pub monitor_venue: String,

    /// Account the monitoring panel watches (REQ-019).
    ///
    /// Defaults to the first account of the loaded configuration file;
    /// without a configuration the panel uses a private simulated account.
    #[arg(long, env = "TRADER_BOT_MONITOR_ACCOUNT")]
    pub monitor_account: Option<String>,

    /// Prediction market to monitor: a slug, optionally with an explicit
    /// symbol (`slug=SYMBOL`, e.g. `bitcoin-price=BTC-USD`). Repeatable, or
    /// comma-separated via TRADER_BOT_MONITOR_MARKET.
    #[arg(
        long,
        value_name = "SLUG[=SYMBOL]",
        env = "TRADER_BOT_MONITOR_MARKET",
        value_delimiter = ','
    )]
    pub monitor_market: Vec<String>,

    /// Enable CORS for the monitoring API (off by default).
    #[arg(long, default_value = "false", env = "TRADER_BOT_MONITOR_CORS")]
    pub monitor_cors: bool,

    /// Use live Binance prices in the monitoring view (R5).
    #[arg(long, default_value = "false", env = "TRADER_BOT_MONITOR_LIVE_PRICES")]
    pub monitor_live_prices: bool,

    /// Cache TTL in seconds for collected live feed data.
    ///
    /// Refreshes inside the TTL window reuse the cached batch instead of
    /// re-hitting the venue; when the venue is unreachable the last good
    /// batch is served as a stale fallback. `0` disables the cache.
    #[arg(
        long,
        default_value_t = crate::monitoring::DEFAULT_CACHE_TTL_SECS,
        env = "TRADER_BOT_MONITOR_CACHE_TTL"
    )]
    pub monitor_cache_ttl: u64,

    /// Write a deterministic demo overview JSON to the given path and exit.
    ///
    /// Used to (re)generate `web/data/overview.json`, the static payload
    /// served by the GitHub Pages demo.
    #[arg(long, value_name = "PATH", env = "TRADER_BOT_MONITOR_EXPORT")]
    pub monitor_export: Option<PathBuf>,
}

impl Cli {
    /// Parses CLI arguments with Links Notation configuration support.
    ///
    /// This function:
    /// 1. Attempts to auto-load lenv file
    /// 2. Parses CLI arguments (which also reads env vars via clap)
    /// 3. Applies priority chain for configuration
    pub fn parse_with_lenv() -> Self {
        // Auto-load lenv file first (before clap parses env vars)
        // This ensures lenv values are available as env vars for clap
        auto_load_lenv();

        // Parse CLI with clap (will also use env vars)
        Self::parse()
    }

    /// Gets the effective log level.
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub fn get_log_level(&self) -> Level {
        match self.log_level.to_lowercase().as_str() {
            "trace" => Level::TRACE,
            "debug" => Level::DEBUG,
            "info" => Level::INFO,
            "warn" | "warning" => Level::WARN,
            "error" => Level::ERROR,
            _ => Level::INFO,
        }
    }

    /// Loads configuration from file if specified.
    pub fn load_config(&self) -> Result<Option<AppConfig>, ConfigError> {
        if let Some(ref path) = self.config {
            let config = AppConfig::from_file(path)?;
            config.validate()?;
            return Ok(Some(config));
        }

        // Try to find config from environment or common locations
        let config_path = getenv("TRADER_BOT_CONFIG", "");
        if !config_path.is_empty() && std::path::Path::new(&config_path).exists() {
            let config = AppConfig::from_file(&config_path)?;
            config.validate()?;
            return Ok(Some(config));
        }

        // Check common config file locations
        for path in &["config.json", "trader-bot.json", ".trader-bot.json"] {
            if std::path::Path::new(path).exists() {
                let config = AppConfig::from_file(path)?;
                config.validate()?;
                return Ok(Some(config));
            }
        }

        Ok(None)
    }

    /// Creates a merged configuration from CLI args and file config.
    ///
    /// CLI arguments take priority over file config values.
    pub fn merge_with_config(&self, mut config: AppConfig) -> AppConfig {
        // Override global settings from CLI
        if self.verbose {
            config.settings.verbose = true;
        }
        if self.dry_run {
            config.settings.dry_run = true;
        }
        config.settings.log_level.clone_from(&self.log_level);

        // Override account settings if specified
        if let Some(interval) = self.balance_interval {
            for account in &mut config.accounts {
                account.balance_interval_secs = interval;
            }
            for user in &mut config.users {
                for account in &mut user.accounts {
                    account.balance_interval_secs = interval;
                }
            }
        }

        if let Some(delay) = self.order_delay {
            for account in &mut config.accounts {
                account.order_delay_ms = delay;
            }
            for user in &mut config.users {
                for account in &mut user.accounts {
                    account.order_delay_ms = delay;
                }
            }
        }

        config
    }
}

/// Runtime configuration combining CLI, environment, and file config.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct RuntimeConfig {
    /// Path to configuration file.
    pub config_path: Option<PathBuf>,
    /// Path to lenv file.
    pub lenv_path: Option<PathBuf>,
    /// Log level.
    pub log_level: Level,
    /// Verbose output enabled.
    pub verbose: bool,
    /// Dry run mode enabled.
    pub dry_run: bool,
    /// Plan mode enabled - shows what orders would be placed without executing.
    pub plan: bool,
    /// Specific account to use.
    pub account: Option<String>,
    /// Specific user to use.
    pub user: Option<String>,
    /// Rebalancing interval override.
    pub balance_interval: Option<u64>,
    /// Order delay override.
    pub order_delay: Option<u64>,
    /// Run once mode.
    pub run_once: bool,
    /// Demo mode.
    pub demo: bool,
    /// Monitoring web view mode.
    pub monitor: bool,
    /// Address the monitoring web view binds to.
    pub monitor_bind: String,
    /// Port the monitoring web view listens on.
    pub monitor_port: u16,
    /// Refresh interval in seconds for the monitoring loop.
    pub monitor_interval: Option<u64>,
    /// Prediction venue for the monitoring web view ("simulated", "manifold",
    /// "polymarket", or "aggregated").
    pub monitor_venue: String,
    /// Account the monitoring panel watches (defaults to the first
    /// configured account; REQ-019).
    pub monitor_account: Option<String>,
    /// Prediction markets to monitor (slugs, optionally `=SYMBOL`).
    pub monitor_market: Vec<String>,
    /// CORS enabled for the monitoring API.
    pub monitor_cors: bool,
    /// Live Binance prices enabled for the monitoring view.
    pub monitor_live_prices: bool,
    /// Cache TTL in seconds for collected live feed data (0 disables).
    pub monitor_cache_ttl: u64,
    /// Path to write the demo overview JSON to (GitHub Pages demo data).
    pub monitor_export: Option<PathBuf>,
    /// Application config from file.
    pub app_config: Option<AppConfig>,
}

impl RuntimeConfig {
    /// Creates runtime config from CLI and loaded file config.
    pub fn from_cli(cli: Cli, app_config: Option<AppConfig>) -> Self {
        let log_level = cli.get_log_level();
        Self {
            config_path: cli.config,
            lenv_path: cli.lenv,
            log_level,
            verbose: cli.verbose,
            dry_run: cli.dry_run,
            plan: cli.plan,
            account: cli.account,
            user: cli.user,
            balance_interval: cli.balance_interval,
            order_delay: cli.order_delay,
            run_once: cli.run_once,
            demo: cli.demo,
            monitor: cli.monitor,
            monitor_bind: cli.monitor_bind,
            monitor_port: cli.monitor_port,
            monitor_interval: cli.monitor_interval,
            monitor_venue: cli.monitor_venue,
            monitor_account: cli.monitor_account,
            monitor_market: cli.monitor_market,
            monitor_cors: cli.monitor_cors,
            monitor_live_prices: cli.monitor_live_prices,
            monitor_cache_ttl: cli.monitor_cache_ttl,
            monitor_export: cli.monitor_export,
            app_config,
        }
    }

    /// Creates runtime config from environment variables only (no CLI parsing).
    ///
    /// Useful for library usage or testing.
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub fn from_env() -> Self {
        // Auto-load lenv
        auto_load_lenv();

        let log_level = match getenv("TRADER_BOT_LOG_LEVEL", "info")
            .to_lowercase()
            .as_str()
        {
            "trace" => Level::TRACE,
            "debug" => Level::DEBUG,
            "info" => Level::INFO,
            "warn" | "warning" => Level::WARN,
            "error" => Level::ERROR,
            _ => Level::INFO,
        };

        Self {
            config_path: std::env::var("TRADER_BOT_CONFIG").ok().map(PathBuf::from),
            lenv_path: std::env::var("LENV_FILE").ok().map(PathBuf::from),
            log_level,
            verbose: getenv_bool("TRADER_BOT_VERBOSE", false),
            dry_run: getenv_bool("TRADER_BOT_DRY_RUN", false),
            plan: getenv_bool("TRADER_BOT_PLAN", false),
            account: std::env::var("TRADER_BOT_ACCOUNT").ok(),
            user: std::env::var("TRADER_BOT_USER").ok(),
            balance_interval: {
                let v = getenv_u64("TRADER_BOT_BALANCE_INTERVAL", 0);
                if v > 0 {
                    Some(v)
                } else {
                    None
                }
            },
            order_delay: {
                let v = getenv_u64("TRADER_BOT_ORDER_DELAY", 0);
                if v > 0 {
                    Some(v)
                } else {
                    None
                }
            },
            run_once: getenv_bool("TRADER_BOT_RUN_ONCE", false),
            demo: false,
            monitor: getenv_bool("TRADER_BOT_MONITOR", false),
            monitor_bind: getenv("TRADER_BOT_MONITOR_BIND", "127.0.0.1"),
            monitor_port: std::env::var("TRADER_BOT_MONITOR_PORT")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(3000),
            monitor_interval: {
                let v = getenv_u64("TRADER_BOT_MONITOR_INTERVAL", 0);
                if v > 0 {
                    Some(v)
                } else {
                    None
                }
            },
            monitor_venue: getenv("TRADER_BOT_MONITOR_VENUE", "simulated"),
            monitor_account: std::env::var("TRADER_BOT_MONITOR_ACCOUNT").ok(),
            monitor_market: {
                let raw = getenv("TRADER_BOT_MONITOR_MARKET", "");
                if raw.is_empty() {
                    Vec::new()
                } else {
                    raw.split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect()
                }
            },
            monitor_cors: getenv_bool("TRADER_BOT_MONITOR_CORS", false),
            monitor_live_prices: getenv_bool("TRADER_BOT_MONITOR_LIVE_PRICES", false),
            monitor_cache_ttl: getenv_u64(
                "TRADER_BOT_MONITOR_CACHE_TTL",
                crate::monitoring::DEFAULT_CACHE_TTL_SECS,
            ),
            monitor_export: std::env::var("TRADER_BOT_MONITOR_EXPORT")
                .ok()
                .map(PathBuf::from),
            app_config: None,
        }
    }
}
