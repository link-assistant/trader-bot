import {
  createChart,
  ColorType,
  CrosshairMode,
  LineStyle,
  LineType,
} from 'lightweight-charts';
import {
  createColorScale,
  createHeatmapSeries,
} from '@tradingview/lwc-plugin-heatmap-series';

const { createElement, useEffect, useRef, useState } = window.React;
const html = window.htm.bind(createElement);

const POLL_MS = 5000;
const PROJECTION_SECONDS = 300;
const DEFAULT_API_BASE = 'api/v1';
const DEMO_DATA_URL = 'data/overview.json';

/**
 * Resolves the API base URL.
 *
 * Priority: `?api=` query parameter, then `window.TRADER_BOT_API_BASE`,
 * then the same-origin default (`api/v1`). Relative bases work both on the
 * Rust server (mounted at `/`) and on GitHub Pages (mounted at a subpath).
 */
function resolveApiBase() {
  const params = new URLSearchParams(window.location.search);
  const fromQuery = params.get('api');
  const base = fromQuery || window.TRADER_BOT_API_BASE || DEFAULT_API_BASE;
  return base.replace(/\/+$/, '');
}

/** Parses a Decimal or number into a finite JS number, or null. */
function num(value) {
  if (value === null || value === undefined) {
    return null;
  }
  const parsed = typeof value === 'number' ? value : Number(value);
  return Number.isFinite(parsed) ? parsed : null;
}

/** Parses a Money object ({amount, currency}) or a scalar into a number. */
function money(value) {
  if (value === null || value === undefined) {
    return null;
  }
  if (typeof value === 'object') {
    return num(value.amount);
  }
  return num(value);
}

/** Converts an RFC3339 timestamp to UNIX seconds for lightweight-charts. */
function toTime(iso) {
  return Math.floor(Date.parse(iso) / 1000);
}

async function fetchOverview(apiBase) {
  const response = await fetch(`${apiBase}/overview`);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }
  return response.json();
}

/** Loads the committed static demo payload (GitHub Pages fallback). */
async function fetchDemoOverview() {
  const response = await fetch(DEMO_DATA_URL);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }
  return response.json();
}

/**
 * Builds the chart view: exchange price line, blue likelihood stripes
 * (heatmap), dashed trend continuation toward the most likely stripe, and
 * min/max price-at-time overlays.
 */
function createChartView(container) {
  const chart = createChart(container, {
    autoSize: true,
    layout: {
      background: { type: ColorType.Solid, color: '#0d1117' },
      textColor: '#9aa4b2',
    },
    grid: {
      vertLines: { color: '#1c2430' },
      horzLines: { color: '#1c2430' },
    },
    rightPriceScale: { borderColor: '#2a3441' },
    timeScale: { borderColor: '#2a3441', timeVisible: true },
    crosshair: { mode: CrosshairMode.Normal },
  });

  const priceSeries = chart.addLineSeries({ color: '#2962ff', lineWidth: 2 });

  const projectionSeries = chart.addLineSeries({
    color: '#8ab4ff',
    lineWidth: 1,
    lineType: LineType.Dashed,
    priceLineVisible: false,
    lastValueVisible: false,
    crosshairMarkerVisible: false,
  });

  const heatmap = createHeatmapSeries(chart, {
    cellShader: createColorScale({
      // Blue stripes: opacity tracks the prediction-market likelihood.
      stops: [
        'rgba(41, 98, 255, 0.05)',
        'rgba(41, 98, 255, 0.30)',
        'rgba(41, 98, 255, 0.85)',
      ],
      domain: [0, 1],
      steps: 24,
    }),
    cellGap: 1,
    cellBorderWidth: 0,
    priceLineVisible: false,
    lastValueVisible: false,
  });

  let overlayLines = [];
  let lastSymbol = null;

  return {
    update(data, symbol) {
      const history = (data.history && data.history[symbol]) || [];
      const points = history
        .map((point) => ({
          time: toTime(point.updated_at),
          value: money(point.last_price),
        }))
        .filter((point) => point.value !== null);
      priceSeries.setData(points);

      // Blue horizontal stripes: one heatmap column per band snapshot.
      const bandHistory = (data.band_history && data.band_history[symbol]) || [];
      heatmap.setData(
        bandHistory.map((entry) => ({
          time: toTime(entry.captured_at),
          cells: entry.bands.map((band) => ({
            low: band.low,
            high: band.high,
            amount: band.probability,
          })),
        })),
      );

      // Dashed continuation from the last price toward the most likely stripe.
      const projection = [];
      if (points.length > 0 && bandHistory.length > 0) {
        const latest = bandHistory[bandHistory.length - 1];
        const mostLikely = latest.bands.reduce((best, band) =>
          band.probability > best.probability ? band : best,
        );
        const target = (mostLikely.low + mostLikely.high) / 2;
        const last = points[points.length - 1];
        projection.push({ time: last.time, value: last.value });
        projection.push({ time: last.time + PROJECTION_SECONDS, value: target });
      }
      projectionSeries.setData(projection);

      // Min/max price-at-time overlays from the latest 24h high/low.
      for (const line of overlayLines) {
        priceSeries.removePriceLine(line);
      }
      overlayLines = [];
      const latest = (data.prices || []).find((price) => price.symbol === symbol);
      if (latest) {
        const high = money(latest.high_24h);
        const low = money(latest.low_24h);
        if (high !== null) {
          overlayLines.push(
            priceSeries.createPriceLine({
              price: high,
              color: '#26a69a',
              lineWidth: 1,
              lineStyle: LineStyle.Dotted,
              axisLabelVisible: true,
              title: '24h high',
            }),
          );
        }
        if (low !== null) {
          overlayLines.push(
            priceSeries.createPriceLine({
              price: low,
              color: '#ef5350',
              lineWidth: 1,
              lineStyle: LineStyle.Dotted,
              axisLabelVisible: true,
              title: '24h low',
            }),
          );
        }
      }

      if (symbol !== lastSymbol) {
        chart.timeScale().fitContent();
        lastSymbol = symbol;
      }
    },
    remove() {
      chart.remove();
    },
  };
}

function SymbolTabs({ symbols, selected, onSelect }) {
  return html`
    <nav class="tabs">
      ${symbols.map(
        (symbol) => html`
          <button
            key=${symbol}
            class="tab ${symbol === selected ? 'active' : ''}"
            onClick=${() => onSelect(symbol)}
          >${symbol}</button>
        `,
      )}
    </nav>
  `;
}

function OrdersPanel({ orders }) {
  const accounts = Object.entries((orders && orders.orders) || {});
  const totalBuy = money(orders && orders.total_buy_value);
  const totalSell = money(orders && orders.total_sell_value);

  return html`
    <section class="panel">
      <h2>How the bot trades</h2>
      ${accounts.length === 0
        ? html`<p class="muted">No planned orders yet.</p>`
        : accounts.map(
            ([accountId, list]) => html`
              <div key=${accountId} class="account">
                <h3>${accountId}</h3>
                <table>
                  <thead>
                    <tr>
                      <th>Symbol</th>
                      <th>Side</th>
                      <th>Lots</th>
                      <th>Est. price</th>
                      <th>Est. value</th>
                      <th>Current %</th>
                      <th>Target %</th>
                      <th>Reason</th>
                    </tr>
                  </thead>
                  <tbody>
                    ${list.map(
                      (order, index) => html`
                        <tr
                          key=${index}
                          class=${order.direction === 'BUY' ? 'buy' : 'sell'}
                        >
                          <td>${order.symbol}</td>
                          <td>${order.direction}</td>
                          <td>${order.lots}</td>
                          <td>${money(order.estimated_price)}</td>
                          <td>${money(order.estimated_value)}</td>
                          <td>${num(order.current_percent)}</td>
                          <td>${num(order.target_percent)}</td>
                          <td>${order.reason ?? ''}</td>
                        </tr>
                      `,
                    )}
                  </tbody>
                </table>
              </div>
            `,
          )}
      <p class="totals">
        Total buy: <strong>${totalBuy ?? 0}</strong> · Total sell:
        <strong>${totalSell ?? 0}</strong>
      </p>
    </section>
  `;
}

function App() {
  const [data, setData] = useState(null);
  const [symbol, setSymbol] = useState(null);
  const [error, setError] = useState(null);
  const [demo, setDemo] = useState(false);
  const [lastFetch, setLastFetch] = useState(null);
  const containerRef = useRef(null);
  const viewRef = useRef(null);
  const demoRef = useRef(false);

  useEffect(() => {
    let cancelled = false;
    let timer = null;
    const apiBase = resolveApiBase();
    const stop = () => {
      if (timer) {
        clearInterval(timer);
        timer = null;
      }
    };

    const poll = async () => {
      try {
        const overview = await fetchOverview(apiBase);
        if (cancelled) {
          return;
        }
        setData(overview);
        setDemo(false);
        setError(null);
        setLastFetch(new Date());
      } catch (err) {
        if (cancelled) {
          return;
        }
        // Live API unreachable: fall back to the static demo payload so the
        // view still works (e.g. the GitHub Pages deployment).
        try {
          const demoOverview = await fetchDemoOverview();
          if (cancelled) {
            return;
          }
          setData(demoOverview);
          setDemo(true);
          demoRef.current = true;
          setError(null);
          setLastFetch(new Date());
          stop(); // demo data is static — no need to keep polling
        } catch {
          if (!cancelled) {
            setError(String(err));
          }
        }
      }
    };

    poll().then(() => {
      if (!cancelled && !demoRef.current) {
        timer = setInterval(poll, POLL_MS);
      }
    });
    return () => {
      cancelled = true;
      stop();
    };
  }, []);

  // Keep the selected symbol valid.
  useEffect(() => {
    if (!data) {
      return;
    }
    const symbols = (data.prices || []).map((price) => price.symbol);
    if (symbols.length === 0) {
      return;
    }
    if (!symbol || !symbols.includes(symbol)) {
      setSymbol(symbols[0]);
    }
  }, [data, symbol]);

  // Create the chart once the container exists.
  useEffect(() => {
    if (!containerRef.current || viewRef.current) {
      return undefined;
    }
    viewRef.current = createChartView(containerRef.current);
    return () => {
      viewRef.current.remove();
      viewRef.current = null;
    };
  }, []);

  // Push fresh data into the chart.
  useEffect(() => {
    if (data && symbol && viewRef.current) {
      viewRef.current.update(data, symbol);
    }
  }, [data, symbol]);

  const symbols = data ? (data.prices || []).map((price) => price.symbol) : [];

  return html`
    <div class="app">
      <header>
        <h1>Prices vs Prediction Markets</h1>
        <div class="status">
          ${demo
            ? html`<span
                class="demo-badge"
                title="No live API reachable — showing the static demo payload"
                >demo</span>`
            : null}
          ${error
            ? html`<span class="error">refresh failed: ${error}</span>`
            : html`<span class="muted">
                updated ${lastFetch ? lastFetch.toLocaleTimeString() : '—'}
              </span>`}
        </div>
      </header>
      ${symbols.length > 0
        ? html`<${SymbolTabs}
            symbols=${symbols}
            selected=${symbol}
            onSelect=${setSymbol}
          />`
        : null}
      <div ref=${containerRef} class="chart"></div>
      <${OrdersPanel} orders=${data ? data.orders : null} />
    </div>
  `;
}

window.ReactDOM.createRoot(document.getElementById('root')).render(html`<${App} />`);