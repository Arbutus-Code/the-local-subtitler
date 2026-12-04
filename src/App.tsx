import { useEffect, useRef, useState } from 'react'
import type { ChangeEvent, DragEvent } from 'react'
import {
  convertSubtitles,
  detectSubtitleFormat,
  serializeCueData,
  repairTimingSubtitles,
  type ConversionSuccess,
  type DetectionSuccess,
  type SourceFormatChoice,
  type SubtitleFormat,
  type CueData,
} from './lib/converter'
import { formatBytes, readSubtitleFile, type EncodingChoice } from './lib/fileEncoding'
import {
  editedSourceFileName,
  formatExtensions,
  formatLabels,
  outputFileName,
  outputMimeType,
  sourceMimeType,
} from './lib/download'
import { conservativeCleanup, needsCleanup } from './lib/cleanup'
import { formatCueTime, parseCueTime } from './lib/cueTiming'
import { isTimeShiftDraft, parseNumericTimeShift, type TimeShiftUnit } from './lib/timeShift'
import { sampleAss, sampleSbv, sampleSrt, sampleTtml, sampleVtt } from './lib/sample'
import { SelectMenu } from './components/SelectMenu'
import { LegalPage, legalPageFromHash, type LegalPageKey } from './legalPages'

interface SourceMeta {
  name: string
  size: number
  encoding: string
}

const encodingOptions: Array<{ value: EncodingChoice; label: string }> = [
  { value: 'auto', label: 'Auto encoding' },
  { value: 'utf-8', label: 'UTF-8' },
  { value: 'utf-16le', label: 'UTF-16 LE' },
  { value: 'utf-16be', label: 'UTF-16 BE' },
  { value: 'windows-1252', label: 'Windows-1252' },
]

const formatOptions: Array<{ value: SubtitleFormat; label: string }> = [
  { value: 'srt', label: 'SRT' },
  { value: 'vtt', label: 'WebVTT' },
  { value: 'sbv', label: 'SBV' },
  { value: 'ttml', label: 'TTML/DFXP' },
  { value: 'ass', label: 'ASS' },
  { value: 'ssa', label: 'SSA' },
]

const samples: Record<SubtitleFormat, string> = {
  srt: sampleSrt,
  vtt: sampleVtt,
  sbv: sampleSbv,
  ttml: sampleTtml,
  ass: sampleAss,
  ssa: sampleAss,
}

function cueLineCount(result: ConversionSuccess | null) {
  if (!result) return '0'
  return `${result.cueCount} ${result.cueCount === 1 ? 'cue' : 'cues'}`
}

function formatDuration(milliseconds: number) {
  if (milliseconds < 1000) return `${milliseconds} ms`
  const seconds = milliseconds / 1000
  return `${Number.isInteger(seconds) ? seconds : seconds.toFixed(1)} sec`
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

function downloadText(text: string, filename: string, mimeType: string) {
  const blob = new Blob([text], { type: mimeType })
  const url = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = filename
  anchor.click()
  window.setTimeout(() => URL.revokeObjectURL(url), 1000)
}


function CueTimingEditor({ result, targetFormat, inspectOnly, onOutput }: {
  result: ConversionSuccess
  targetFormat: SubtitleFormat
  inspectOnly: boolean
  onOutput: (output: string) => void
}) {
  const [rows, setRows] = useState(() => result.cues.map((cue) => ({ start: formatCueTime(cue.startMs), end: formatCueTime(cue.endMs) })))
  const [editError, setEditError] = useState<string | null>(null)

  useEffect(() => {
    setRows(result.cues.map((cue) => ({ start: formatCueTime(cue.startMs), end: formatCueTime(cue.endMs) })))
    setEditError(null)
  }, [result])

  useEffect(() => {
    const timer = window.setTimeout(() => {
      const starts = rows.map((row) => parseCueTime(row.start))
      const ends = rows.map((row) => parseCueTime(row.end))
      if (starts.some((value) => value === null) || ends.some((value) => value === null)) {
        setEditError('Use timestamps like 00:01:03.500.')
        return
      }
      const nextCues: CueData[] = result.cues.map((cue, index) => ({ ...cue, startMs: starts[index]!, endMs: ends[index]! }))
      if (nextCues.some((cue) => cue.endMs <= cue.startMs)) {
        setEditError('Every cue must end after it starts.')
        return
      }
      const unchanged = nextCues.every((cue, index) => cue.startMs === result.cues[index].startMs && cue.endMs === result.cues[index].endMs)
      if (unchanged) {
        setEditError(null)
        return
      }
      serializeCueData(nextCues, targetFormat)
        .then((output) => { setEditError(null); onOutput(output) })
        .catch((reason) => setEditError(reason instanceof Error ? reason.message : 'The edited cues could not be serialized.'))
    }, 180)
    return () => window.clearTimeout(timer)
  }, [rows, result, targetFormat, onOutput])

  return (
    <details className="cue-editor" open={inspectOnly}>
      <summary>
        <span>Cue timing editor</span>
        <small>{result.cueCount} cues · millisecond precision</small>
      </summary>
      <div className="cue-table-wrap">
        <table className="cue-table">
          <thead><tr><th>#</th><th>Start</th><th>End</th><th>Text</th></tr></thead>
          <tbody>
            {result.cues.map((cue, index) => (
              <tr key={index}>
                <td>{index + 1}</td>
                <td><input aria-label={`Cue ${index + 1} start`} value={rows[index]?.start ?? ''} onChange={(event) => setRows((current) => current.map((row, rowIndex) => rowIndex === index ? { ...row, start: event.target.value } : row))} /></td>
                <td><input aria-label={`Cue ${index + 1} end`} value={rows[index]?.end ?? ''} onChange={(event) => setRows((current) => current.map((row, rowIndex) => rowIndex === index ? { ...row, end: event.target.value } : row))} /></td>
                <td>{cue.text.replace(/<\/?[biu]>/g, '')}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {editError && <p className="control-hint is-error">{editError}</p>}
    </details>
  )
}

export default function App() {
  const legalRoute = useLegalRoute()
  const [sourceChoice, setSourceChoice] = useState<SourceFormatChoice>('auto')
  const [targetFormat, setTargetFormat] = useState<SubtitleFormat | 'inspect'>('vtt')
  const [targetTouched, setTargetTouched] = useState(false)
  const [detection, setDetection] = useState<DetectionSuccess | null>(null)
  const [input, setInput] = useState('')
  const [result, setResult] = useState<ConversionSuccess | null>(null)
  const [editedOutput, setEditedOutput] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [isConverting, setIsConverting] = useState(false)
  const [sourceFile, setSourceFile] = useState<File | null>(null)
  const [sourceMeta, setSourceMeta] = useState<SourceMeta | null>(null)
  const [sourceEdited, setSourceEdited] = useState(false)
  const [encoding, setEncoding] = useState<EncodingChoice>('auto')
  const [dragging, setDragging] = useState(false)
  const [copiedTarget, setCopiedTarget] = useState<'source' | 'output' | null>(null)
  const [shiftAmount, setShiftAmount] = useState('')
  const [shiftUnit, setShiftUnit] = useState<TimeShiftUnit>('s')
  const fileInputRef = useRef<HTMLInputElement>(null)

  const shiftParse = parseNumericTimeShift(shiftAmount, shiftUnit)
  const conversionTargetFormat: SubtitleFormat = targetFormat === 'inspect'
    ? (sourceChoice === 'auto' ? 'vtt' : sourceChoice)
    : targetFormat
  const shiftMilliseconds = shiftParse.ok ? shiftParse.milliseconds : 0

  useEffect(() => {
    if (!input.trim()) {
      setResult(null)
      setEditedOutput('')
      setError(null)
      setDetection(null)
      setIsConverting(false)
      return
    }

    let cancelled = false
    setIsConverting(true)
    const timer = window.setTimeout(() => {
      if (!shiftParse.ok) {
        setResult(null)
        setEditedOutput('')
        setError(shiftParse.error)
        setIsConverting(false)
        return
      }
      convertSubtitles(input, sourceChoice, conversionTargetFormat, shiftMilliseconds, sourceMeta?.name ?? '')
        .then((conversion) => {
          if (cancelled) return
          setResult(conversion)
          setEditedOutput(conversion.output)
          setError(null)
          setIsConverting(false)
        })
        .catch((reason: unknown) => {
          if (cancelled) return
          setResult(null)
          setEditedOutput('')
          setError(reason instanceof Error ? reason.message : 'The conversion engine could not read this input.')
          setIsConverting(false)
        })
    }, 120)

    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [input, sourceChoice, conversionTargetFormat, targetFormat, shiftAmount, shiftUnit, shiftMilliseconds, shiftParse.ok, sourceMeta?.name])

  useEffect(() => {
    if (!input.trim() || sourceChoice !== 'auto') {
      setDetection(null)
      return
    }
    let cancelled = false
    const timer = window.setTimeout(() => {
      detectSubtitleFormat(input, sourceMeta?.name ?? '')
        .then((detected) => {
          if (!cancelled) setDetection(detected)
        })
        .catch(() => {
          if (!cancelled) setDetection(null)
        })
    }, 80)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [input, sourceChoice, sourceMeta?.name])

  const effectiveSourceFormat: SubtitleFormat | null = sourceChoice === 'auto'
    ? detection?.format ?? result?.inputFormat ?? null
    : sourceChoice

  useEffect(() => {
    if (targetTouched) return
    if (!effectiveSourceFormat) {
      setTargetFormat('vtt')
      return
    }
    setTargetFormat(effectiveSourceFormat === 'vtt' ? 'srt' : 'vtt')
  }, [effectiveSourceFormat, targetTouched])

  useEffect(() => {
    if (!sourceFile) return
    let cancelled = false
    readSubtitleFile(sourceFile, encoding)
      .then((decoded) => {
        if (cancelled) return
        setInput(decoded.text)
        setSourceEdited(false)
        setSourceMeta({ name: sourceFile.name, size: decoded.byteLength, encoding: decoded.encoding })
      })
      .catch((readError) => {
        if (!cancelled) {
          setError(readError instanceof Error ? readError.message : 'That file could not be decoded. Try selecting its encoding manually.')
        }
      })
    return () => {
      cancelled = true
    }
  }, [sourceFile, encoding])

  async function openFiles(files: FileList | File[] | null) {
    const file = files?.[0]
    if (!file) return
    setSourceFile(file)
    setSourceMeta(null)
    setSourceEdited(false)
    setError(null)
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

  function handleInputChange(value: string) {
    if (sourceMeta) setSourceEdited(true)
    setSourceFile(null)
    setInput(value)
  }

  function handleSourceChoice(value: SourceFormatChoice) {
    setSourceChoice(value)
    if (!targetTouched && value !== 'auto') {
      setTargetFormat(value === 'vtt' ? 'srt' : 'vtt')
    }
  }

  function handleTargetChoice(value: SubtitleFormat | 'inspect') {
    setTargetTouched(true)
    setTargetFormat(value)
  }

  function loadSample(format: SubtitleFormat) {
    setSourceFile(null)
    setSourceMeta(null)
    setSourceEdited(false)
    setInput(samples[format])
    if (sourceChoice !== 'auto') setSourceChoice(format)
    if (!targetTouched) setTargetFormat(format === 'vtt' ? 'srt' : 'vtt')
  }

  function clearAll() {
    setSourceFile(null)
    setSourceMeta(null)
    setSourceEdited(false)
    setInput('')
    setResult(null)
    setEditedOutput('')
    setError(null)
    setDetection(null)
    setShiftAmount('')
  }

  async function copyText(text: string, target: 'source' | 'output') {
    await navigator.clipboard.writeText(text)
    setCopiedTarget(target)
    window.setTimeout(() => setCopiedTarget(null), 1600)
  }

  function toggleShiftDirection() {
    if (!shiftAmount) {
      setShiftAmount('-')
    } else if (shiftAmount.startsWith('-')) {
      setShiftAmount(shiftAmount.slice(1))
    } else {
      setShiftAmount(`-${shiftAmount.replace(/^\+/, '')}`)
    }
  }

  async function repairTiming() {
    try {
      const repaired = await repairTimingSubtitles(input, sourceChoice, sourceMeta?.name ?? '')
      setInput(repaired.output)
      if (sourceMeta) setSourceEdited(true)
      setError(null)
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Cue timing could not be repaired.')
    }
  }

  function cleanSource() {
    if (!needsCleanup(input)) return
    setSourceFile(null)
    if (sourceMeta) setSourceEdited(true)
    setInput(conservativeCleanup(input))
  }

  function downloadSource() {
    downloadText(
      input,
      editedSourceFileName(sourceMeta?.name, effectiveSourceFormat),
      sourceMimeType(effectiveSourceFormat),
    )
  }

  function downloadOutput() {
    if (!result) return
    downloadText(
      editedOutput,
      outputFileName(sourceMeta?.name, targetFormat === 'inspect' ? 'vtt' : targetFormat),
      outputMimeType(targetFormat === 'inspect' ? 'vtt' : targetFormat),
    )
  }

  const warningCount = (result?.warnings.length ?? 0) + (result?.droppedFeatures.length ?? 0)
  const sourceLabel = effectiveSourceFormat ? formatLabels[effectiveSourceFormat] : 'Unknown'
  const inspectOnly = targetFormat === 'inspect'
  const targetLabel = inspectOnly ? 'Inspection' : formatLabels[targetFormat]
  const targetExtension = formatExtensions[targetFormat === 'inspect' ? 'vtt' : targetFormat]
  const outputIsEdited = Boolean(result && editedOutput !== result.output)
  const inputPlaceholder = 'Paste SRT, WebVTT, SBV, TTML/DFXP, ASS, or SSA text here…'
  const detectionNeedsVerification = sourceChoice === 'auto'
    && Boolean(input.trim())
    && (!detection?.format || detection.confidence === 'low')
  const detectionHint = detectionNeedsVerification
    ? detection?.format
      ? `Detected ${formatLabels[detection.format]} with low confidence — verify the source format.`
      : 'Format uncertain — choose the source format manually.'
    : null
  const hasWorkspaceContent = Boolean(input || result || shiftAmount)
  const sourceDescription = sourceMeta
    ? `${sourceMeta.name} · ${formatBytes(sourceMeta.size)} · ${sourceMeta.encoding}${sourceEdited ? ' · edited locally' : ''}`
    : `Paste ${sourceChoice === 'auto' ? 'subtitles' : sourceLabel} or drop a file here`

  return (
    <div className="app-shell">
      {legalRoute ? (
        <LegalPage page={legalRoute} />
      ) : (
      <main>
        <section className="hero" aria-labelledby="hero-title">
          <div className="hero-copy">
            <h1 id="hero-title">The Local Subtitler</h1>
            <p className="hero-subtitle">Your captions don't leave the page.</p>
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
            <p className="signal-caption">fluid audio → structured text -&gt; the structured text you need</p>
          </div>
        </section>

        <section className="console" aria-label="Subtitle format converter">
          <div className="console-strip">
            <div>
              <span className="strip-label">conversion path</span>
              <strong>{sourceLabel} <span aria-hidden="true">→</span> {targetLabel}</strong>
            </div>
            <div className="transport" aria-label="File actions">
              <SelectMenu
                ariaLabel="Load sample"
                menuLabel="Sample subtitle formats"
                value=""
                placeholder="Load sample…"
                className="sample-select-menu"
                options={[
                  { value: 'srt', label: 'SRT sample' },
                  { value: 'vtt', label: 'WebVTT sample' },
                  { value: 'sbv', label: 'SBV sample' },
                  { value: 'ttml', label: 'TTML sample' },
                  { value: 'ass', label: 'ASS sample' },
                ]}
                onChange={(value) => loadSample(value as SubtitleFormat)}
              />
              {hasWorkspaceContent && <button type="button" className="button ghost" onClick={clearAll}>Clear</button>}
              <button type="button" className="button primary" onClick={() => fileInputRef.current?.click()}>
                <Icon name="file" /> Open subtitles
              </button>
              <input ref={fileInputRef} className="visually-hidden" type="file" accept=".srt,.vtt,.sbv,.ttml,.dfxp,.xml,.ass,.ssa,text/plain" onChange={handleFileInput} />
            </div>
          </div>

          <div className="conversion-controls" aria-label="Format and timing controls">
            <div className="format-control">
              <span id="source-control-label">Source</span>
              <SelectMenu
                ariaLabel="Source format"
                menuLabel="Source subtitle format"
                value={sourceChoice}
                options={[{ value: 'auto', label: 'Auto detect' }, ...formatOptions]}
                onChange={(value) => handleSourceChoice(value as SourceFormatChoice)}
              />
              {detectionHint && <p className="control-hint is-uncertain">{detectionHint}</p>}
            </div>
            <div className="format-control">
              <span id="target-control-label">Target</span>
              <SelectMenu
                ariaLabel="Target format"
                menuLabel="Target subtitle format"
                value={targetFormat}
                options={[...formatOptions, { value: 'inspect', label: 'Inspect only' }]}
                onChange={(value) => handleTargetChoice(value as SubtitleFormat | 'inspect')}
              />
            </div>
            <div className={`format-control shift-control ${shiftParse.ok ? '' : 'has-error'}`}>
              <span id="shift-control-label">Time shift</span>
              <div className="shift-input-group">
                <button
                  type="button"
                  className="shift-sign"
                  aria-label="Toggle shift direction"
                  title="Toggle shift direction"
                  onClick={toggleShiftDirection}
                >
                  ±
                </button>
                <input
                  value={shiftAmount}
                  onChange={(event) => {
                    if (isTimeShiftDraft(event.target.value)) setShiftAmount(event.target.value)
                  }}
                  placeholder="1.5"
                  inputMode="decimal"
                  autoComplete="off"
                  spellCheck="false"
                  aria-labelledby="shift-control-label"
                  aria-invalid={!shiftParse.ok}
                />
                <SelectMenu
                  ariaLabel="Time shift unit"
                  menuLabel="Time shift units"
                  value={shiftUnit}
                  className="shift-unit-menu"
                  options={[
                    { value: 'ms', label: 'ms' },
                    { value: 's', label: 'sec' },
                    { value: 'min', label: 'min' },
                  ]}
                  onChange={(value) => setShiftUnit(value as TimeShiftUnit)}
                />
              </div>
              {!shiftParse.ok && <p className="control-hint is-error">{shiftParse.error}</p>}
            </div>
          </div>

          <div className="workbench">
            <section className={`pane input-pane ${dragging ? 'is-dragging' : ''}`} aria-labelledby="input-heading">
              <div className="pane-head">
                <div>
                  <h2 id="input-heading">Source signal</h2>
                  <p>{sourceDescription}</p>
                </div>
                <div className="pane-controls">
                  <div className="input-actions" aria-label="Source editing actions">
                    {sourceFile && (
                      <SelectMenu
                        ariaLabel="Source encoding"
                        menuLabel="Source text encoding"
                        value={encoding}
                        className="encoding-select-menu"
                        options={encodingOptions}
                        onChange={(value) => setEncoding(value as EncodingChoice)}
                      />
                    )}
                    {input && (
                      <>
                        <button type="button" className="button ghost" disabled={!needsCleanup(input)} onClick={cleanSource}>Clean</button>
                        <button type="button" className="button ghost" onClick={() => void repairTiming()}>Repair timing</button>
                        <button type="button" className="button secondary" aria-label="Copy source" onClick={() => void copyText(input, 'source')}>
                          <Icon name="copy" /> {copiedTarget === 'source' ? 'Copied' : 'Copy'}
                        </button>
                        <button type="button" className="button secondary" aria-label="Download source" onClick={downloadSource}>
                          <Icon name="download" /> Download
                        </button>
                      </>
                    )}
                  </div>
                </div>
              </div>
              <label
                className="drop-surface"
                onDragOver={(event) => { event.preventDefault(); setDragging(true) }}
                onDragLeave={() => setDragging(false)}
                onDrop={handleDrop}
              >
                <textarea
                  value={input}
                  onChange={(event) => handleInputChange(event.target.value)}
                  placeholder={inputPlaceholder}
                  spellCheck="false"
                  aria-label="Subtitle source input"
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
                  <p>{result ? `${cueLineCount(result)} · ${formatDuration(result.durationMs)}${outputIsEdited ? ' · edited locally' : ''}` : inspectOnly ? 'Validation and timing review' : `${targetLabel} appears as you type`}</p>
                </div>
                {result && !inspectOnly && (
                  <div className="output-actions">
                    <button type="button" className="button secondary" onClick={() => void copyText(editedOutput, 'output')}>
                      <Icon name="copy" /> {copiedTarget === 'output' ? 'Copied' : 'Copy'}
                    </button>
                    <button type="button" className="button primary" onClick={downloadOutput}>
                      <Icon name="download" /> Download .{targetExtension}
                    </button>
                  </div>
                )}
              </div>
              <div className="output-surface">
                {error ? (
                  <div className="error-state" role="alert">
                    <strong>Conversion stopped.</strong>
                    <p>{error}</p>
                  </div>
                ) : result && inspectOnly ? (
                  <div className="empty-state inspection-state">
                    <Icon name="shield" />
                    <strong>Inspection mode.</strong>
                    <p>Review the cue table and conversion report below. No output file is produced.</p>
                  </div>
                ) : result ? (
                  <textarea value={editedOutput} onChange={(event) => setEditedOutput(event.target.value)} spellCheck="false" aria-label={`${targetLabel} output`} />
                ) : (
                  <div className="empty-state">
                    <Icon name="wave" />
                    <strong>No signal yet.</strong>
                    <p>Open a file, paste cues, or load a sample. Nothing is transmitted.</p>
                  </div>
                )}
              </div>
            </section>
          </div>

          {result && <CueTimingEditor result={result} targetFormat={conversionTargetFormat} inspectOnly={inspectOnly} onOutput={setEditedOutput} />}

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
        <div className="footer-brand">
          <a className="footer-mark" href="#/" aria-label="The Local Subtitler home" title="The Local Subtitler home"><LogoMark /></a>
          <span>© 2026 <a href="https://arbutuscode.ca">Arbutus Code</a></span>
        </div>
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
