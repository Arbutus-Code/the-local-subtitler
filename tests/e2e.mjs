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

async function chooseMenu(page, buttonName, optionName) {
  await page.getByRole('button', { name: buttonName }).click()
  await page.getByRole('option', { name: optionName }).click()
}

const sampleModule = await readFile('src/lib/sample.ts', 'utf8')
function sampleFixture(name) {
  const match = sampleModule.match(new RegExp(`export const ${name} = (\`[\\s\\S]*?\`)`))
  if (!match) throw new Error(`sample fixture missing from src/lib/sample.ts: ${name}`)
  return Function(`"use strict"; return (${match[1]})`)()
}

const pasteModifier = process.platform === 'darwin' ? 'Meta' : 'Control'
async function pasteSource(page, text) {
  await page.evaluate((value) => navigator.clipboard.writeText(value), text)
  await page.locator('textarea[aria-label="Subtitle source input"]').click()
  await page.keyboard.press(`${pasteModifier}+A`)
  await page.keyboard.press(`${pasteModifier}+V`)
}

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
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
  const pastedSrt = '1\n00:00:01,000 --> 00:00:02,000\nPasted clean slate\n'
  await pasteSource(page, pastedSrt)
  const pasteTarget = page.locator('textarea[aria-label="Subtitle source input"]')
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('Pasted clean slate'))
  await pasteTarget.fill(`${pastedSrt} edit`)
  await page.getByRole('button', { name: 'Reset edits' }).click()
  await page.waitForFunction((expected) => document.querySelector('textarea[aria-label="Subtitle source input"]')?.value === expected, pastedSrt)
  await page.getByRole('button', { name: 'Clear' }).click()
  const targetTrigger = page.getByRole('button', { name: 'Target format' })
  await targetTrigger.focus()
  await page.keyboard.press('ArrowDown')
  await page.waitForSelector('[role="listbox"]')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await page.waitForFunction(() => !document.querySelector('[role="listbox"]'))
  if ((await targetTrigger.innerText()).trim() !== 'SBV') throw new Error('custom select keyboard selection failed')
  await targetTrigger.focus()
  await page.keyboard.press('ArrowDown')
  await page.waitForSelector('[role="listbox"]')
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => !document.querySelector('[role="listbox"]'))
  await chooseMenu(page, 'Target format', 'WebVTT')
  await pasteSource(page, sampleFixture('sampleSrt'))
  await page.waitForSelector('textarea[aria-label="VTT output"]')
  const vtt = await page.locator('textarea[aria-label="VTT output"]').inputValue()
  if (!vtt.includes('WEBVTT') || !vtt.includes('00:00:01.000')) throw new Error('SRT to VTT output missing')
  if (!((await page.locator('.console-strip strong').innerText()).includes('SRT'))) throw new Error('automatic SRT detection was not surfaced')
  await page.locator('textarea[aria-label="VTT output"]').fill('manual local edit')
  await page.getByRole('button', { name: 'Reset edits' }).click()
  await page.waitForFunction((expected) => document.querySelector('textarea[aria-label="VTT output"]')?.value === expected, vtt)
  const shiftField = page.getByRole('textbox', { name: 'Time shift' })
  await shiftField.fill('abc')
  if ((await shiftField.inputValue()) !== '') throw new Error('time shift accepted non-numeric input')
  await shiftField.fill('-')
  await page.waitForSelector('.control-hint.is-error')
  await shiftField.fill('+1.5')
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('00:00:02.500'))
  const sourceBeforeEdit = await page.locator('textarea[aria-label="Subtitle source input"]').inputValue()
  await page.locator('textarea[aria-label="Subtitle source input"]').fill(sourceBeforeEdit.replace('The room tone settles first.', 'The room tone settles first!'))
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('settles first!'))
  const [sourceDownload] = await Promise.all([
    page.waitForEvent('download'),
    page.getByRole('button', { name: 'Download source' }).click(),
  ])
  if (!sourceDownload.suggestedFilename().endsWith('.srt')) throw new Error('edited source download did not keep an SRT filename')
  await chooseMenu(page, 'Target format', 'Inspect only')
  await page.waitForSelector('.inspection-state')
  if ((await page.locator('textarea[aria-label="VTT output"]').count()) !== 0) throw new Error('inspect mode still produced editable output')
  if (!(await page.locator('.cue-editor[open]').count())) throw new Error('inspect mode did not open the cue table in Convert mode')
  if ((await page.locator('.mode-switch button.is-active').innerText()).trim() !== 'Convert') throw new Error('inspect mode forced the Studio workflow')
  await chooseMenu(page, 'Target format', 'WebVTT')
  await page.waitForSelector('textarea[aria-label="VTT output"]')
  await page.getByRole('button', { name: 'Studio' }).click()
  await page.waitForSelector('.cue-editor[open]')
  await page.getByLabel('Cue 1 start').fill('00:00:02.750')
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('00:00:02.750'))
  const firstCueRow = page.locator('.cue-table tbody tr').first()
  const beforeTimelineDrag = await page.locator('textarea[aria-label="VTT output"]').inputValue()
  const firstTimelineBlock = page.locator('.cue-block').first()
  const blockBox = await firstTimelineBlock.boundingBox()
  if (!blockBox) throw new Error('timeline cue block did not render')
  await page.mouse.move(blockBox.x + blockBox.width / 2, blockBox.y + blockBox.height / 2)
  await page.mouse.down()
  await page.mouse.move(blockBox.x + blockBox.width / 2 + 48, blockBox.y + blockBox.height / 2, { steps: 4 })
  await page.mouse.up()
  await page.waitForFunction((before) => document.querySelector('textarea[aria-label="VTT output"]')?.value !== before, beforeTimelineDrag)
  await page.getByRole('button', { name: 'Undo' }).click()
  await page.waitForFunction((before) => document.querySelector('textarea[aria-label="VTT output"]')?.value === before, beforeTimelineDrag)
  await firstCueRow.getByRole('button', { name: 'Split' }).click()
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('00:00:03.875'))
  await page.getByRole('button', { name: 'Undo' }).click()
  await page.waitForFunction(() => !document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('00:00:03.875'))
  await page.locator('.cue-table tbody tr').first().getByRole('button', { name: 'Delete' }).click()
  await page.waitForFunction(() => !document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('settles first!'))
  await page.getByRole('button', { name: 'Undo' }).click()
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('settles first!'))
  await page.getByRole('button', { name: 'Reset edits' }).click()
  await page.waitForFunction((expected) => document.querySelector('textarea[aria-label="Subtitle source input"]')?.value === expected, sourceBeforeEdit)
  await page.waitForFunction(() => {
    const output = document.querySelector('textarea[aria-label="VTT output"]')?.value ?? ''
    return output.includes('00:00:02.500') && !output.includes('settles first!') && !output.includes('00:00:02.750')
  })
  await chooseMenu(page, 'Target format', 'Inspect only')
  await page.waitForSelector('.inspection-state')
  if ((await page.locator('textarea[aria-label="VTT output"]').count()) !== 0) throw new Error('inspect mode still produced editable output')
  if (!(await page.locator('.cue-editor[open]').count())) throw new Error('inspect mode did not open the cue table')
  await chooseMenu(page, 'Target format', 'WebVTT')
  await page.locator('textarea[aria-label="Subtitle source input"]').fill('WEBVTT - archived capture\n\nNOTE provenance\n\ncue-one\n00:00:01.000 --> 00:00:03.000 line:80% align:end\n<v Ana>Hello</v>\n')
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('<v Ana>Hello</v>'))
  await page.getByLabel('Cue 1 text').fill('Edited')
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="VTT output"]')?.value.includes('<v Ana>Edited</v>'))
  const fidelityOutput = await page.locator('textarea[aria-label="VTT output"]').inputValue()
  for (const required of ['WEBVTT - archived capture', 'NOTE provenance', 'line:80% align:end']) {
    if (!fidelityOutput.includes(required)) throw new Error(`Studio edit dropped WebVTT fidelity metadata: ${required}`)
  }
  await page.context().setOffline(true)
  await page.reload({ waitUntil: 'domcontentloaded' })
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null)
  await chooseMenu(page, 'Target format', 'SRT')
  await pasteSource(page, sampleFixture('sampleVtt'))
  await page.waitForSelector('textarea[aria-label="SRT output"]')
  const srt = await page.locator('textarea[aria-label="SRT output"]').inputValue()
  if (!srt.includes('00:00:01,000') || srt.includes('WEBVTT')) throw new Error('offline VTT to SRT output missing')
  await chooseMenu(page, 'Target format', 'ASS')
  await pasteSource(page, sampleFixture('sampleTtml'))
  await page.waitForFunction(() => document.querySelector('textarea[aria-label="ASS output"]')?.value.includes('Dialogue: 0,0:00:01.00'))
  const ass = await page.locator('textarea[aria-label="ASS output"]').inputValue()
  if (!ass.includes('[Events]')) throw new Error('offline TTML to ASS output missing')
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
