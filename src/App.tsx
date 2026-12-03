import { useEffect, useRef, useState } from 'react'
import type { ChangeEvent, DragEvent } from 'react'
import { convertSubtitles, getConverterVersion, type ConversionDirection, type ConversionSuccess } from './lib/converter'
import { formatBytes, readSubtitleFile, type EncodingChoice } from './lib/fileEncoding'
import { sampleSrt, sampleVtt } from './lib/sample'
import { LegalPage, legalPageFromHash, type LegalPageKey } from './legalPages'

interface SourceMeta {
  name: string
  size: number
  encoding: string
}

const encodingOptions: Array<{ value: EncodingChoice; label: string }> = [
  { value: 'auto', label: 'Auto detect' },
  { value: 'utf-8', label: 'UTF-8' },
  { value: 'utf-16le', label: 'UTF-16 LE' },
  { value: 'utf-16be', label: 'UTF-16 BE' },
  { value: 'windows-1252', label: 'Windows-1252' },
]

function outputName(sourceName: string | undefined, direction: ConversionDirection) {
  const extension = direction === 'srt-to-vtt' ? 'vtt' : 'srt'
  if (!sourceName) return `converted.${extension}`
  return sourceName.replace(/\.(srt|vtt)$/i, '').replace(/\.[^.]+$/, '') + `.${extension}`
}

function cueLineCount(result: ConversionSuccess | null) {
  if (!result) return '0'
  return `${result.cueCount} ${result.cueCount === 1 ? 'cue' : 'cues'}`
}

function LogoMark() {
  return (
    <svg className="logo-mark" viewBox="0 0 52 52" aria-hidden="true">
      <rect x="3" y="4" width="46" height="44" rx="12" />
      <path d="M13 19h26M13 26h18M18 36h16" />
      <circle cx="39" cy="36" r="3" />
    </svg>
  )
}

function Icon({ name }: { name: 'file' | 'copy' | 'download' | 'wave' | 'shield' }) {
  const paths = {
    file: <><path d="M7 3.5h7l4 4v13H7z" /><path d="M14 3.5v4h4" /></>,
    copy: <><rect x="8" y="8" width="11" height="11" rx="2" /><path d="M5 15V5h10" /></>,
    download: <><path d="M12 4v10" /><path d="m7.5 10 4.5 4.5L16.5 10" /><path d="M5 19.5h14" /></>,
    wave: <><path d="M3 12h2l2-6 3 12 3-10 2 4h6" /></>,
    shield: <><path d="M12 3 5 6v6c0 4.5 3 7.5 7 9 4-1.5 7-4.5 7-9V6z" /><path d="m9 12 2 2 4-5" /></>,
  }
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      {paths[name]}
    </svg>
  )
}


function GitHubIcon() {
  return (
    <svg className="github-icon" viewBox="0 0 24 24" aria-hidden="true" fill="currentColor">
      <path d="M12 .8C5.7.8.7 5.8.7 12c0 5 3.2 9.2 7.7 10.7.6.1.8-.2.8-.5v-2c-3.1.7-3.8-1.3-3.8-1.3-.5-1.3-1.2-1.7-1.2-1.7-1-.7.1-.7.1-.7 1.1.1 1.7 1.1 1.7 1.1 1 1.7 2.6 1.2 3.2.9.1-.7.4-1.2.7-1.5-2.5-.3-5.1-1.2-5.1-5.5 0-1.2.4-2.2 1.1-3-.1-.3-.5-1.4.1-3 0 0 .9-.3 3.1 1.1a10.8 10.8 0 0 1 5.6 0c2.2-1.4 3.1-1.1 3.1-1.1.6 1.6.2 2.7.1 3 .7.8 1.1 1.8 1.1 3 0 4.3-2.6 5.2-5.1 5.5.4.4.8 1 .8 2.1v3.1c0 .3.2.6.8.5a11.3 11.3 0 0 0 7.7-10.7C23.3 5.8 18.3.8 12 .8Z" />
    </svg>
  )
}

const waveformPeaks = [42, 68, 34, 88, 52, 104, 72, 38, 92, 58, 112, 46, 78, 30, 96, 64, 108, 50, 84, 36, 70, 100, 44, 74, 28, 90, 56, 102, 40, 80, 32, 94, 60, 106, 48, 76]

function useLegalRoute() {
  const [route, setRoute] = useState<LegalPageKey | null>(() => legalPageFromHash(window.location.hash))

  useEffect(() => {
    function updateRoute() {
      setRoute(legalPageFromHash(window.location.hash))
      window.scrollTo({ top: 0 })
    }
    window.addEventListener('hashchange', updateRoute)
    return () => window.removeEventListener('hashchange', updateRoute)
  }, [])

  useEffect(() => {
    document.title = route
      ? `${route[0].toUpperCase()}${route.slice(1)} — The Local Subtitler`
      : 'The Local Subtitler — private subtitle conversion'
  }, [route])

  return route
}

export default function App() {
  const legalRoute = useLegalRoute()
  const [direction, setDirection] = useState<ConversionDirection>('srt-to-vtt')
  const [input, setInput] = useState('')
  const [result, setResult] = useState<ConversionSuccess | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [isConverting, setIsConverting] = useState(false)
  const [sourceFile, setSourceFile] = useState<File | null>(null)
  const [sourceMeta, setSourceMeta] = useState<SourceMeta | null>(null)
  const [encoding, setEncoding] = useState<EncodingChoice>('auto')
  const [dragging, setDragging] = useState(false)
  const [copied, setCopied] = useState(false)
  const [version, setVersion] = useState('loading')
  const fileInputRef = useRef<HTMLInputElement>(null)

  useEffect(() => {
    getConverterVersion().then(setVersion).catch(() => setVersion('unavailable'))
  }, [])

  useEffect(() => {
    if (!input.trim()) {
      setResult(null)
      setError(null)
      setIsConverting(false)
      return
    }

    let cancelled = false
    setIsConverting(true)
    const timer = window.setTimeout(() => {
      convertSubtitles(input, direction)
        .then((conversion) => {
          if (cancelled) return
          setResult(conversion)
          setError(null)
          setIsConverting(false)
        })
        .catch((reason: unknown) => {
          if (cancelled) return
          setResult(null)
          setError(reason instanceof Error ? reason.message : 'The conversion engine could not read this input.')
          setIsConverting(false)
        })
    }, 120)

    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [input, direction])

  useEffect(() => {
    if (!sourceFile) return
    let cancelled = false
    readSubtitleFile(sourceFile, encoding)
      .then((decoded) => {
        if (cancelled) return
        setInput(decoded.text)
        setSourceMeta({ name: sourceFile.name, size: decoded.byteLength, encoding: decoded.encoding })
      })
      .catch(() => {
        if (!cancelled) setError('That file could not be decoded. Try selecting its encoding manually.')
      })
    return () => {
      cancelled = true
    }
  }, [sourceFile, encoding])

  async function openFiles(files: FileList | File[] | null) {
    const file = files?.[0]
    if (!file) return
    setSourceFile(file)
  }

  function handleDrop(event: DragEvent<HTMLLabelElement>) {
    event.preventDefault()
    setDragging(false)
    void openFiles(event.dataTransfer.files)
  }

  function handleFileInput(event: ChangeEvent<HTMLInputElement>) {
    void openFiles(event.target.files)
    event.target.value = ''
  }

  function loadSample() {
    setSourceFile(null)
    setSourceMeta(null)
    setInput(direction === 'srt-to-vtt' ? sampleSrt : sampleVtt)
  }

  function clearAll() {
    setSourceFile(null)
    setSourceMeta(null)
    setInput('')
    setResult(null)
    setError(null)
  }

  async function copyOutput() {
    if (!result) return
    await navigator.clipboard.writeText(result.output)
    setCopied(true)
    window.setTimeout(() => setCopied(false), 1600)
  }

  function downloadOutput() {
    if (!result) return
    const blob = new Blob([result.output], { type: 'text/vtt;charset=utf-8' })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = outputName(sourceMeta?.name, direction)
    anchor.click()
    URL.revokeObjectURL(url)
  }

  const warningCount = (result?.warnings.length ?? 0) + (result?.droppedFeatures.length ?? 0)
  const sourceFormat = direction === 'srt-to-vtt' ? 'SRT' : 'VTT'
  const targetFormat = direction === 'srt-to-vtt' ? 'VTT' : 'SRT'
  const sourceExtension = direction === 'srt-to-vtt' ? '.srt' : '.vtt'
  const targetExtension = direction === 'srt-to-vtt' ? '.vtt' : '.srt'
  const inputPlaceholder = direction === 'srt-to-vtt'
    ? '1\n00:00:01,000 --> 00:00:03,000\nPaste SubRip text here…'
    : 'WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nPaste WebVTT text here…'


  return (
    <div className="app-shell">
      <header className="topbar" aria-label="Site header">
        <a className="brand" href="#/" aria-label="The Local Subtitler home">
          <LogoMark />
          <span>
            <strong>The Local Subtitler</strong>
            <small>caption conversion console</small>
          </span>
        </a>
        <nav className="top-actions" aria-label="Project links">
          <span className="engine-chip" title="Rust conversion core version">core {version}</span>
          <a href="#/privacy">Privacy</a>
          <a href="#/security">Security</a>
          <a href="#/terms">Terms</a>
          <a href="https://github.com/Arbutus-Code/the-local-subtitler">Source</a>
        </nav>
      </header>

      {legalRoute ? (
        <LegalPage page={legalRoute} />
      ) : (
      <main>
        <section className="hero" aria-labelledby="hero-title">
          <div className="hero-copy">
            <h1 id="hero-title">Captions stay in the room.</h1>
            <p className="hero-lede">
              A local-first subtitle workbench shaped like a recording console: precise timing in,
              accessible caption files out, with every warning and loss rendered in plain sight.
            </p>
          </div>
          <div className="signal-panel" aria-hidden="true">
            <svg className="waveform" viewBox="0 0 360 150" role="img" aria-label="Audio waveform becoming timed caption lines">
              <path className="wave-center" d="M0 75h360" />
              {waveformPeaks.map((peak, index) => (
                <rect key={index} className={index % 4 === 0 ? 'copper-peak' : ''} x={index * 10 + 3} y={75 - peak / 2} width="5" height={peak} rx="2.5" />
              ))}
            </svg>
            <div className="time-grid">
              <span>00:00:01.000</span><span>00:00:04.000</span><span>00:00:08.000</span>
            </div>
            <p className="signal-caption">fluid rhythm → structured text</p>
          </div>
        </section>

        <section className="console" aria-label="SRT to WebVTT converter">
          <div className="console-strip">
            <div>
              <span className="strip-label">conversion path</span>
              <strong>{sourceFormat} <span aria-hidden="true">→</span> {targetFormat}</strong>
            </div>
            <div className="direction-switch" role="group" aria-label="Conversion direction">
              <button type="button" className={direction === 'srt-to-vtt' ? 'is-active' : ''} onClick={() => setDirection('srt-to-vtt')}>SRT → VTT</button>
              <button type="button" className={direction === 'vtt-to-srt' ? 'is-active' : ''} onClick={() => setDirection('vtt-to-srt')}>VTT → SRT</button>
            </div>
            <div className="transport" aria-label="File actions">
              <button type="button" className="button secondary" onClick={loadSample}>Load sample</button>
              <button type="button" className="button ghost" onClick={clearAll}>Clear</button>
              <button type="button" className="button primary" onClick={() => fileInputRef.current?.click()}>
                <Icon name="file" /> Open {sourceExtension}
              </button>
              <input ref={fileInputRef} className="visually-hidden" type="file" accept=".srt,.vtt,text/plain" onChange={handleFileInput} />
            </div>
          </div>

          <div className="workbench">
            <section className={`pane input-pane ${dragging ? 'is-dragging' : ''}`} aria-labelledby="input-heading">
              <div className="pane-head">
                <div>
                  <h2 id="input-heading">Source signal</h2>
                  <p>{sourceMeta ? `${sourceMeta.name} · ${formatBytes(sourceMeta.size)} · ${sourceMeta.encoding}` : `Paste ${sourceFormat} or drop a file here`}</p>
                </div>
                <label className="encoding-control">
                  Encoding
                  <select value={encoding} onChange={(event) => setEncoding(event.target.value as EncodingChoice)}>
                    {encodingOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
                  </select>
                </label>
              </div>
              <label
                className="drop-surface"
                onDragOver={(event) => { event.preventDefault(); setDragging(true) }}
                onDragLeave={() => setDragging(false)}
                onDrop={handleDrop}
              >
                <textarea
                  value={input}
                  onChange={(event) => { setSourceFile(null); setSourceMeta(null); setInput(event.target.value) }}
                  placeholder={inputPlaceholder}
                  spellCheck="false"
                  aria-label={`${sourceFormat} input`}
                />
                {dragging && <span className="drop-note">Release to load locally</span>}
              </label>
            </section>

            <div className="conversion-column" aria-hidden="true">
              <div className={`conversion-light ${isConverting ? 'is-live' : ''}`} />
              <Icon name="wave" />
              <span>{isConverting ? 'tracking' : result ? 'locked' : 'idle'}</span>
            </div>

            <section className="pane output-pane" aria-labelledby="output-heading">
              <div className="pane-head">
                <div>
                  <h2 id="output-heading">Structured output</h2>
                  <p>{result ? `${cueLineCount(result)} · ${result.durationMs} ms` : `${targetFormat} appears as you type`}</p>
                </div>
                <div className="output-actions">
                  <button type="button" className="button secondary" disabled={!result} onClick={copyOutput}>
                    <Icon name="copy" /> {copied ? 'Copied' : 'Copy'}
                  </button>
                  <button type="button" className="button primary" disabled={!result} onClick={downloadOutput}>
                    <Icon name="download" /> Download {targetExtension}
                  </button>
                </div>
              </div>
              <div className="output-surface">
                {error ? (
                  <div className="error-state" role="alert">
                    <strong>Conversion stopped.</strong>
                    <p>{error}</p>
                  </div>
                ) : result ? (
                  <textarea readOnly value={result.output} spellCheck="false" aria-label={`${targetFormat} output`} />
                ) : (
                  <div className="empty-state">
                    <Icon name="wave" />
                    <strong>No signal yet.</strong>
                    <p>Open a file, paste cues, or load the sample. Nothing is transmitted.</p>
                  </div>
                )}
              </div>
            </section>
          </div>

          <div className="report-row" aria-live="polite">
            <div className="meter">
              <span>cues</span><strong>{result?.cueCount ?? 0}</strong>
            </div>
            <div className="meter">
              <span>skipped blocks</span><strong>{result?.skippedBlocks ?? 0}</strong>
            </div>
            <div className="meter wide">
              <span>conversion report</span>
              <strong>{error ? 'needs attention' : result ? (warningCount ? `${warningCount} notes` : 'clean pass') : isConverting ? 'converting' : 'waiting'}</strong>
            </div>
          </div>

          {result && warningCount > 0 && (
            <aside className="conversion-notes" aria-label="Conversion warnings and feature loss">
              <h2>Conversion notes</h2>
              <div className="notes-grid">
                {result.warnings.map((warning, index) => (
                  <p key={`warning-${index}`}><strong>warning</strong> — {warning}</p>
                ))}
                {result.droppedFeatures.map((feature, index) => (
                  <p key={`feature-${index}`}><strong>feature loss</strong> — {feature}</p>
                ))}
              </div>
            </aside>
          )}
        </section>

      </main>
      )}

      <footer className="footer">
        <span>© 2026 <a href="https://arbutuscode.ca">Arbutus Code</a></span>
        <nav aria-label="Legal and project links">
          <a href="#/privacy">Privacy</a>
          <a href="#/security">Security</a>
          <a href="#/terms">Terms</a>
          <a href="#/license">Apache-2.0</a>
          <a className="source-link" href="https://github.com/Arbutus-Code/the-local-subtitler" aria-label="Source code on GitHub" title="Source code on GitHub"><GitHubIcon /></a>
        </nav>
      </footer>
    </div>
  )
}
