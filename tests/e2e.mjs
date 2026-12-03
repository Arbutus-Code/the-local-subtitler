import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize } from 'node:path'
import { chromium } from 'playwright'

const types = new Map([
  ['.html', 'text/html'], ['.js', 'text/javascript'], ['.css', 'text/css'],
  ['.wasm', 'application/wasm'], ['.svg', 'image/svg+xml'], ['.woff2', 'font/woff2'], ['.map', 'application/json'],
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
await new Promise(resolve => server.listen(4174, '127.0.0.1', resolve))

const browser = await chromium.launch({ headless: true })
try {
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', error => errors.push(`pageerror: ${error.message}`))
  page.on('console', message => { if (message.type() === 'error') errors.push(`console: ${message.text()}`) })
  await page.goto('http://127.0.0.1:4174/', { waitUntil: 'networkidle' })
  await page.getByRole('button', { name: 'Load sample' }).click()
  await page.waitForSelector('textarea[aria-label="VTT output"]')
  const vtt = await page.locator('textarea[aria-label="VTT output"]').inputValue()
  if (!vtt.includes('WEBVTT') || !vtt.includes('00:00:01.000')) throw new Error('SRT to VTT output missing')
  await page.context().setOffline(true)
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
