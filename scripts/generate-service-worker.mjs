import { createHash } from 'node:crypto'
import { readdir, readFile, writeFile } from 'node:fs/promises'
import { join, relative, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const distDir = fileURLToPath(new URL('../dist/', import.meta.url))

async function walk(directory) {
  const entries = await readdir(directory, { withFileTypes: true })
  const files = await Promise.all(entries.map(async (entry) => {
    const path = join(directory, entry.name)
    if (entry.isDirectory()) return walk(path)
    if (entry.isFile()) return [relative(distDir, path).split(sep).join('/')]
    return []
  }))
  return files.flat().sort()
}

const files = (await walk(distDir)).filter((file) => file !== 'service-worker.js' && !file.endsWith('.map'))
if (!files.includes('index.html')) throw new Error('dist/index.html is missing; run vite build first')

const hash = createHash('sha256')
hash.update('the-local-subtitler-service-worker-v1')
for (const file of files) {
  hash.update(file)
  hash.update(await readFile(join(distDir, file)))
}
const revision = hash.digest('hex').slice(0, 16)
const cacheName = `the-local-subtitler-${revision}`
const precacheFiles = files.map((file) => file === 'index.html' ? './' : `./${file}`)

const source = `const CACHE_PREFIX = 'the-local-subtitler-'
const CACHE_NAME = '${cacheName}'
const PRECACHE_FILES = ${JSON.stringify(precacheFiles, null, 2)}
const scopeUrl = self.registration.scope
const offlineUrl = new URL('./', scopeUrl).href
const precacheUrls = PRECACHE_FILES.map((file) => new URL(file, scopeUrl).href)

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(precacheUrls)),
  )
})

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    const cacheNames = await caches.keys()
    await Promise.all(
      cacheNames
        .filter((cacheName) => cacheName.startsWith(CACHE_PREFIX) && cacheName !== CACHE_NAME)
        .map((cacheName) => caches.delete(cacheName)),
    )
    await self.clients.claim()
  })())
})

self.addEventListener('fetch', (event) => {
  const { request } = event
  if (request.method !== 'GET' || !request.url.startsWith(scopeUrl)) return

  if (request.mode === 'navigate') {
    event.respondWith((async () => {
      try {
        const response = await fetch(request)
        if (response.ok) return response
        throw new Error(\`Navigation failed with status \${response.status}\`)
      } catch {
        const cache = await caches.open(CACHE_NAME)
        const cached = await cache.match(offlineUrl)
        return cached ?? Response.error()
      }
    })())
    return
  }

  event.respondWith((async () => {
    const cache = await caches.open(CACHE_NAME)
    const cached = await cache.match(request)
    if (cached) return cached
    const response = await fetch(request)
    if (response.ok) await cache.put(request, response.clone())
    return response
  })())
})
`

await writeFile(join(distDir, 'service-worker.js'), source)
console.log(`generated service worker with ${precacheFiles.length} precache entries (${revision})`)
