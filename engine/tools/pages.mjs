// The real pages of desmos.com (geometry, 3d, notebook, calculator), headless: a page to try things on. Nobody is logged in and nothing is saved.
//   const p = await open('geometry');  await p.page.evaluate(...);  await p.close();
import { mayRun, playwright, turn } from './desmos.mjs';

export async function open(which, { width = 1280, height = 760, scale = 1 } = {}) {
  mayRun();
  const free = await turn(), { chromium } = playwright();
  const browser = await chromium.launch({ headless: true, args: ['--use-angle=d3d11', '--ignore-gpu-blocklist'] });
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: scale }), log = [];
  page.on('pageerror', e => log.push(e.message));
  await page.goto(`https://www.desmos.com/${which}`, { timeout: 60000 });
  await page.waitForFunction(which === 'notebook' ? () => window.Notebook : () => window.Calc, null, { timeout: 30000 });
  await sleep(2500);
  return { page, log, close: async () => { await browser.close(); free(); } };
}
export const sleep = ms => new Promise(r => setTimeout(r, ms));
