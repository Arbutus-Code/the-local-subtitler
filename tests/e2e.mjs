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
  if (errors.length) throw new Error(errors.join('\n'))
  console.log('production offline browser e2e passed')
} finally {
  await browser.close()
  server.close()
}
