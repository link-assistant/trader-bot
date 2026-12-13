// Real-time multi-exchange streaming for the monitoring web view.
//
// Direct browser WebSocket feeds from the top crypto exchanges — no API
// keys and no proxy (WebSocket handshakes are not subject to CORS). Each
// adapter maps the app's "BTC-USD" symbol onto the venue's own symbol and
// extracts the latest trade/ticker price from the venue's message format.
//
// Venue coverage: Binance (trade stream), Kraken (ticker channel), Coinbase
// Exchange (matches channel) and Bitfinex (trades channel). Unreachable
// venues degrade to an error row instead of breaking the page.

const { useEffect, useState } = window.React;
const html = window.htm.bind(window.React.createElement);

// Minimum gap between React state updates per exchange (message throttling;
// trade streams can deliver hundreds of messages per second).
const FLUSH_INTERVAL_MS = 500;

// Reconnect backoff ladder (capped); resets after any live price.
const RECONNECT_DELAYS_MS = [1000, 2000, 5000, 10_000, 30_000];

// "BTC-USD" -> "BTC" (base asset).
function baseAsset(symbol) {
  return symbol.split('-')[0] || symbol;
}

// Quote leg: the app tracks USD-quoted symbols; venues spell it differently.
function quoteAsset(symbol) {
  const parts = symbol.split('-');
  return parts.length > 1 ? parts[parts.length - 1] : 'USD';
}

function parseNumber(value) {
  const parsed = typeof value === 'number' ? value : Number.parseFloat(value);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
}

// Venue adapters. `url(symbol)` returns the WebSocket endpoint;
// `subscribe(ws, symbol)` is optional (some venues encode the stream in the
// URL); `parse(data)` returns the latest price or null for non-price frames.
const EXCHANGE_ADAPTERS = [
  {
    id: 'binance',
    name: 'Binance',
    // Binance has no BTC-USD spot stream — the USDT pair is the liquid
    // equivalent (`btcusd@trade` receives almost no traffic).
    url: (symbol) => {
      const quote = quoteAsset(symbol).toUpperCase();
      const pair = quote === 'USD' ? 'USDT' : quote;
      return `wss://stream.binance.com:9443/ws/${baseAsset(symbol).toLowerCase()}${pair.toLowerCase()}@trade`;
    },
    parse: (data) => {
      try {
        const frame = JSON.parse(data);
        return parseNumber(frame.p);
      } catch {
        return null;
      }
    },
  },
  {
    id: 'kraken',
    name: 'Kraken',
    url: () => 'wss://ws.kraken.com',
    subscribe: (ws, symbol) => {
      // Kraken requires the pair as an array (a scalar is rejected with
      // "Pair field must be an array") and spells it with a slash.
      ws.send(
        JSON.stringify({
          event: 'subscribe',
          pair: [symbol.replace('-', '/')],
          subscription: { name: 'ticker' },
        }),
      );
    },
    parse: (data) => {
      try {
        const frame = JSON.parse(data);
        // Ticker frames are [channelId, payload, "ticker", meta] where the
        // close price is `payload.c[0]`; heartbeats are plain objects and
        // carry no price.
        if (Array.isArray(frame) && frame[2] === 'ticker') {
          return parseNumber(frame[1]?.c?.[0]);
        }
        return null;
      } catch {
        return null;
      }
    },
  },
  {
    id: 'coinbase',
    name: 'Coinbase',
    url: () => 'wss://ws-feed.exchange.coinbase.com',
    subscribe: (ws, symbol) => {
      ws.send(
        JSON.stringify({
          type: 'subscribe',
          product_ids: [symbol],
          channels: ['matches'],
        }),
      );
    },
    parse: (data) => {
      try {
        const frame = JSON.parse(data);
        // The matches channel delivers `match` and `last_match` frames
        // (there is no plural `matches` frame type).
        if (frame.type === 'match' || frame.type === 'last_match') {
          return parseNumber(frame.price);
        }
        return null;
      } catch {
        return null;
      }
    },
  },
  {
    id: 'bitfinex',
    name: 'Bitfinex',
    url: () => 'wss://api-pub.bitfinex.com/ws/2',
    subscribe: (ws, symbol) => {
      ws.send(
        JSON.stringify({
          event: 'subscribe',
          channel: 'trades',
          symbol: `t${baseAsset(symbol)}${quoteAsset(symbol)}`,
        }),
      );
    },
    parse: (data) => {
      try {
        const frame = JSON.parse(data);
        // Trades arrive batched: [channelId, [[tradeId, msn, amount, price],
        // ...]]; a lone trade is [channelId, tradeId, amount, price]. The
        // subscription confirmation is [subId, "tbu"] and heartbeats are
        // [channelId, "hb"] — neither carries a price.
        if (!Array.isArray(frame) || typeof frame[0] !== 'number') {
          return null;
        }
        if (Array.isArray(frame[1])) {
          const last = frame[1][frame[1].length - 1];
          return Array.isArray(last) ? parseNumber(last[3]) : null;
        }
        if (typeof frame[1] === 'number' && frame.length >= 4) {
          return parseNumber(frame[3]);
        }
        return null;
      } catch {
        return null;
      }
    },
  },
];

// One venue connection with throttled price updates and capped backoff.
// Status lifecycle: connecting → connected (socket open, no price yet) →
// live (prices flowing); error on handshake/close failures. An open socket
// is not "live" until the venue actually delivers prices.
class ExchangeStream {
  constructor(adapter, symbol, onUpdate) {
    this.adapter = adapter;
    this.symbol = symbol;
    this.onUpdate = onUpdate;
    this.ws = null;
    this.attempt = 0;
    this.stopped = false;
    this.retryTimer = null;
    this.flushTimer = null;
    this.lastFlushAt = 0;
    this.pending = null;
    this.lastPrice = null;
  }

  start() {
    this.stopped = false;
    this.connect();
  }

  connect() {
    if (this.stopped) {
      return;
    }
    this.setStatus('connecting', null, null);
    let ws;
    try {
      ws = new WebSocket(this.adapter.url(this.symbol));
    } catch (err) {
      this.setStatus('error', null, String(err));
      this.scheduleReconnect();
      return;
    }
    this.ws = ws;
    ws.onopen = () => {
      if (this.stopped) {
        return;
      }
      if (this.adapter.subscribe) {
        this.adapter.subscribe(ws, this.symbol);
      }
      // Socket is up, but the venue has not delivered a price yet.
      this.setStatus('connected', null, null);
    };
    ws.onmessage = (event) => {
      if (this.stopped) {
        return;
      }
      const price = this.adapter.parse(event.data);
      if (price !== null) {
        this.attempt = 0;
        this.offerPrice(price);
      }
    };
    ws.onerror = () => {
      // Browsers report the handshake failure reason on the close event;
      // keep the generic status here and let onclose carry the detail.
      if (!this.stopped) {
        this.setStatus('error', null, 'connection failed');
      }
    };
    ws.onclose = (event) => {
      if (this.stopped) {
        return;
      }
      const reason = event.reason ? `: ${event.reason}` : '';
      this.setStatus('error', null, `disconnected${reason}`);
      this.scheduleReconnect();
    };
  }

  // Throttles price updates to at most one React state flush per
  // FLUSH_INTERVAL_MS (trailing edge included).
  offerPrice(price) {
    const now = Date.now();
    const elapsed = now - this.lastFlushAt;
    if (elapsed >= FLUSH_INTERVAL_MS) {
      this.lastFlushAt = now;
      this.pending = null;
      this.setStatus('live', price);
      return;
    }
    this.pending = price;
    if (!this.flushTimer) {
      this.flushTimer = setTimeout(() => {
        this.flushTimer = null;
        if (this.stopped) {
          return;
        }
        this.lastFlushAt = Date.now();
        const price = this.pending;
        this.pending = null;
        if (price !== null) {
          this.setStatus('live', price);
        }
      }, FLUSH_INTERVAL_MS - elapsed);
    }
  }

  setStatus(status, price, message) {
    if (price !== null && price !== undefined) {
      this.lastPrice = price;
    }
    this.onUpdate(this.adapter.id, {
      status,
      // Keep showing the last price across status changes (reconnects).
      price: price !== null && price !== undefined ? price : this.lastPrice,
      message,
      at: Date.now(),
    });
  }

  scheduleReconnect() {
    if (this.stopped || this.retryTimer) {
      return;
    }
    const delay = RECONNECT_DELAYS_MS[Math.min(this.attempt, RECONNECT_DELAYS_MS.length - 1)];
    this.attempt += 1;
    this.retryTimer = setTimeout(() => {
      this.retryTimer = null;
      this.connect();
    }, delay);
  }

  stop() {
    this.stopped = true;
    if (this.retryTimer) {
      clearTimeout(this.retryTimer);
      this.retryTimer = null;
    }
    if (this.flushTimer) {
      clearTimeout(this.flushTimer);
      this.flushTimer = null;
    }
    if (this.ws) {
      this.ws.onopen = null;
      this.ws.onmessage = null;
      this.ws.onerror = null;
      this.ws.onclose = null;
      try {
        this.ws.close();
      } catch {
        // Already closed — nothing to do.
      }
      this.ws = null;
    }
  }
}

// Owns one stream per venue for the selected symbol. `onUpdate` reports
// per-venue status (the side panel); `onPrice(id, price, at)` reports chart
// ticks from a single venue: the highest-priority venue that is currently
// live (adapter order = preference), so the chart line never jitters between
// venues that disagree on the price.
class StreamManager {
  constructor(symbol, onUpdate, onPrice) {
    this.symbol = symbol;
    this.onUpdate = onUpdate;
    this.onPrice = onPrice || null;
    this.latest = new Map();
    this.primaryVenue = null;
    this.streams = EXCHANGE_ADAPTERS.map(
      (adapter) =>
        new ExchangeStream(adapter, symbol, (id, update) => this.handleUpdate(id, update)),
    );
  }

  handleUpdate(id, update) {
    this.latest.set(id, update);
    this.onUpdate(id, update);
    if (!this.onPrice) {
      return;
    }
    const primary = this.latest.get(this.primaryVenue);
    if (!primary || primary.status !== 'live') {
      // (Re-)pick the highest-priority live venue.
      for (const adapter of EXCHANGE_ADAPTERS) {
        const state = this.latest.get(adapter.id);
        if (state && state.status === 'live') {
          this.primaryVenue = adapter.id;
          break;
        }
      }
    }
    if (this.primaryVenue === id && update.status === 'live') {
      this.onPrice(id, update.price, update.at);
    }
  }

  start() {
    for (const stream of this.streams) {
      stream.start();
    }
  }

  stop() {
    for (const stream of this.streams) {
      stream.stop();
    }
    this.latest.clear();
    this.primaryVenue = null;
  }
}

function formatPrice(price) {
  if (price === null || price === undefined) {
    return '—';
  }
  const digits = price >= 1000 ? 2 : price >= 1 ? 4 : 6;
  return `$${price.toLocaleString(undefined, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  })}`;
}

function statusCell(state) {
  if (!state) {
    return html`<td class="muted">idle</td>`;
  }
  if (state.status === 'live') {
    return html`<td class="ok">live</td>`;
  }
  if (state.status === 'connected') {
    return html`<td class="muted" title="Socket open, waiting for the first price">
      connected…
    </td>`;
  }
  if (state.status === 'connecting') {
    return html`<td class="muted">connecting…</td>`;
  }
  return html`<td class="warn" title=${state.message ?? ''}>error</td>`;
}

// Live exchange price panel: direct WebSocket feeds, no API keys. The panel
// keeps per-feed connectivity status; when `onPrice` is provided, throttled
// ticks from the primary live venue also feed the price chart in real time
// (REQ-017).
export function StreamsPanel({ symbol, onPrice }) {
  const [states, setStates] = useState({});

  useEffect(() => {
    if (!symbol) {
      return undefined;
    }
    const manager = new StreamManager(symbol, (id, update) => {
      setStates((previous) => ({ ...previous, [id]: update }));
    }, onPrice);
    manager.start();
    return () => {
      manager.stop();
      setStates({});
    };
  }, [symbol, onPrice]);

  return html`
    <section class="panel">
      <h2>Live exchange streams</h2>
      <p class="muted">
        Direct WebSocket feeds from the browser — no API keys. Prices update
        in real time while a venue is reachable; the chart's price line
        follows the highest-priority live venue.
      </p>
      <table>
        <thead>
          <tr>
            <th>Exchange</th>
            <th>Status</th>
            <th>Last price</th>
            <th>Updated</th>
          </tr>
        </thead>
        <tbody>
          ${EXCHANGE_ADAPTERS.map(
            (adapter) => html`
              <tr key=${adapter.id}>
                <td>${adapter.name}</td>
                ${statusCell(states[adapter.id])}
                <td class="stream-price">
                  ${states[adapter.id] ? formatPrice(states[adapter.id].price) : '—'}
                </td>
                <td class="muted">
                  ${states[adapter.id] && states[adapter.id].status === 'live'
                    ? new Date(states[adapter.id].at).toLocaleTimeString()
                    : '—'}
                </td>
              </tr>
            `,
          )}
        </tbody>
      </table>
    </section>
  `;
}

export { EXCHANGE_ADAPTERS, StreamManager };