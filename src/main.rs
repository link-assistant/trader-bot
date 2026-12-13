//! Trader Bot - CLI application.
//!
//! This is the command-line interface for the configurable trading bot.
//! Uses Links Notation configuration with the following priority:
//!
//! 1. CLI arguments (highest priority)
//! 2. Environment variables
//! 3. Configuration file (lenv or json)
//! 4. Default values

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, error, info, warn};
use tracing_subscriber::FmtSubscriber;
use trader_bot::cli::Cli;
use trader_bot::domain::{DesiredAllocation, PlannedOrder, PlannedOrders};
use trader_bot::prediction::seed_strike_ladder;
use trader_bot::prediction::BinancePriceProvider;
use trader_bot::prelude::*;
use trader_bot::simulator::{PriceModel, SimulatedExchange};

#[tokio::main]
async fn main() {
    // Parse CLI with lenv support (loads .lenv file automatically)
    let cli = Cli::parse_with_lenv();

    // Initialize logging with configured level
    let subscriber = FmtSubscriber::builder()
        .with_max_level(cli.get_log_level())
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("Failed to set subscriber");

    info!("Trader Bot v{}", trader_bot::VERSION);
    debug!("CLI options: {:?}", cli);

    // Demo data export for the GitHub Pages demo: write the static overview
    // JSON and exit (self-contained, no server, no configuration needed).
    // The reference time is fixed so repeated exports are byte-identical
    // (review item 10).
    if let Some(path) = &cli.monitor_export {
        let reference = trader_bot::monitoring::export_reference_time();
        match trader_bot::monitoring::write_demo_overview(path, reference).await {
            Ok(()) => info!("Wrote demo overview to {}", path.display()),
            Err(e) => {
                error!("Demo export failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // Monitoring web view mode. The configuration is loaded first so the
    // panel can watch the bot's configured accounts (REQ-019) when a config
    // file is available; without one it falls back to a private simulated
    // account.
    if cli.monitor {
        let config = match cli.load_config() {
            Ok(config) => config,
            Err(e) => {
                warn!("Failed to load configuration for monitoring: {e}");
                None
            }
        };
        monitor_mode(&cli, config).await;
        return;
    }

    // Load configuration file if specified
    match cli.load_config() {
        Ok(Some(config)) => {
            let config = cli.merge_with_config(config);
            info!(
                "Loaded configuration with {} account(s)",
                config.all_accounts().count()
            );

            if cli.verbose {
                debug!("Config: {:?}", config);
            }

            // Run with file-based configuration
            run_with_config(&cli, config).await;
        }
        Ok(None) => {
            if cli.demo {
                info!("Running demo mode...");
                if cli.plan {
                    info!("PLAN MODE enabled - orders will be calculated but not executed");
                }
                demo_simulation(&cli).await;
            } else {
                info!("No configuration file found. Use --config to specify one, or --demo for demo mode.");
                info!("Looking for: config.json, trader-bot.json, or .trader-bot.json");
            }
        }
        Err(e) => {
            error!("Failed to load configuration: {}", e);
            std::process::exit(1);
        }
    }
}

/// Runs the trading bot with file-based configuration.
#[allow(clippy::unused_async)]
async fn run_with_config(cli: &Cli, config: trader_bot::config::AppConfig) {
    info!("Starting trading bot...");

    if cli.plan {
        info!("Running in PLAN MODE - orders will be calculated but not executed");
    } else if cli.dry_run || config.settings.dry_run {
        info!("Running in DRY-RUN mode - no actual trades will be executed");
    }

    // Filter accounts if specific account/user requested
    let accounts: Vec<_> = match (&cli.account, &cli.user) {
        (Some(account_id), _) => config
            .all_accounts()
            .filter(|a| a.id == *account_id)
            .collect(),
        (None, Some(user_id)) => config
            .get_user(user_id)
            .map(|u| u.accounts.iter().collect())
            .unwrap_or_default(),
        (None, None) => config.all_accounts().collect(),
    };

    if accounts.is_empty() {
        error!("No accounts found matching criteria");
        return;
    }

    info!("Processing {} account(s)", accounts.len());

    for account in accounts {
        info!("Account: {} ({})", account.name, account.id);
        info!("  Exchange: {}", account.exchange);
        info!("  Allocation mode: {:?}", account.allocation_mode);

        // Show desired allocation
        if !account.desired_allocation.is_empty() {
            info!("  Target allocation:");
            for (symbol, pct) in &account.desired_allocation {
                info!("    {}: {}%", symbol, pct);
            }
        }

        // In real implementation, we would:
        // 1. Create exchange adapter based on account.exchange
        // 2. Create balancer engine
        // 3. Run rebalancing (or just plan if --plan mode)

        if cli.plan {
            info!("  Would calculate rebalancing plan (plan mode)...");
        } else if cli.run_once {
            info!("  Would execute single rebalance...");
        } else {
            info!(
                "  Would start continuous rebalancing (interval: {}s)",
                account.balance_interval_secs
            );
        }
    }

    info!("Configuration loaded successfully. Exchange adapters are placeholders.");
    info!("Use --demo for a working demonstration with simulated exchange.");
    if cli.plan {
        info!("Use --demo --plan to see plan mode in action with simulated data.");
    }
}

/// Demonstrates the balancer with a simulated exchange.
async fn demo_simulation(cli: &Cli) {
    info!("Running simulation demo...");

    // Create simulated exchange
    let exchange = SimulatedExchange::new("USD");

    // Add some instruments
    exchange.add_instrument("AAPL", "Apple Inc.", dec!(150), 1);
    exchange.add_instrument("GOOGL", "Alphabet Inc.", dec!(2800), 1);
    exchange.add_instrument("MSFT", "Microsoft Corp.", dec!(400), 1);
    exchange.add_instrument("AMZN", "Amazon.com Inc.", dec!(180), 1);

    // Create account with initial cash
    let account_id = "demo_account";
    exchange.create_account(account_id, dec!(100000));

    info!("Created demo account with $100,000");

    // Define target allocation
    let mut target = DesiredAllocation::new();
    target.set("AAPL", dec!(30));
    target.set("GOOGL", dec!(25));
    target.set("MSFT", dec!(25));
    target.set("AMZN", dec!(20));

    info!("Target allocation:");
    info!("  AAPL: 30%");
    info!("  GOOGL: 25%");
    info!("  MSFT: 25%");
    info!("  AMZN: 20%");

    // Create balancer with CLI options
    let exchange = Arc::new(exchange);
    let order_delay = cli.order_delay.unwrap_or(100);

    // In plan mode, we always set dry_run to true to prevent execution
    let effective_dry_run = cli.dry_run || cli.plan;
    let config = BalancerConfig {
        dry_run: effective_dry_run,
        order_delay_ms: order_delay,
        ..BalancerConfig::default()
    };
    let mut engine = BalancerEngine::new(Arc::clone(&exchange), config);

    if cli.plan {
        info!("PLAN MODE enabled - calculating orders without executing");
    } else if cli.dry_run {
        info!("DRY-RUN mode enabled - simulating without actual orders");
    }

    // In plan mode, only create the plan and display it
    if cli.plan {
        info!("Creating rebalancing plan...");
        match engine.create_plan(account_id, &target).await {
            Ok(plan) => {
                let mut planned_orders = PlannedOrders::new();

                if plan.is_empty() {
                    info!("No rebalancing needed - portfolio is already balanced.");
                    if let Some(reason) = &plan.empty_reason {
                        info!("Reason: {}", reason);
                    }
                } else {
                    // Convert plan actions to PlannedOrders for display
                    for action in &plan.actions {
                        let order = PlannedOrder::from_rebalance_action(action, account_id);
                        planned_orders.add_order(order);
                    }
                    planned_orders.set_total_buy_value(plan.total_buy_value.clone());
                    planned_orders.set_total_sell_value(plan.total_sell_value.clone());

                    // Display the planned orders
                    planned_orders.display();

                    info!("Plan summary: {}", plan.summary());
                }
            }
            Err(e) => {
                error!("Failed to create plan: {}", e);
            }
        }
    } else {
        // Normal execution mode (or dry-run mode)
        info!("Running initial rebalance...");
        match engine.rebalance(account_id, &target).await {
            Ok(result) => {
                info!("Rebalance complete!");
                info!("  Trades executed: {}", result.executed.len());
                if !result.executed.is_empty() {
                    for action in &result.executed {
                        info!(
                            "    {} {} lots of {} @ {}",
                            if action.is_buy() { "BUY" } else { "SELL" },
                            action.lots,
                            action.symbol,
                            action.estimated_price
                        );
                    }
                }
            }
            Err(e) => {
                error!("Rebalance failed: {}", e);
            }
        }
    }

    // Show final portfolio (state after planning or execution)
    match exchange.get_wallet(account_id).await {
        Ok(wallet) => {
            if cli.plan {
                info!("Current portfolio (unchanged - plan mode):");
            } else {
                info!("Final portfolio:");
            }
            info!("  Cash: {}", wallet.cash());
            if wallet.positions().is_empty() {
                info!("  Positions: none");
            } else {
                info!("  Positions:");
                for pos in wallet.positions() {
                    info!(
                        "    {}: {} units @ {} = {}",
                        pos.symbol(),
                        pos.quantity(),
                        pos.current_price(),
                        pos.market_value()
                    );
                }
            }
            info!("  Total value: {}", wallet.total_value());

            let alloc = wallet.current_allocation();
            if !alloc.is_empty() {
                info!("Current allocation:");
                for (symbol, pct) in alloc.iter() {
                    info!("    {}: {:.2}%", symbol, pct);
                }
            }
        }
        Err(e) => {
            error!("Failed to get wallet: {}", e);
        }
    }

    info!("Demo complete!");
}

/// Runs the monitoring web view (issue #14).
///
/// Serves the web view at `http://{monitor_bind}:{monitor_port}` and refreshes
/// exchange prices, prediction-market snapshots, likelihood bands,
/// price-range distributions, and the bot's trading activity on a fixed
/// interval.
///
/// The prediction venue is selected with `--monitor-venue` (`simulated`,
/// `manifold`, `polymarket`, or `aggregated` = Manifold + Polymarket);
/// `--monitor-market SLUG[=SYMBOL]` points the live venues at real markets.
/// `--monitor-account` (or the first account of the loaded `config`) picks
/// the account the panel watches (REQ-019). `--monitor-live-prices` pulls
/// live Binance tickers (R5) and `--monitor-cors` enables cross-origin API
/// access.
async fn monitor_mode(cli: &Cli, config: Option<trader_bot::config::AppConfig>) {
    info!("Running monitoring web view...");

    let interval = Duration::from_secs(cli.monitor_interval.unwrap_or(15));
    let (account_id, configured_allocation) = select_monitor_account(cli, config.as_ref());
    if config.is_some() {
        info!("Monitoring configured account: {account_id}");
    } else {
        info!("No configuration loaded; monitoring simulated account {account_id}");
    }

    // Target allocation: the configured account's own allocation when one is
    // loaded (REQ-019), otherwise a BTC/ETH default so the panel always has
    // something to trade.
    let target = match configured_allocation {
        Some(allocation) if !allocation.is_empty() => {
            info!("Using configured target allocation: {}", allocation.len());
            allocation
        }
        _ => {
            let mut target = DesiredAllocation::new();
            target.set("BTC-USD", dec!(60));
            target.set("ETH-USD", dec!(40));
            target
        }
    };

    match cli.monitor_venue.to_lowercase().as_str() {
        "manifold" => {
            let markets = require_live_markets(cli);
            let symbols = unique_symbols(&markets);
            info!(
                "Manifold venue: {} market(s), symbols: {}",
                markets.len(),
                symbols.join(", ")
            );
            let exchange = build_exchange(&symbols, &account_id);
            let provider = Arc::new(ManifoldProvider::new());
            run_monitor(
                exchange,
                provider,
                symbols,
                markets,
                target,
                interval,
                &account_id,
                cli,
            )
            .await;
        }
        "polymarket" => {
            let markets = require_live_markets(cli);
            let symbols = unique_symbols(&markets);
            info!(
                "Polymarket venue: {} market(s), symbols: {}",
                markets.len(),
                symbols.join(", ")
            );
            let exchange = build_exchange(&symbols, &account_id);
            let provider = Arc::new(PolymarketProvider::new());
            run_monitor(
                exchange,
                provider,
                symbols,
                markets,
                target,
                interval,
                &account_id,
                cli,
            )
            .await;
        }
        "aggregated" => {
            let markets = require_live_markets(cli);
            let symbols = unique_symbols(&markets);
            info!(
                "Aggregated venues (Manifold + Polymarket): {} market(s), symbols: {}",
                markets.len(),
                symbols.join(", ")
            );
            let exchange = build_exchange(&symbols, &account_id);
            // REQ-005: one slug fans out to every venue; probabilities from
            // multiple venues merge into one range.
            let provider = Arc::new(AggregatedPredictionProvider::new(vec![
                Arc::new(ManifoldProvider::new()) as Arc<dyn PredictionMarketProvider>,
                Arc::new(PolymarketProvider::new()),
            ]));
            run_monitor(
                exchange,
                provider,
                symbols,
                markets,
                target,
                interval,
                &account_id,
                cli,
            )
            .await;
        }
        "simulated" => {
            // Simulated prediction markets tracking the same symbols: a strike
            // ladder per symbol (normal survival around the mean) so the
            // derived price-likelihood distribution is peaked like a real
            // market instead of a single flat strike. With a configured
            // account the ladder follows that account's allocation symbols.
            let provider = Arc::new(SimulatedPredictionProvider::new());
            let mut symbols: Vec<String> = target.symbols().cloned().collect();
            symbols.sort();
            if symbols.is_empty() {
                symbols = vec!["BTC-USD".to_string(), "ETH-USD".to_string()];
            }
            let mut markets: Vec<(String, String)> = Vec::new();
            for symbol in &symbols {
                let mean = default_price(symbol).to_f64().unwrap_or(100.0);
                for slug in seed_strike_ladder(&provider, symbol, mean, 0.05).await {
                    markets.push((slug, symbol.clone()));
                }
            }

            let exchange = build_exchange(&symbols, &account_id);
            run_monitor(
                exchange,
                provider,
                symbols,
                markets,
                target,
                interval,
                &account_id,
                cli,
            )
            .await;
        }
        venue => {
            error!(
                "unknown --monitor-venue {venue:?}; expected \"simulated\", \"manifold\", \
                 \"polymarket\", or \"aggregated\""
            );
            std::process::exit(1);
        }
    }
}

/// Picks the account the monitoring panel watches (REQ-019).
///
/// `--monitor-account` selects an account by id; otherwise the first account
/// of the loaded configuration is used; without a configuration the panel
/// falls back to the private simulated `monitor_account`. Returns the account
/// id and, when a configuration is loaded, that account's desired allocation
/// so the panel trades the bot's own targets.
fn select_monitor_account(
    cli: &Cli,
    config: Option<&trader_bot::config::AppConfig>,
) -> (String, Option<DesiredAllocation>) {
    if let Some(account_id) = &cli.monitor_account {
        let allocation = config
            .and_then(|config| config.all_accounts().find(|a| a.id == *account_id))
            .map(|account| DesiredAllocation::from_map(account.desired_allocation.clone()));
        return (account_id.clone(), allocation);
    }
    config
        .and_then(|config| config.all_accounts().next())
        .map_or_else(
            || ("monitor_account".to_string(), None),
            |account| {
                (
                    account.id.clone(),
                    Some(DesiredAllocation::from_map(
                        account.desired_allocation.clone(),
                    )),
                )
            },
        )
}

/// Parses and validates the `--monitor-market` list for a live venue.
fn require_live_markets(cli: &Cli) -> Vec<(String, String)> {
    let markets = parse_market_specs(&cli.monitor_market);
    if markets.is_empty() {
        error!(
            "--monitor-venue {} requires at least one --monitor-market \
             (SLUG or SLUG=SYMBOL), e.g. --monitor-market bitcoin-price=BTC-USD",
            cli.monitor_venue
        );
        std::process::exit(1);
    }
    markets
}

/// Builds the simulated exchange with an instrument per tracked symbol.
///
/// Prices use a mean-reverting model so the monitoring feed moves on every
/// refresh (the review flagged the static default as a dead feed) while
/// staying near the default price. The account the panel watches is created
/// with the configured id (REQ-019) so the view tracks the bot's account.
fn build_exchange(symbols: &[String], account_id: &str) -> Arc<SimulatedExchange> {
    let exchange = SimulatedExchange::new("USD");
    for symbol in symbols {
        let price = default_price(symbol);
        exchange.add_instrument(symbol, symbol.as_str(), price, 1);
        exchange.market().write().unwrap().set_price_model(
            symbol,
            PriceModel::MeanReverting {
                mean: price,
                reversion_speed: dec!(0.5),
                volatility: dec!(0.3),
            },
        );
    }
    exchange.create_account(account_id, dec!(100_000));
    Arc::new(exchange)
}

/// Default simulated price for an instrument the monitoring view tracks.
fn default_price(symbol: &str) -> Decimal {
    match symbol {
        "BTC-USD" => dec!(50_000),
        "ETH-USD" => dec!(3_000),
        "SOL-USD" => dec!(150),
        _ => dec!(100),
    }
}

/// Parses `--monitor-market` entries: `SLUG` or `SLUG=SYMBOL`.
///
/// Entries without an explicit symbol get one inferred from the slug
/// (bitcoin/btc -> BTC-USD, ethereum/eth -> ETH-USD, solana/sol -> SOL-USD).
fn parse_market_specs(specs: &[String]) -> Vec<(String, String)> {
    let mut markets = Vec::new();
    for spec in specs {
        let (slug, symbol) = if let Some((slug, symbol)) = spec.split_once('=') {
            (slug.trim(), symbol.trim().to_uppercase())
        } else {
            let inferred = infer_symbol(spec);
            if inferred.is_empty() {
                warn!("cannot infer a symbol for market {spec:?}; use SLUG=SYMBOL");
                continue;
            }
            (spec.trim(), inferred)
        };
        if slug.is_empty() || symbol.is_empty() {
            continue;
        }
        markets.push((slug.to_string(), symbol));
    }
    markets
}

/// Infers an exchange symbol from a market slug or question text.
///
/// Short codes (`btc`, `eth`, `sol`) only match as whole tokens so words
/// like "whether" are not mistaken for "eth".
fn infer_symbol(text: &str) -> String {
    let lower = text.to_lowercase();
    let tokens: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();

    if tokens.contains(&"bitcoin") || tokens.contains(&"btc") || lower.contains("bitcoin") {
        "BTC-USD".to_string()
    } else if tokens.contains(&"ethereum") || tokens.contains(&"eth") || lower.contains("ethereum")
    {
        "ETH-USD".to_string()
    } else if tokens.contains(&"solana") || tokens.contains(&"sol") || lower.contains("solana") {
        "SOL-USD".to_string()
    } else {
        String::new()
    }
}

/// Deduplicates the symbols referenced by the market list.
fn unique_symbols(markets: &[(String, String)]) -> Vec<String> {
    let mut symbols: Vec<String> = Vec::new();
    for (_, symbol) in markets {
        if !symbols.contains(symbol) {
            symbols.push(symbol.clone());
        }
    }
    symbols
}

/// Wires the runner and server for one venue and serves until interrupted.
#[allow(clippy::too_many_arguments)]
async fn run_monitor<E, P>(
    exchange: Arc<E>,
    provider: Arc<P>,
    symbols: Vec<String>,
    markets: Vec<(String, String)>,
    target: DesiredAllocation,
    interval: Duration,
    account_id: &str,
    cli: &Cli,
) where
    E: ExchangeProvider + 'static,
    P: PredictionMarketProvider + 'static,
{
    let state = Arc::new(MonitoringState::new());

    let mut runner = MonitoringRunner::new(
        Arc::clone(&exchange),
        Arc::clone(&provider),
        Arc::clone(&state),
        symbols,
        markets,
        interval,
    )
    // R6: run a real rebalancing cycle each refresh so the view shows the
    // bot's placed orders (status and fills), wallet, and positions. The
    // account is the bot's configured account when one is loaded (REQ-019).
    .with_trading(account_id, target);

    if cli.monitor_live_prices {
        runner = runner.with_live_prices(Arc::new(BinancePriceProvider::new()));
        info!("Live Binance prices enabled (R5)");
        if cli.monitor_cache_ttl > 0 {
            runner = runner.with_price_cache(Duration::from_secs(cli.monitor_cache_ttl));
            info!(
                "Live price cache enabled (TTL: {}s; --monitor-cache-ttl 0 disables)",
                cli.monitor_cache_ttl
            );
        }
    }

    info!("Prediction venue: {} ({})", provider.name(), provider.id());

    // Refresh once immediately so the view has data on first load.
    runner.refresh_once().await;

    let bind = cli.monitor_bind.clone();
    let port = cli.monitor_port;
    let cors = cli.monitor_cors;
    let server = tokio::spawn(async move {
        trader_bot::monitoring::serve(Arc::clone(&state), &bind, port, cors).await
    });
    let refresh = tokio::spawn(async move { runner.run().await });

    tokio::select! {
        result = server => {
            match result {
                Ok(Ok(())) => info!("Monitoring server stopped"),
                // A bind failure must exit non-zero (review item 17).
                Ok(Err(e)) => {
                    error!("Monitoring server failed: {e}");
                    std::process::exit(1);
                }
                Err(e) => {
                    error!("Monitoring server task panicked: {e}");
                    std::process::exit(1);
                }
            }
        }
        result = refresh => {
            if let Err(e) = result {
                error!("Monitoring refresh loop failed: {e}");
            }
        }
    }
}
