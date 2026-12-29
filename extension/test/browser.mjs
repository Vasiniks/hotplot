// A Chromium with the extension in it, on the real desmos.com.
import { execSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

// DIST=dist-dev for the development build, ALSO=folder of another extension that shall be there as well
const dist = [fileURLToPath(new URL(`../${process.env.DIST ?? 'dist'}`, import.meta.url)), process.env.ALSO].filter(Boolean).join(',');

function program() {                                          // the Chromium of this playwright, or any other that is installed
  if (process.env.CHROMIUM) return process.env.CHROMIUM;
  if (existsSync(chromium.executablePath())) return undefined;
  if (process.platform !== 'win32') return undefined;
  const cache = join(process.env.LOCALAPPDATA, 'ms-playwright');
  const found = execSync(`dir /b /ad "${cache}"`, { shell: 'cmd.exe' }).toString().split(/\r?\n/).filter(d => /^chromium-\d+$/.test(d)).sort().at(-1);
  return found && ['chrome-win64', 'chrome-win'].map(d => join(cache, found, d, 'chrome.exe')).find(existsSync);
}

export async function start({ width = 1440, height = 900 } = {}) {
  if (process.platform === 'win32' && /cs2\.exe/i.test(execSync('tasklist /FI "IMAGENAME eq cs2.exe"').toString())) throw new Error('cs2.exe is running: no browser now');
  const profile = mkdtempSync(join(tmpdir(), 'hotplot-e2e-')), executablePath = program();
  const context = await chromium.launchPersistentContext(profile, {
    // no switches for graphics: with --enable-unsafe-webgpu a computer without a graphics card gets a WebGPU that shows nothing
    ...(executablePath ? { executablePath } : { channel: 'chromium' }), headless: false, viewport: { width, height },
    args: ['--headless=new', `--disable-extensions-except=${dist}`, `--load-extension=${dist}`],
  });
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const page = context.pages()[0] ?? await context.newPage(), log = [];
  page.on('pageerror', e => log.push(`page error: ${e.message}${(e.stack ?? '').split('\n').slice(1, 4).join('')}`));
  page.on('console', m => { if ((m.type() === 'error' || process.env.LOUD) && /extension:|hotplot/i.test(m.text() + m.location().url)) log.push(`console: ${m.text()} (${m.location().url})`); });
  const open = async (path = '/calculator') => {
    await page.goto(`https://www.desmos.com${path}`, { timeout: 60000 });
    await page.locator('.hotplot-button').first().waitFor({ timeout: 30000 });
  };
  const editor = async () => {
    if (!(await page.locator('.hotplot-code').count())) await page.getByRole('button', { name: 'Code', exact: true }).click();
    const frame = page.frameLocator('iframe[title="Hotplot code"]');
    await frame.locator('.monaco-editor .view-lines').waitFor({ timeout: 12000 });
    await page.waitForFunction(() => !!document.querySelector('.hotplot-code'));
    return frame;
  };
  const real = () => page.frames().find(f => /editor\.html$/.test(f.url()));
  return { page, context, log, open, editor, real, close: async () => { await context.close(); rmSync(profile, { recursive: true, force: true, maxRetries: 5 }); } };
}
export const sleep = ms => new Promise(r => setTimeout(r, ms));
