#!/usr/bin/env node

/**
 * Browser smoke test for the monitoring web view.
 *
 * Loads the page in headless Chrome (via puppeteer-core against the system
 * browser) and asserts that:
 *   - the chart canvas renders,
 *   - the React app mounts (no blank page),
 *   - no uncaught console errors occur,
 *   - the first and latest price points are inside the chart's visible range
 *     (via the window.__monitorDebug hook, which reports what the chart
 *     renders — both ends, because the guarded regression clipped the left
 *     edge).
 *
 * Usage:
 *   node scripts/browser-smoke.mjs <url> [--demo]
 *
 *   <url>   Page to load (live server root or static demo root).
 *   --demo  Expect the demo badge (static fallback) instead of live data.
 *
 * The Chrome executable is resolved from CHROME_PATH, falling back to common
 * system locations. Exits non-zero on any assertion failure.
 */

import { existsSync } from 'node:fs';
import puppeteer from 'puppeteer-core';

const CHROME_CANDIDATES = [
  process.env.CHROME_PATH,
  '/usr/bin/google-chrome',
  '/usr/bin/google-chrome-stable',
  '/usr/bin/chromium',
  '/usr/bin/chromium-browser',
  '/snap/bin/chromium',
].filter(Boolean);

function resolveChrome() {
  const found = CHROME_CANDIDATES.find((path) => existsSync(path));
  if (!found) {
    console.error(
      'No Chrome/Chromium executable found. Set CHROME_PATH to the browser binary.',
    );
    process.exit(2);
  }
  return found;
}

const args = process.argv.slice(2);
const url = args.find((arg) => !arg.startsWith('--'));
const expectDemo = args.includes('--demo');

if (!url) {
  console.error('Usage: node scripts/browser-smoke.mjs <url> [--demo]');
  process.exit(2);
}

const consoleErrors = [];
let failures = 0;
let browser = null;

try {
  browser = await puppeteer.launch({
    executablePath: resolveChrome(),
    headless: 'new',
    args: ['--no-sandbox', '--disable-dev-shm-usage', '--disable-gpu'],
  });

  const page = await browser.newPage();
  await page.setViewport({ width: 1280, height: 900 });

  page.on('console', (message) => {
    if (message.type() !== 'error') {
      return;
    }
    // In demo mode the API probe is expected to fail (that is what triggers
    // the static fallback), so 404s for the API base are tolerated.
    const location = message.location();
    if (expectDemo && /Failed to load resource/.test(message.text())) {
      const url = location && location.url ? location.url : '';
      if (url.includes('/api/v1/')) {
        return;
      }
    }
    // The live exchange streams open direct WebSocket connections; whether a
    // venue is reachable depends on the network environment (geo-blocks,
    // offline CI runners), so handshake failures are tolerated — the panel
    // degrades to an error row instead of breaking the page.
    if (/WebSocket connection/i.test(message.text())) {
      return;
    }
    consoleErrors.push(message.text());
  });
  page.on('pageerror', (error) => {
    consoleErrors.push(`pageerror: ${error.message}`);
  });

  // domcontentloaded (not networkidle0): the exchange streams keep WebSocket
  // connections open, which can hold networkidle off indefinitely. The
  // explicit waits below cover app mounting.
  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 30_000 });

  // The React app must mount and render the chart canvas (guards the blank
  // page regression from review item 1).
  await page.waitForSelector('.chart canvas', { timeout: 15_000 });

  // The exchange-stream panel must mount (streams.js loaded and rendered).
  await page.waitForSelector('.stream-price', { timeout: 15_000 });

  // The header must render (proves React mounted, not just an empty div).
  const headerText = await page.$eval('header h1', (el) => el.textContent);
  if (!headerText || !headerText.includes('Prices vs Prediction Markets')) {
    console.error(`Unexpected header text: ${JSON.stringify(headerText)}`);
    failures += 1;
  }

  if (expectDemo) {
    await page.waitForSelector('.demo-badge', { timeout: 15_000 });
  }

  // Wait until the chart actually has rendered price data (the first overview
  // fetch can take a while on slow runners — a fixed sleep would be a false
  // failure), then give fitContent() a moment to settle (it applies
  // asynchronously after the first layout). A timeout here is not fatal on
  // its own: the checks below report the specific failure (missing hook vs.
  // no rendered points) instead of a generic timeout error.
  await page
    .waitForFunction(
      () => {
        const debug = window.__monitorDebug;
        return Boolean(debug) && debug.pricePointCount() > 0;
      },
      { timeout: 30_000 },
    )
    .catch(() => {});
  await new Promise((resolve) => setTimeout(resolve, 1_500));

  // Blocker regression guard: the whole rendered price line must be inside
  // the viewport — both ends, because the regression this guards against
  // clipped the left edge (fine-grained price points next to thousands of
  // stripe columns pushed the price data out of fitContent's range). The
  // debug hook reports what the chart actually renders, so the assertion is
  // tied to the rendered chart rather than the API payload.
  const chartState = await page.evaluate(() => {
    const debug = window.__monitorDebug;
    if (!debug) {
      return null;
    }
    return {
      visible: debug.visibleRange(),
      firstPriceTime: debug.firstPriceTime(),
      latestPriceTime: debug.latestPriceTime(),
      pricePointCount: debug.pricePointCount(),
      stripeColumnCount: debug.stripeColumnCount(),
    };
  });
  if (!chartState) {
    console.error('window.__monitorDebug hook is missing');
    failures += 1;
  } else if (chartState.pricePointCount === 0) {
    console.error('price series rendered no points');
    failures += 1;
  } else if (chartState.latestPriceTime === null || chartState.visible === null) {
    console.error('chart reports no visible range or no latest price point');
    failures += 1;
  } else {
    const iso = (time) => new Date(time * 1000).toISOString();
    const outside = (label, time) =>
      time < chartState.visible.from || time > chartState.visible.to
        ? `${label} ${iso(time)} is outside the visible range ` +
          `[${iso(chartState.visible.from)} .. ${iso(chartState.visible.to)}]`
        : null;
    const problems = [
      outside('first price', chartState.firstPriceTime),
      outside('latest price', chartState.latestPriceTime),
    ].filter((problem) => problem !== null);
    if (problems.length > 0) {
      for (const problem of problems) {
        console.error(problem);
      }
      console.error(
        `(${chartState.pricePointCount} price points, ` +
          `${chartState.stripeColumnCount} stripe columns)`,
      );
      failures += 1;
    }
  }

  if (consoleErrors.length > 0) {
    console.error('Console errors detected:');
    for (const error of consoleErrors) {
      console.error(`  - ${error}`);
    }
    failures += 1;
  }
} catch (error) {
  console.error(`Smoke test failed: ${error.message}`);
  failures += 1;
} finally {
  if (browser) {
    await browser.close();
  }
}

if (failures > 0) {
  console.error(`Browser smoke test FAILED (${failures} problem(s)).`);
  process.exit(1);
}

console.log(`Browser smoke test passed for ${url}${expectDemo ? ' (demo)' : ''}.`);