import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize } from 'node:path'
import { chromium } from 'playwright'

const types = new Map([
  ['.html', 'text/html'], ['.js', 'text/javascript'], ['.css', 'text/css'],
  ['.wasm', 'application/wasm'], ['.svg', 'image/svg+xml'], ['.png', 'image/png'],
  ['.webmanifest', 'application/manifest+json'], ['.woff2', 'font/woff2'], ['.map', 'application/json'],
])
const server = createServer(async (request, response) => {
  try {
    const pathname = new URL(request.url, 'http://localhost').pathname
    const file = normalize(join('dist', pathname === '/' ? 'index.html' : pathname))
    if (!file.startsWith('dist')) throw new Error('bad path')
    const body = await readFile(file)
    response.writeHead(200, { 'content-type': types.get(extname(file)) ?? 'application/octet-stream' })
    response.end(body)
  } catch {
    response.writeHead(404).end('not found')
  }
})
await new Promise(resolve => server.listen(46715, '127.0.0.1', resolve))

const browser = await chromium.launch({ headless: true })
try {
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', error => errors.push(`pageerror: ${error.message}`))
  page.on('console', message => { if (message.type() === 'error') errors.push(`console: ${message.text()}`) })
  await page.goto('http://127.0.0.1:46715/', { waitUntil: 'networkidle' })
  const manifestHref = await page.locator('link[rel="manifest"]').getAttribute('href')
  if (!manifestHref) throw new Error('web app manifest link missing')
  const manifest = await page.evaluate(async (href) => {
    const manifestUrl = new URL(href, window.location.href)
    const response = await fetch(manifestUrl)
    if (!response.ok) throw new Error('web app manifest did not load')
    const manifest = await response.json()
    for (const icon of manifest.icons ?? []) {
      const iconUrl = new URL(icon.src, manifestUrl)
      const iconResponse = await fetch(iconUrl)
      if (!iconResponse.ok) throw new Error(`manifest icon did not load: ${icon.src}`)
      const image = new Image()
      image.src = iconUrl.href
      await image.decode()
      if (`${image.naturalWidth}x${image.naturalHeight}` !== icon.sizes) {
        throw new Error(`manifest icon dimensions mismatch: ${icon.src}`)
      }
    }
    return manifest
  }, manifestHref)
  if (manifest.name !== 'The Local Subtitler' || manifest.short_name !== 'Subtitler') throw new Error('manifest names incorrect')
  const iconKeys = new Set(manifest.icons.map((icon) => `${icon.sizes}:${icon.purpose}`))
  for (const required of ['192x192:any', '512x512:any', '192x192:maskable', '512x512:maskable']) {
    if (!iconKeys.has(required)) throw new Error(`manifest icon missing: ${required}`)
  }
  const linkedIconsOk = await page.evaluate(async () => {
    const links = [...document.querySelectorAll('link[rel="icon"], link[rel="apple-touch-icon"]')]
    for (const link of links) {
      const response = await fetch(link.href)
      if (!response.ok) return false
    }
    return links.length >= 4
  })
  if (!linkedIconsOk) throw new Error('linked favicon or Apple touch icon missing')
  const serviceWorkerSupported = await page.evaluate(() => 'serviceWorker' in navigator)
  if (!serviceWorkerSupported) throw new Error('service workers unsupported in verification browser')
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null)
  const serviceWorkerState = await page.evaluate(async () => {
    const registration = await navigator.serviceWorker.ready
    const cacheNames = await caches.keys()
    const cacheName = cacheNames.find((name) => name.startsWith('the-local-subtitler-'))
    const cacheKeys = cacheName
      ? (await (await caches.open(cacheName)).keys()).map((request) => new URL(request.url).pathname)
      : []
    return {
      cacheKeys,
      controlled: Boolean(navigator.serviceWorker.controller),
      scriptURL: registration.active?.scriptURL ?? '',
    }
  })
  if (!serviceWorkerState.controlled || !serviceWorkerState.scriptURL.endsWith('/service-worker.js')) {
    throw new Error('service worker did not control the production page')
  }
  if (!serviceWorkerState.cacheKeys.some((path) => path.endsWith('.wasm'))) throw new Error('service worker did not precache the WASM asset')
  if (!serviceWorkerState.cacheKeys.some((path) => path.endsWith('manifest.webmanifest'))) throw new Error('service worker did not precache the manifest')
  if (!serviceWorkerState.cacheKeys.some((path) => path.endsWith('/'))) throw new Error('service worker did not precache the application shell')
  await page.getByRole('button', { name: 'Load sample' }).click()
  await page.waitForSelector('textarea[aria-label="VTT output"]')
  const vtt = await page.locator('textarea[aria-label="VTT output"]').inputValue()
  if (!vtt.includes('WEBVTT') || !vtt.includes('00:00:01.000')) throw new Error('SRT to VTT output missing')
  await page.context().setOffline(true)
  await page.reload({ waitUntil: 'domcontentloaded' })
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null)
  await page.getByRole('button', { name: 'VTT → SRT' }).click()
  await page.getByRole('button', { name: 'Load sample' }).click()
  await page.waitForSelector('textarea[aria-label="SRT output"]')
  const srt = await page.locator('textarea[aria-label="SRT output"]').inputValue()
  if (!srt.includes('00:00:01,000') || srt.includes('WEBVTT')) throw new Error('offline VTT to SRT output missing')
  await page.getByRole('link', { name: 'Privacy' }).first().click()
  await page.waitForSelector('h1:has-text("Privacy")')
  const privacyText = await page.locator('.legal-main').innerText()
  if (!privacyText.includes('there is no conversion server')) throw new Error('privacy page did not render')
  await page.getByRole('link', { name: 'Terms' }).first().click()
  await page.waitForSelector('h1:has-text("Terms of use")')
  const termsText = await page.locator('.legal-main').innerText()
  if (!termsText.includes('published by Arbutus Code')) throw new Error('terms page did not render')
  const copyrightHref = await page.locator('.footer a', { hasText: 'Arbutus Code' }).getAttribute('href')
  if (copyrightHref !== 'https://arbutuscode.ca') throw new Error('Arbutus Code footer link missing')
  await page.locator('.footer a', { hasText: 'Apache-2.0' }).click()
  await page.waitForSelector('h1:has-text("License")')
  const licenseText = await page.locator('.legal-main').innerText()
  if (!licenseText.includes('This summary is not part of the license')) throw new Error('license summary did not render')
  if (!licenseText.includes('Apache License')) throw new Error('full license text did not render')
  const sourceHref = await page.locator('.footer a[aria-label="Source code on GitHub"]').getAttribute('href')
  if (sourceHref !== 'https://github.com/Arbutus-Code/the-local-subtitler') throw new Error('GitHub source link missing')
  if (errors.length) throw new Error(errors.join('\n'))
  console.log('production offline browser e2e passed')
} finally {
  await browser.close()
  server.close()
}
