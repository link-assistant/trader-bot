---
bump: minor
---

### Added
- Live multi-exchange streaming in the monitoring web view: the browser opens
  direct public WebSocket feeds (Binance trade stream, Kraken ticker channel,
  Coinbase Exchange matches channel, Bitfinex trades channel — no API keys, no
  proxy) and shows per-venue status, last price and update time in a
  "Live exchange streams" panel (`web/streams.js`). Unreachable venues degrade
  to an error row with capped reconnect backoff instead of breaking the page.
- Data collection with caching:
  - Server-side TTL cache (`monitoring::TtlCache`) for collected live feed
    data: refreshes inside the TTL window reuse the fresh cached batch instead
    of re-hitting the venue, and a venue failure serves the last good batch as
    a stale fallback while feed health honestly records the failure. Enabled
    with `--monitor-cache-ttl` / `TRADER_BOT_MONITOR_CACHE_TTL` (default 10s,
    `0` disables), configured through the `lino-arguments` boundary.
  - Browser-side IndexedDB cache (`web/cache.js`) for the last good overview
    payload, following the associative tech stack's browser storage guidance
    (the `doublets-web` compatibility target): an API outage or server restart
    shows the cached payload with a "cached" badge instead of falling straight
    back to the static demo. The native link store from the stack (`link-cli`)
    requires Rust 1.89+, above this crate's MSRV (1.85), so the native cache
    stays a plain in-memory map.
- Browser smoke test now waits for the streams panel and tolerates
  WebSocket handshake failures (venue reachability is environment-dependent);
  it also uses `domcontentloaded` because open WebSocket connections can hold
  `networkidle0` off indefinitely.