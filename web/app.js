import {
  ColorType,
  CrosshairMode,
  LineSeries,
  LineStyle,
  createChart,
  createSeriesMarkers,
} from 'lightweight-charts';
import { createHeatmapSeries } from '@tradingview/lwc-plugin-heatmap-series';
import { StreamsPanel } from './streams.js';
import { cacheGet, cachePut } from './cache.js';

const { createElement, useEffect, useRef, useState } = window.React;
const html = window.htm.bind(createElement);

const POLL_MS = 5000;
const DEFAULT_API_BASE = 'api/v1';
const DEMO_DATA_URL = 'data/overview.json';
// IndexedDB key for the last good overview payload (web/cache.js).
const OVERVIEW_CACHE_KEY = 'overview';
// Shared time grid for the chart. The price line and the stripe columns are
// bucketed onto the same timestamps (one logical bar per unique time), and
// the column count is capped so `fitContent()` keeps every bar on screen:
// lightweight-charts shows at most ~2 bars per pixel of time scale, and
// beyond that the left edge — the price line — is clipped out of the
// viewport. `DEFAULT_BAR_SECONDS` is the finest resolution the grid uses.
const MAX_STRIPE_COLUMNS = 1000;
const DEFAULT_BAR_SECONDS = 300;
// Conservative bar budget for the viewport-aware grid: ~0.5px per bar is the
// time scale's minimum spacing; the offset covers the right price scale and
// margins.
const MIN_BAR_PIXELS = 0.55;
const TIME_SCALE_OFFSET_PIXELS = 120;
// Stripe alpha ramp: equal steps from the first visible level up to the
// maximum (0.45 — twice as transparent as the old 0.90 cap so the amber
// price line stays readable over the stripes). The fully transparent (0)
// step is never used: the ramp starts at the first visible level.
const STRIPE_MAX_ALPHA = 0.45;
const STRIPE_ALPHA_STEPS = 9;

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

/**
 * Converts a timestamp to UNIX seconds for lightweight-charts.
 *
 * Safari's date parser is strict about ISO-8601, so fractional seconds
 * (RFC3339 nanoseconds) are stripped and a missing UTC designator is added.
 * Returns null when the value cannot be parsed.
 */
function toTime(value) {
  if (typeof value === 'number' && Number.isFinite(value)) {
    return Math.floor(value);
  }
  if (typeof value !== 'string' || value.length === 0) {
    return null;
  }
  let text = value.replace(/[.,]\d+/, '');
  if (!/(?:Z|[+-]\d{2}:?\d{2})$/i.test(text)) {
    text += 'Z';
  }
  const ms = Date.parse(text);
  return Number.isFinite(ms) ? Math.floor(ms / 1000) : null;
}

/** Seconds elapsed since an ISO timestamp (for staleness display). */
function ageSeconds(iso) {
  const time = toTime(iso);
  if (time === null) {
    return null;
  }
  return Math.max(0, Math.floor(Date.now() / 1000) - time);
}

async function fetchJson(url) {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }
  return response.json();
}

function fetchOverview(apiBase) {
  return fetchJson(`${apiBase}/overview`);
}

function fetchHealth(apiBase) {
  return fetchJson(`${apiBase}/health`);
}

/**
 * Linearly interpolates band probabilities between neighbouring snapshots.
 *
 * Bands from consecutive snapshots share price boundaries, so probabilities
 * are interpolated per band index.
 */
function interpolateBands(entries, time) {
  if (time <= entries[0].time) {
    return entries[0].bands;
  }
  const last = entries[entries.length - 1];
  if (time >= last.time) {
    return last.bands;
  }
  const after = entries.findIndex((entry) => entry.time >= time);
  const before = entries[after - 1];
  const span = entries[after].time - before.time;
  const t = span > 0 ? (time - before.time) / span : 0;
  const count = Math.min(before.bands.length, entries[after].bands.length);
  const bands = [];
  for (let index = 0; index < count; index += 1) {
    const a = before.bands[index];
    const b = entries[after].bands[index];
    bands.push({
      low: a.low,
      high: a.high,
      probability: a.probability + (b.probability - a.probability) * t,
    });
  }
  return bands;
}

// Number of equal-width price buckets every band snapshot is resampled onto.
// Shared grid boundaries make snapshots comparable per index, so the
// heatmap renders as clean equal-height horizontal stripes.
const STRIPE_GRID_BUCKETS = 40;

/** Evaluates a piecewise-linear CDF (list of [price, cumulative] points). */
function cdfAt(cdf, price) {
  if (price <= cdf[0][0]) {
    return cdf[0][1];
  }
  const last = cdf[cdf.length - 1];
  if (price >= last[0]) {
    return last[1];
  }
  for (let i = 1; i < cdf.length; i += 1) {
    if (cdf[i][0] >= price) {
      const [p0, c0] = cdf[i - 1];
      const [p1, c1] = cdf[i];
      return c0 + ((price - p0) / (p1 - p0)) * (c1 - c0);
    }
  }
  return last[1];
}

/**
 * Computes a quantile of a band snapshot (REQ-014).
 *
 * Bands tile the price axis: each band covers `[low, high)` and carries its
 * share of the predicted distribution's mass. Walking the bands and treating
 * the mass as uniformly distributed inside each band gives the price below
 * which `q` of the probability mass lies (linear interpolation within the
 * band that contains the quantile).
 */
function quantileFromBands(bands, q) {
  let cumulative = 0;
  for (const band of bands) {
    const mass = band.probability || 0;
    if (mass <= 0) continue;
    if (cumulative + mass >= q) {
      const within = (q - cumulative) / mass;
      return band.low + within * (band.high - band.low);
    }
    cumulative += mass;
  }
  const last = bands[bands.length - 1];
  return last ? last.high : null;
}

/**
 * Resamples every band snapshot onto one shared, fixed price grid.
 *
 * Raw snapshots have per-snapshot bucket boundaries (the distribution shifts
 * with the price), so interpolating them band-by-band yields mismatched cell
 * heights. Treating each snapshot as a piecewise-linear density, building its
 * normalized CDF, and sampling CDF differences over a global grid gives every
 * snapshot identical boundaries — equal-width buckets — which is what makes
 * the stripes render as uniform horizontal bands.
 */
function resampleBands(entries) {
  if (entries.length === 0) {
    return [];
  }
  let min = Infinity;
  let max = -Infinity;
  for (const entry of entries) {
    for (const band of entry.bands) {
      if (band.low < min) min = band.low;
      if (band.high > max) max = band.high;
    }
  }
  if (!Number.isFinite(min) || max <= min) {
    return [];
  }
  const width = (max - min) / STRIPE_GRID_BUCKETS;
  const edges = [];
  for (let i = 0; i <= STRIPE_GRID_BUCKETS; i += 1) {
    edges.push(min + i * width);
  }
  return entries.map((entry) => {
    const total = entry.bands.reduce((sum, band) => sum + band.probability, 0) || 1;
    const cdf = [[entry.bands[0].low, 0]];
    let cumulative = 0;
    for (const band of entry.bands) {
      cumulative += band.probability / total;
      cdf.push([band.high, cumulative]);
    }
    const masses = [];
    for (let i = 0; i < STRIPE_GRID_BUCKETS; i += 1) {
      const lo = cdfAt(cdf, edges[i]);
      const hi = cdfAt(cdf, edges[i + 1]);
      masses.push(Math.max(0, hi - lo));
    }
    const massSum = masses.reduce((sum, mass) => sum + mass, 0) || 1;
    return {
      time: entry.time,
      bands: masses.map((mass, i) => ({
        low: edges[i],
        high: edges[i + 1],
        probability: mass / massSum,
      })),
    };
  });
}

/**
 * Computes the shared time-grid step (seconds) for price buckets and stripe
 * columns.
 *
 * lightweight-charts assigns one logical bar per unique timestamp and
 * `fitContent()` can only show a bounded number of them (~2 bars per pixel of
 * time scale); beyond that the left edge — where the price line lives — is
 * clipped out of the viewport. The step is therefore chosen so the whole span
 * (price history through the prediction horizon) fits the bar budget for the
 * current container width, never finer than `DEFAULT_BAR_SECONDS`.
 */
function computeGridStep(times, containerWidth) {
  if (times.length === 0) {
    return DEFAULT_BAR_SECONDS;
  }
  let start = Infinity;
  let end = -Infinity;
  for (const time of times) {
    if (time < start) start = time;
    if (time > end) end = time;
  }
  if (!(end > start)) {
    return DEFAULT_BAR_SECONDS;
  }
  const width = containerWidth > 0 ? containerWidth : 1000;
  const maxBars = Math.max(
    250,
    Math.min(MAX_STRIPE_COLUMNS, Math.floor((width - TIME_SCALE_OFFSET_PIXELS) / MIN_BAR_PIXELS)),
  );
  return Math.max(DEFAULT_BAR_SECONDS, Math.ceil((end - start) / maxBars));
}

/**
 * Buckets price history onto the shared time grid.
 *
 * `points` must be in chronological order (the caller sorts them). Buckets are
 * epoch-aligned (`floor(time / step) * step`) so they land on the exact
 * timestamps of the stripe columns; each bucket keeps the last price seen in
 * it. The raw latest point is kept at its exact time so the line ends at the
 * freshest price.
 *
 * Bucket times are clamped to the earliest raw point: epoch alignment can
 * floor the first bucket up to a full step *before* the first real price,
 * which would render the line starting before any data existed (and outside
 * the chart's viewport).
 */
function bucketPoints(points, step) {
  if (points.length === 0) {
    return [];
  }
  const firstTime = points[0].time;
  const buckets = new Map();
  for (const point of points) {
    buckets.set(Math.max(Math.floor(point.time / step) * step, firstTime), point.value);
  }
  const bucketed = [];
  for (const [time, value] of buckets) {
    bucketed.push({ time, value });
  }
  const latest = points[points.length - 1];
  const last = bucketed[bucketed.length - 1];
  if (!last || last.time !== latest.time) {
    bucketed.push({ time: latest.time, value: latest.value });
  }
  return bucketed;
}

/**
 * Densifies band snapshots into a continuous stripe field.
 *
 * Columns sit on the epoch-aligned shared grid (`step` seconds apart, the same
 * timestamps as the price buckets) so the heatmap plugin tiles them into
 * contiguous columns; interpolating between snapshots — and extending the
 * last snapshot to the prediction markets' resolution horizon — keeps the
 * stripes reading as horizontal bands.
 */
function densifyStripes(entries, horizon, step) {
  if (entries.length === 0) {
    return [];
  }
  const start = Math.floor(entries[0].time / step) * step;
  const end = Math.max(entries[entries.length - 1].time, horizon ?? 0);

  const columns = [];
  for (let time = start; time <= end; time += step) {
    columns.push({ time, bands: interpolateBands(entries, time) });
  }

  return columns.map((column) => ({
    time: column.time,
    cells: column.bands.map((band) => ({
      low: band.low,
      high: band.high,
      amount: band.probability,
    })),
  }));
}

/** Builds chart markers (R6) from the bot's trade history. */
function buildTradeMarkers(trades, symbol) {
  return (trades || [])
    .filter((trade) => trade.symbol === symbol)
    .map((trade) => {
      const time = toTime(trade.created_at);
      if (time === null) {
        return null;
      }
      const buy = trade.direction === 'buy';
      return {
        time,
        position: buy ? 'aboveBar' : 'belowBar',
        color: buy ? '#26a69a' : '#ef5350',
        shape: buy ? 'arrowUp' : 'arrowDown',
        text: `${buy ? 'BUY' : 'SELL'} ${trade.filled_lots}/${trade.quantity_lots} ${trade.status}`,
      };
    })
    .filter((marker) => marker !== null)
    .sort((a, b) => a.time - b.time);
}

/**
 * Builds the chart view: exchange price line, blue likelihood stripes
 * (heatmap), dashed trend continuation toward the most likely stripe spanning
 * the prediction markets' resolution horizon, min/max price-at-time overlays
 * derived from the prediction markets, and trade markers.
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
    // Keep the stripe field behind the price line and markers when hovering.
    hoveredSeriesOnTop: false,
  });

  // Amber price line — deliberately distinct from the blue likelihood stripes.
  const priceSeries = chart.addSeries(LineSeries, {
    color: '#ffb74d',
    lineWidth: 2,
  });

  // Dashed continuation toward the most likely stripe. The horizon is the
  // prediction markets' resolution (close) time, not a fixed short span.
  const projectionSeries = chart.addSeries(LineSeries, {
    color: '#8ab4ff',
    lineWidth: 1,
    lineStyle: LineStyle.Dashed,
    priceLineVisible: false,
    lastValueVisible: false,
    crosshairMarkerVisible: false,
  });

  // Blue horizontal stripes: opacity tracks the prediction-market likelihood.
  // Alpha is normalized against the strongest band currently on screen so
  // even low-mass distributions render with visible contrast. The ramp uses
  // equal steps (0.05 apart) from the first visible level up to
  // STRIPE_MAX_ALPHA; the fully transparent (0) step is unused.
  let stripeMax = 1;
  const heatmap = createHeatmapSeries(chart, {
    cellShader: (amount) => {
      if (!(amount > 0)) {
        return 'rgba(41, 98, 255, 0)';
      }
      const t = Math.min(1, Math.max(0, amount / stripeMax));
      const level = Math.max(1, Math.ceil(t * STRIPE_ALPHA_STEPS));
      const alpha = (STRIPE_MAX_ALPHA * level) / STRIPE_ALPHA_STEPS;
      return `rgba(41, 98, 255, ${alpha.toFixed(3)})`;
    },
    cellGap: 0,
    cellBorderWidth: 0,
    priceLineVisible: false,
    lastValueVisible: false,
  });

  // Time-varying prediction percentiles (REQ-014): p10/p50/p90 lines derived
  // from the band history, so the predicted range moves as predictions evolve
  // instead of being flat horizontal lines.
  const p10Series = chart.addSeries(LineSeries, {
    color: '#ab47bc',
    lineWidth: 1,
    lineStyle: LineStyle.Dashed,
    priceLineVisible: false,
    lastValueVisible: false,
    crosshairMarkerVisible: false,
    title: ' p10',
  });
  const p50Series = chart.addSeries(LineSeries, {
    color: '#ce93d8',
    lineWidth: 1,
    lineStyle: LineStyle.Solid,
    priceLineVisible: false,
    lastValueVisible: false,
    crosshairMarkerVisible: false,
    title: ' p50',
  });
  const p90Series = chart.addSeries(LineSeries, {
    color: '#ab47bc',
    lineWidth: 1,
    lineStyle: LineStyle.Dashed,
    priceLineVisible: false,
    lastValueVisible: false,
    crosshairMarkerVisible: false,
    title: ' p90',
  });

  const markers = createSeriesMarkers(priceSeries, []);

  let overlayLines = [];
  let lastSymbol = null;
  let lastPricePoints = [];
  let lastStripeColumns = 0;
  let lastHorizon = null;
  // Explicit viewport control: Lightweight Charts recalculates the time scale
  // whenever series data changes (setData / update), which can slide the
  // visible range off the rendered price line without any user input (the
  // browser-smoke regression guard caught exactly that). Until the user
  // interacts, keep the viewport covering the full data range; afterwards,
  // respect their zoom and pan.
  let userInteracted = false;
  const markInteracted = () => {
    userInteracted = true;
  };
  container.addEventListener('wheel', markInteracted, { passive: true });
  container.addEventListener('pointerdown', markInteracted);
  container.addEventListener('touchstart', markInteracted, { passive: true });

  function ensureViewCoversData() {
    if (userInteracted || lastPricePoints.length === 0) {
      return;
    }
    const from = lastPricePoints[0].time;
    const to = Math.max(lastPricePoints[lastPricePoints.length - 1].time, lastHorizon ?? 0);
    const visible = chart.timeScale().getVisibleRange();
    if (!visible || visible.from > from || visible.to < to) {
      chart.timeScale().setVisibleRange({ from, to });
    }
  }

  // Debug hook for the browser smoke test (CI): reports what the chart
  // actually renders — the visible range and the first/last rendered price
  // points — so the "price inside the viewport" assertion is tied to the
  // rendered chart rather than the API payload. Both ends are reported
  // because the regression this guards against clipped the left edge.
  window.__monitorDebug = {
    visibleRange: () => chart.timeScale().getVisibleRange(),
    firstPriceTime: () => (lastPricePoints.length > 0 ? lastPricePoints[0].time : null),
    latestPriceTime: () =>
      lastPricePoints.length > 0 ? lastPricePoints[lastPricePoints.length - 1].time : null,
    pricePointCount: () => lastPricePoints.length,
    stripeColumnCount: () => lastStripeColumns,
  };

  return {
    update(data, symbol) {
      // Exchange price history (raw, one point per recorded price). Sorted
      // chronologically: lightweight-charts requires chronological data, and
      // the server's history is appended in arrival order (a cached market
      // batch could in principle carry an older timestamp than the previous
      // refresh's live ticker).
      const history = (data.history && data.history[symbol]) || [];
      const rawPoints = history
        .map((point) => ({
          time: toTime(point.updated_at),
          value: money(point.last_price),
        }))
        .filter((point) => point.value !== null && point.time !== null)
        .sort((a, b) => a.time - b.time);

      // Prediction-market resolution horizon (R3): the stripes and the dashed
      // projection extend to the latest market close time.
      const predictions = (data.predictions && data.predictions[symbol]) || [];
      const closeTimes = predictions
        .map((market) => toTime(market.close_time))
        .filter((time) => time !== null);
      const horizon = closeTimes.length > 0 ? Math.max(...closeTimes) : null;

      // Blue horizontal stripes: densified band history tiled across the whole
      // time frame (including the resolution horizon).
      const bandHistory = (data.band_history && data.band_history[symbol]) || [];
      const bandEntries = bandHistory
        .map((entry) => ({
          time: toTime(entry.captured_at),
          bands: entry.bands || [],
        }))
        .filter((entry) => entry.time !== null && entry.bands.length > 0)
        .sort((a, b) => a.time - b.time);

      // Shared time grid: price buckets and stripe columns land on the same
      // timestamps and the total bar count fits the viewport, so the price
      // line stays on screen after fitContent() — fine price samples next to
      // coarse stripe columns used to push it out of the visible range.
      const gridTimes = rawPoints.map((point) => point.time);
      for (const entry of bandEntries) {
        gridTimes.push(entry.time);
      }
      if (horizon !== null) {
        gridTimes.push(horizon);
      }
      const step = computeGridStep(gridTimes, container.clientWidth);

      // Bucket the price history onto the grid; the raw latest point keeps
      // its exact time so the line ends at the freshest price.
      const points = bucketPoints(rawPoints, step);
      priceSeries.setData(points);
      lastPricePoints = points;

      const stripes = densifyStripes(resampleBands(bandEntries), horizon, step);
      lastStripeColumns = stripes.length;
      let maxAmount = 0.01;
      for (const column of stripes) {
        for (const cell of column.cells) {
          if (cell.amount > maxAmount) {
            maxAmount = cell.amount;
          }
        }
      }
      stripeMax = maxAmount;
      heatmap.setData(stripes);

      // Dashed continuation from the last price toward the most likely stripe,
      // ending at the prediction markets' resolution time.
      const projection = [];
      const latestEntry = bandEntries[bandEntries.length - 1];
      if (points.length > 0 && latestEntry && horizon !== null) {
        const mostLikely = latestEntry.bands.reduce((best, band) =>
          band.probability > best.probability ? band : best,
        );
        const target = (mostLikely.low + mostLikely.high) / 2;
        const last = points[points.length - 1];
        if (horizon > last.time) {
          projection.push({ time: last.time, value: last.value });
          projection.push({ time: horizon, value: target });
        }
      }
      projectionSeries.setData(projection);

      // Price-line overlays: 24h exchange high/low. The prediction
      // percentiles (p10/p50/p90) are drawn as time-varying line series
      // below instead of flat price lines (REQ-014).
      for (const line of overlayLines) {
        priceSeries.removePriceLine(line);
      }
      overlayLines = [];
      const latestPrice = (data.prices || []).find(
        (price) => price.symbol === symbol,
      );
      if (latestPrice) {
        const high = money(latestPrice.high_24h);
        const low = money(latestPrice.low_24h);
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
      // Time-varying prediction percentiles (REQ-014): walk the band history
      // and draw p10/p50/p90 lines that move as predictions evolve, replacing
      // the old flat horizontal p10/p90 price lines.
      const p10Points = [];
      const p50Points = [];
      const p90Points = [];
      for (const entry of bandEntries) {
        const q10 = quantileFromBands(entry.bands, 0.1);
        const q50 = quantileFromBands(entry.bands, 0.5);
        const q90 = quantileFromBands(entry.bands, 0.9);
        if (q10 !== null) p10Points.push({ time: entry.time, value: q10 });
        if (q50 !== null) p50Points.push({ time: entry.time, value: q50 });
        if (q90 !== null) p90Points.push({ time: entry.time, value: q90 });
      }
      p10Series.setData(p10Points);
      p50Series.setData(p50Points);
      p90Series.setData(p90Points);

      // Trade markers on the price chart (R6).
      markers.setMarkers(buildTradeMarkers(data.trades, symbol));

      if (symbol !== lastSymbol) {
        chart.timeScale().fitContent();
        lastSymbol = symbol;
      }
      lastHorizon = horizon;
      ensureViewCoversData();
    },
    // Real-time exchange ticks (REQ-017): append/update the latest price bar
    // from a WebSocket feed between polling refreshes. Only ticks for the
    // currently selected symbol are applied; the next overview poll
    // re-buckets the full history and takes over again.
    updateLivePrice(symbol, price) {
      if (symbol !== lastSymbol || !Number.isFinite(price) || price <= 0) {
        return;
      }
      priceSeries.update({ time: Math.floor(Date.now() / 1000), value: price });
      // Live ticks extend the series beyond the last bucket; keep the viewport
      // covering the data until the user takes over.
      ensureViewCoversData();
    },
    remove() {
      container.removeEventListener('wheel', markInteracted);
      container.removeEventListener('pointerdown', markInteracted);
      container.removeEventListener('touchstart', markInteracted);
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

// Prediction venues behind the data feeds (REQ-018): chips make the venue
// diversity visible and select which venue's prediction snapshots the chart
// uses ("All" merges every venue into one range).
function VenueBar({ venues, selected, onSelect }) {
  if (!venues || venues.length === 0) {
    return null;
  }
  return html`
    <nav class="venue-bar">
      <span class="muted">Venues:</span>
      <button
        class=${`tab ${selected === null ? 'active' : ''}`}
        onClick=${() => onSelect(null)}
      >All</button>
      ${venues.map(
        (venue) => html`
          <button
            key=${venue}
            class=${`tab ${venue === selected ? 'active' : ''}`}
            onClick=${() => onSelect(venue)}
          >${venue}</button>
        `,
      )}
    </nav>
  `;
}

// Filters prediction snapshots down to one venue (null = every venue).
// Snapshots without a provider are kept in the "All" view and dropped when
// a specific venue is selected.
function filterByVenue(data, venue) {
  if (!data || !venue || !data.predictions) {
    return data;
  }
  const predictions = {};
  for (const [symbol, snapshots] of Object.entries(data.predictions)) {
    predictions[symbol] = snapshots.filter(
      (snapshot) => snapshot.provider === venue,
    );
  }
  return { ...data, predictions };
}

function Legend() {
  return html`
    <div class="legend">
      <span><i class="swatch price"></i> price</span>
      <span><i class="swatch stripe"></i> likelihood stripes</span>
      <span><i class="swatch projection"></i> projection to resolution</span>
      <span><i class="swatch percentile"></i> prediction p10/p50/p90</span>
      <span><i class="swatch high"></i> 24h high/low</span>
    </div>
  `;
}

function WalletPanel({ wallet }) {
  if (!wallet) {
    return html`
      <section class="panel">
        <h2>Wallet</h2>
        <p class="muted">No wallet data.</p>
      </section>
    `;
  }
  return html`
    <section class="panel">
      <h2>Wallet</h2>
      <dl class="stats">
        <div>
          <dt>Cash</dt>
          <dd>${num(wallet.cash) ?? 0} ${wallet.base_currency ?? ''}</dd>
        </div>
        <div>
          <dt>Total value</dt>
          <dd>${num(wallet.total_value) ?? 0}</dd>
        </div>
        <div>
          <dt>Cash %</dt>
          <dd>${(num(wallet.cash_percentage) ?? 0).toFixed(1)}%</dd>
        </div>
        <div>
          <dt>Positions</dt>
          <dd>${wallet.position_count ?? 0}</dd>
        </div>
      </dl>
    </section>
  `;
}

function PositionsPanel({ positions }) {
  const list = positions || [];
  return html`
    <section class="panel">
      <h2>Positions</h2>
      ${list.length === 0
        ? html`<p class="muted">No open positions.</p>`
        : html`
            <table>
              <thead>
                <tr>
                  <th>Symbol</th>
                  <th>Quantity</th>
                  <th>Avg cost</th>
                  <th>Current</th>
                  <th>Market value</th>
                  <th>Unrealized PnL</th>
                </tr>
              </thead>
              <tbody>
                ${list.map(
                  (position) => html`
                    <tr key=${position.symbol}>
                      <td>${position.symbol}</td>
                      <td>${num(position.quantity)}</td>
                      <td>${num(position.average_cost)}</td>
                      <td>${num(position.current_price)}</td>
                      <td>${num(position.market_value)}</td>
                      <td class=${(num(position.unrealized_pnl) ?? 0) >= 0 ? 'gain' : 'loss'}>
                        ${num(position.unrealized_pnl)}
                      </td>
                    </tr>
                  `,
                )}
              </tbody>
            </table>
          `}
    </section>
  `;
}

function TradesPanel({ trades }) {
  const list = trades || [];
  return html`
    <section class="panel">
      <h2>Order activity</h2>
      ${list.length === 0
        ? html`<p class="muted">No orders placed yet.</p>`
        : html`
            <table>
              <thead>
                <tr>
                  <th>Order</th>
                  <th>Symbol</th>
                  <th>Side</th>
                  <th>Type</th>
                  <th>Lots</th>
                  <th>Filled</th>
                  <th>Status</th>
                  <th>Avg fill</th>
                  <th>Updated</th>
                </tr>
              </thead>
              <tbody>
                ${list.map(
                  (trade) => html`
                    <tr key=${trade.id} class=${trade.direction === 'buy' ? 'buy' : 'sell'}>
                      <td>${trade.id}</td>
                      <td>${trade.symbol}</td>
                      <td>${trade.direction}</td>
                      <td>${trade.order_type}</td>
                      <td>${trade.quantity_lots}</td>
                      <td>${trade.filled_lots}</td>
                      <td><span class="status-pill">${trade.status}</span></td>
                      <td>${num(trade.average_fill_price) ?? '—'}</td>
                      <td>${trade.updated_at ?? ''}</td>
                    </tr>
                  `,
                )}
              </tbody>
            </table>
          `}
    </section>
  `;
}

function OrdersPanel({ orders }) {
  const accounts = Object.entries((orders && orders.orders) || {});
  const totalBuy = money(orders && orders.total_buy_value);
  const totalSell = money(orders && orders.total_sell_value);

  return html`
    <section class="panel">
      <h2>Planned orders</h2>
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

// Strategy decision log (REQ-023): why the bot took each rebalance action.
function DecisionsPanel({ decisions }) {
  const list = decisions || [];
  return html`
    <section class="panel">
      <h2>Strategy decisions</h2>
      ${list.length === 0
        ? html`<p class="muted">No decisions recorded yet.</p>`
        : html`
            <table>
              <thead>
                <tr>
                  <th>When</th>
                  <th>Symbol</th>
                  <th>Exchange</th>
                  <th>Side</th>
                  <th>Lots</th>
                  <th>Reason</th>
                </tr>
              </thead>
              <tbody>
                ${list.map(
                  (decision, index) => html`
                    <tr
                      key=${index}
                      class=${decision.direction === 'buy' ? 'buy' : 'sell'}
                    >
                      <td>
                        ${decision.decided_at
                          ? html`${ageSeconds(decision.decided_at)}s ago`
                          : '—'}
                      </td>
                      <td>${decision.symbol}</td>
                      <td>${decision.exchange}</td>
                      <td>${decision.direction}</td>
                      <td>${decision.lots}</td>
                      <td>${decision.reason ?? ''}</td>
                    </tr>
                  `,
                )}
              </tbody>
            </table>
          `}
    </section>
  `;
}

function HealthPanel({ health }) {
  if (!health) {
    return null;
  }
  const feeds = Object.entries(health.feeds || {});
  return html`
    <section class="panel">
      <h2>Feed health</h2>
      <p class=${health.status === 'ok' ? 'ok' : 'warn'}>
        status: ${health.status} · v${health.version} · refreshes:
        ${health.refresh_count}
      </p>
      ${feeds.length === 0
        ? html`<p class="muted">No feeds registered.</p>`
        : html`
            <table>
              <thead>
                <tr>
                  <th>Feed</th>
                  <th>Up</th>
                  <th>Updates</th>
                  <th>Failures</th>
                  <th>Last success</th>
                  <th>Last error</th>
                </tr>
              </thead>
              <tbody>
                ${feeds.map(
                  ([feed, entry]) => html`
                    <tr key=${feed}>
                      <td>${feed}</td>
                      <td class=${entry.up ? 'ok' : 'warn'}>
                        ${entry.up ? 'up' : 'down'}
                      </td>
                      <td>${entry.updates}</td>
                      <td>${entry.failures}</td>
                      <td>
                        ${entry.last_success ?? '—'}${
                          entry.last_success
                            ? html` (${ageSeconds(entry.last_success)}s ago)`
                            : null
                        }
                      </td>
                      <td>${entry.last_error ?? ''}</td>
                    </tr>
                  `,
                )}
              </tbody>
            </table>
          `}
    </section>
  `;
}

function App() {
  const [data, setData] = useState(null);
  const [health, setHealth] = useState(null);
  const [symbol, setSymbol] = useState(null);
  const [venue, setVenue] = useState(null);
  const [error, setError] = useState(null);
  const [demo, setDemo] = useState(false);
  const [stale, setStale] = useState(false);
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
        setStale(false);
        setError(null);
        setLastFetch(new Date());
        // Persist the payload in IndexedDB so an API outage or a server
        // restart can serve the last good data instead of the static demo.
        cachePut(OVERVIEW_CACHE_KEY, overview);
        // Health is best-effort: a missing health endpoint must not break the
        // main view.
        try {
          setHealth(await fetchHealth(apiBase));
        } catch {
          setHealth(null);
        }
      } catch (err) {
        if (cancelled) {
          return;
        }
        // Live API unreachable: first try the IndexedDB cache (last good
        // payload, marked stale), then fall back to the static demo payload
        // so the view still works (e.g. the GitHub Pages deployment).
        const cached = await cacheGet(OVERVIEW_CACHE_KEY);
        if (cached && cached.value) {
          if (cancelled) {
            return;
          }
          setData(cached.value);
          setDemo(false);
          setStale(true);
          setHealth(null);
          setError(null);
          setLastFetch(new Date(cached.storedAt));
          // Keep polling: the API may come back.
          return;
        }
        try {
          const demoOverview = await fetchJson(DEMO_DATA_URL);
          if (cancelled) {
            return;
          }
          setData(demoOverview);
          setDemo(true);
          demoRef.current = true;
          setStale(false);
          setHealth(null);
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

  // Push fresh data into the chart, filtered to the selected venue (REQ-018).
  useEffect(() => {
    if (data && symbol && viewRef.current) {
      viewRef.current.update(filterByVenue(data, venue), symbol);
    }
  }, [data, symbol, venue]);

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
          ${stale
            ? html`<span
                class="demo-badge stale-badge"
                title="Live API unreachable — showing the last payload from the browser cache"
                >cached${
                  lastFetch
                    ? html` · ${Math.round(ageSeconds(lastFetch.toISOString()))}s old`
                    : null
                }</span>`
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
      <${VenueBar}
        venues=${data ? data.venues : null}
        selected=${venue}
        onSelect=${setVenue}
      />
      <${Legend} />
      <div ref=${containerRef} class="chart"></div>
      <${StreamsPanel}
        symbol=${symbol}
        onPrice=${(venue, price) => {
          // Static demo payloads are not extended with live ticks.
          if (demoRef.current || !viewRef.current) {
            return;
          }
          viewRef.current.updateLivePrice(symbol, price);
        }}
      />
      <div class="panel-grid">
        <${WalletPanel} wallet=${data ? data.wallet : null} />
        <${HealthPanel} health=${health} />
      </div>
      <${PositionsPanel} positions=${data ? data.positions : null} />
      <${TradesPanel} trades=${data ? data.trades : null} />
      <${OrdersPanel} orders=${data ? data.orders : null} />
      <${DecisionsPanel} decisions=${data ? data.decisions : null} />
    </div>
  `;
}

window.ReactDOM.createRoot(document.getElementById('root')).render(html`<${App} />`);