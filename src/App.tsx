import { useEffect, useRef, useState } from 'react'
import type { ChangeEvent, ClipboardEvent, DragEvent } from 'react'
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


interface EditableCueRow extends Omit<CueData, 'startMs' | 'endMs'> {
  start: string
  end: string
}

function rowsFromCues(cues: CueData[]): EditableCueRow[] {
  return cues.map((cue) => {
    const { startMs, endMs, ...metadata } = cue
    return {
      ...metadata,
      start: formatCueTime(startMs),
      end: formatCueTime(endMs),
    }
  })
}

function rowsToCues(rows: EditableCueRow[]): CueData[] | null {
  const cues: CueData[] = []
  for (const row of rows) {
    const startMs = parseCueTime(row.start)
    const endMs = parseCueTime(row.end)
    if (startMs === null || endMs === null) return null
    const { start: _start, end: _end, ...metadata } = row
    cues.push({ ...metadata, startMs, endMs })
  }
  return cues
}

function cloneRows(rows: EditableCueRow[]) {
  return rows.map((row) => ({ ...row }))
}

function stableSignature(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map((item) => stableSignature(item)).join(',')}]`
  if (value && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>)
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([key, entry]) => `${JSON.stringify(key)}:${stableSignature(entry)}`)
    return `{${entries.join(',')}}`
  }
  return JSON.stringify(value) ?? 'undefined'
}

function copiedCueMetadata(row: EditableCueRow) {
  const { start: _start, end: _end, text: _text, identifier: _identifier, ...metadata } = row
  return metadata
}

interface TimelineDragState {
  pointerId: number
  index: number
  mode: 'move' | 'start' | 'end'
  startX: number
  width: number
  durationMs: number
  originalRows: EditableCueRow[]
  originalStartMs: number
  originalEndMs: number
  changed: boolean
}

function assignCueLanes(cues: CueData[]) {
  const laneEnds: number[] = []
  const assignments = new Map<number, number>()
  cues
    .map((cue, index) => ({ cue, index }))
    .sort((a, b) => a.cue.startMs - b.cue.startMs)
    .forEach(({ cue, index }) => {
      let lane = laneEnds.findIndex((end) => end <= cue.startMs)
      if (lane === -1) {
        lane = laneEnds.length
        laneEnds.push(cue.endMs)
      } else {
        laneEnds[lane] = cue.endMs
      }
      assignments.set(index, lane)
    })
  return { assignments, laneCount: Math.max(1, laneEnds.length) }
}

function splitCueText(text: string): [string, string] {
  const compact = text.trim()
  if (!compact) return ['', '']
  const middle = Math.floor(compact.length / 2)
  const before = compact.lastIndexOf(' ', middle)
  const after = compact.indexOf(' ', middle)
  const splitAt = before > compact.length * 0.25 ? before : after > 0 ? after : middle
  return [compact.slice(0, splitAt).trimEnd(), compact.slice(splitAt).trimStart()]
}

function CueTimingEditor({ result, targetFormat, inspectOnly, onOutput, onDirtyChange }: {
  result: ConversionSuccess
  targetFormat: SubtitleFormat
  inspectOnly: boolean
  onOutput: (output: string) => void
  onDirtyChange?: (dirty: boolean) => void
}) {
  const [rows, setRows] = useState(() => rowsFromCues(result.cues))
  const [past, setPast] = useState<EditableCueRow[][]>([])
  const [future, setFuture] = useState<EditableCueRow[][]>([])
  const [editError, setEditError] = useState<string | null>(null)
  const [selectedCueIndex, setSelectedCueIndex] = useState<number | null>(null)
  const [timelineZoom, setTimelineZoom] = useState(1)
  const timelineScaleRef = useRef<HTMLDivElement>(null)
  const timelineDragRef = useRef<TimelineDragState | null>(null)
  const serializedRef = useRef({ target: targetFormat, signature: stableSignature(result.cues) })
  const resultCueSignatureRef = useRef(stableSignature(result.cues))

  useEffect(() => {
    const nextSignature = stableSignature(result.cues)
    if (resultCueSignatureRef.current === nextSignature) return
    resultCueSignatureRef.current = nextSignature
    const nextRows = rowsFromCues(result.cues)
    setRows(nextRows)
    setPast([])
    setFuture([])
    setEditError(null)
    serializedRef.current = { target: targetFormat, signature: nextSignature }
  }, [result])

  useEffect(() => {
    const timer = window.setTimeout(() => {
      const cues = rowsToCues(rows)
      if (!cues) {
        setEditError('Use timestamps like 00:01:03.500.')
        return
      }
      if (cues.length === 0) {
        setEditError('At least one cue is required before output can be serialized.')
        return
      }
      if (cues.some((cue) => cue.endMs <= cue.startMs)) {
        setEditError('Every cue must end after it starts.')
        return
      }
      const signature = stableSignature(cues)
      if (serializedRef.current.signature === signature && serializedRef.current.target === targetFormat) {
        setEditError(null)
        return
      }
      serializeCueData(cues, targetFormat, result.document)
        .then((output) => {
          serializedRef.current = { target: targetFormat, signature }
          setEditError(null)
          onOutput(output)
        })
        .catch((reason) => setEditError(reason instanceof Error ? reason.message : 'The edited cues could not be serialized.'))
    }, 180)
    return () => window.clearTimeout(timer)
  }, [rows, result, targetFormat, onOutput])

  useEffect(() => {
    onDirtyChange?.(stableSignature(rows) !== stableSignature(rowsFromCues(result.cues)))
  }, [rows, result, onDirtyChange])

  function updateRow(index: number, patch: Partial<EditableCueRow>) {
    setRows((current) => current.map((row, rowIndex) => rowIndex === index ? { ...row, ...patch } : row))
  }

  function commitRows(next: EditableCueRow[]) {
    setPast((current) => [...current.slice(-49), cloneRows(rows)])
    setFuture([])
    setRows(next)
  }

  function undo() {
    const previous = past[past.length - 1]
    if (!previous) return
    setFuture((current) => [cloneRows(rows), ...current])
    setPast((current) => current.slice(0, -1))
    setRows(cloneRows(previous))
  }

  function redo() {
    const next = future[0]
    if (!next) return
    setPast((current) => [...current, cloneRows(rows)])
    setFuture((current) => current.slice(1))
    setRows(cloneRows(next))
  }

  function beginTimelineDrag(event: React.PointerEvent<HTMLElement>, index: number, mode: TimelineDragState['mode']) {
    const cues = rowsToCues(rows)
    const cue = cues?.[index]
    const scale = timelineScaleRef.current
    if (!cue || !scale) return
    const width = scale.getBoundingClientRect().width
    if (width <= 0) return
    event.preventDefault()
    event.stopPropagation()
    event.currentTarget.setPointerCapture(event.pointerId)
    const startMs = Math.min(...cues.map((item) => item.startMs))
    const endMs = Math.max(...cues.map((item) => item.endMs))
    timelineDragRef.current = {
      pointerId: event.pointerId,
      index,
      mode,
      startX: event.clientX,
      width,
      durationMs: Math.max(1, endMs - startMs),
      originalRows: cloneRows(rows),
      originalStartMs: cue.startMs,
      originalEndMs: cue.endMs,
      changed: false,
    }
    setSelectedCueIndex(index)
  }

  function moveTimelineDrag(event: React.PointerEvent<HTMLElement>) {
    const drag = timelineDragRef.current
    if (!drag || drag.pointerId !== event.pointerId) return
    const deltaMs = Math.round(((event.clientX - drag.startX) / drag.width) * drag.durationMs)
    const duration = drag.originalEndMs - drag.originalStartMs
    let startMs = drag.originalStartMs
    let endMs = drag.originalEndMs
    if (drag.mode === 'move') {
      startMs = Math.max(0, drag.originalStartMs + deltaMs)
      endMs = startMs + duration
    } else if (drag.mode === 'start') {
      startMs = Math.max(0, Math.min(drag.originalStartMs + deltaMs, drag.originalEndMs - 1))
    } else {
      endMs = Math.max(drag.originalStartMs + 1, drag.originalEndMs + deltaMs)
    }
    if (startMs === drag.originalStartMs && endMs === drag.originalEndMs) return
    const nextRows = cloneRows(drag.originalRows)
    nextRows[drag.index] = {
      ...nextRows[drag.index],
      start: formatCueTime(startMs),
      end: formatCueTime(endMs),
    }
    drag.changed = true
    setRows(nextRows)
  }

  function endTimelineDrag(event: React.PointerEvent<HTMLElement>) {
    const drag = timelineDragRef.current
    if (!drag || drag.pointerId !== event.pointerId) return
    if (drag.changed) {
      setPast((current) => [...current.slice(-49), cloneRows(drag.originalRows)])
      setFuture([])
    }
    timelineDragRef.current = null
  }

  function nudgeTimelineCue(event: React.KeyboardEvent<HTMLElement>, index: number) {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
    const cues = rowsToCues(rows)
    const cue = cues?.[index]
    if (!cue) return
    event.preventDefault()
    const direction = event.key === 'ArrowLeft' ? -1 : 1
    const amount = (event.shiftKey ? 1_000 : 100) * direction
    const duration = cue.endMs - cue.startMs
    let startMs = cue.startMs
    let endMs = cue.endMs
    if (event.altKey) {
      endMs = Math.max(startMs + 1, endMs + amount)
    } else {
      startMs = Math.max(0, startMs + amount)
      endMs = startMs + duration
    }
    commitRows(rows.map((row, rowIndex) => rowIndex === index
      ? { ...row, start: formatCueTime(startMs), end: formatCueTime(endMs) }
      : row))
  }

  function cycleAlignment(index: number) {
    const order: Array<string | null> = [null, 'start', 'center', 'end']
    const current = rows[index]?.alignment ?? null
    const next = order[(order.indexOf(current) + 1) % order.length]
    commitRows(rows.map((row, rowIndex) => rowIndex === index ? { ...row, alignment: next } : row))
  }

  function insertAfter(index: number) {
    const cues = rowsToCues(rows)
    const reference = cues?.[index]
    const startMs = reference?.endMs ?? 0
    const row: EditableCueRow = {
      identifier: null,
      start: formatCueTime(startMs),
      end: formatCueTime(startMs + 2_000),
      text: '',
    }
    commitRows([...rows.slice(0, index + 1), row, ...rows.slice(index + 1)])
  }

  function duplicateRow(index: number) {
    const cues = rowsToCues(rows)
    const reference = cues?.[index]
    if (!reference) return
    const duration = reference.endMs - reference.startMs
    const row: EditableCueRow = {
      ...copiedCueMetadata(rows[index]),
      identifier: null,
      start: formatCueTime(reference.endMs),
      end: formatCueTime(reference.endMs + duration),
      text: reference.text,
    }
    commitRows([...rows.slice(0, index + 1), row, ...rows.slice(index + 1)])
  }

  function splitRow(index: number) {
    const cues = rowsToCues(rows)
    const reference = cues?.[index]
    if (!reference || reference.endMs - reference.startMs < 2) {
      setEditError('This cue is too short to split.')
      return
    }
    const midpoint = reference.startMs + Math.floor((reference.endMs - reference.startMs) / 2)
    const [firstText, secondText] = splitCueText(reference.text)
    const sourceRow = rows[index]
    const inherited = copiedCueMetadata(sourceRow)
    const first: EditableCueRow = { ...sourceRow, start: formatCueTime(reference.startMs), end: formatCueTime(midpoint), text: firstText }
    const second: EditableCueRow = { ...inherited, identifier: null, start: formatCueTime(midpoint), end: formatCueTime(reference.endMs), text: secondText }
    commitRows([...rows.slice(0, index), first, second, ...rows.slice(index + 1)])
  }

  function mergeWithNext(index: number) {
    const first = rows[index]
    const second = rows[index + 1]
    if (!first || !second) return
    const merged: EditableCueRow = {
      identifier: first.identifier,
      start: first.start,
      end: second.end,
      text: [first.text.trimEnd(), second.text.trimStart()].filter(Boolean).join('\n'),
    }
    commitRows([...rows.slice(0, index), merged, ...rows.slice(index + 2)])
  }

  function deleteRow(index: number) {
    commitRows(rows.filter((_, rowIndex) => rowIndex !== index))
  }

  const timelineCues = rowsToCues(rows)
  const timelineStartMs = timelineCues?.length ? Math.min(...timelineCues.map((cue) => cue.startMs)) : 0
  const timelineEndMs = timelineCues?.length ? Math.max(...timelineCues.map((cue) => cue.endMs)) : 0
  const timelineDurationMs = Math.max(1, timelineEndMs - timelineStartMs)
  const laneData = timelineCues?.length ? assignCueLanes(timelineCues) : null

  return (
    <details className="cue-editor" open={inspectOnly}>
      <summary>
        <span>Cue timing editor</span>
        <small>{rows.length} cues · structure and timing</small>
      </summary>
      <div className="cue-toolbar">
        <button type="button" className="button ghost" disabled={past.length === 0} onClick={undo}>Undo</button>
        <button type="button" className="button ghost" disabled={future.length === 0} onClick={redo}>Redo</button>
        <span>Structural edits update the output locally.</span>
      </div>
      {timelineCues && timelineCues.length > 0 && laneData && (
        <div className="cue-timeline" aria-label="Cue timeline editor">
          <div className="timeline-toolbar">
            <span>Timeline</span>
            <div className="timeline-zoom" aria-label="Timeline zoom">
              {[1, 2, 4].map((zoom) => (
                <button key={zoom} type="button" className={timelineZoom === zoom ? 'is-active' : ''} onClick={() => setTimelineZoom(zoom)}>{zoom}x</button>
              ))}
            </div>
            <small>Drag cues or edges. Arrow keys nudge; Alt+arrows resize; Shift moves faster.</small>
          </div>
          <div className="cue-timeline-scroll">
            <div
              ref={timelineScaleRef}
              className="cue-timeline-scale"
              style={{ width: `${timelineZoom * 100}%`, height: `${laneData.laneCount * 30 + 38}px` }}
            >
              <div className="timeline-ruler" aria-hidden="true">
                <span>{formatCueTime(timelineStartMs)}</span>
                <span>{formatCueTime(timelineStartMs + Math.round(timelineDurationMs / 2))}</span>
                <span>{formatCueTime(timelineEndMs)}</span>
              </div>
              {timelineCues.map((cue, index) => {
                const lane = laneData.assignments.get(index) ?? 0
                const left = ((cue.startMs - timelineStartMs) / timelineDurationMs) * 100
                const width = Math.max(0.35, ((cue.endMs - cue.startMs) / timelineDurationMs) * 100)
                return (
                  <div
                    key={index}
                    role="button"
                    tabIndex={0}
                    aria-label={`Timeline cue ${index + 1}`}
                    className={`cue-block ${selectedCueIndex === index ? 'is-selected' : ''}`}
                    style={{ left: `${left}%`, width: `${width}%`, top: `${24 + lane * 30}px` }}
                    onClick={() => {
                      setSelectedCueIndex(index)
                      document.querySelector(`[data-cue-row="${index}"]`)?.scrollIntoView({ block: 'nearest' })
                    }}
                    onKeyDown={(event) => nudgeTimelineCue(event, index)}
                    onPointerDown={(event) => beginTimelineDrag(event, index, 'move')}
                    onPointerMove={moveTimelineDrag}
                    onPointerUp={endTimelineDrag}
                    onPointerCancel={endTimelineDrag}
                  >
                    <span className="cue-block-label">{index + 1}</span>
                    <span
                      className="cue-block-handle is-start"
                      aria-hidden="true"
                      onPointerDown={(event) => beginTimelineDrag(event, index, 'start')}
                      onPointerMove={moveTimelineDrag}
                      onPointerUp={endTimelineDrag}
                      onPointerCancel={endTimelineDrag}
                    />
                    <span
                      className="cue-block-handle is-end"
                      aria-hidden="true"
                      onPointerDown={(event) => beginTimelineDrag(event, index, 'end')}
                      onPointerMove={moveTimelineDrag}
                      onPointerUp={endTimelineDrag}
                      onPointerCancel={endTimelineDrag}
                    />
                  </div>
                )
              })}
            </div>
          </div>
        </div>
      )}
      <div className="cue-table-wrap">
        <table className="cue-table">
          <thead><tr><th>#</th><th>Start</th><th>End</th><th>Speaker</th><th>Align</th><th>Text</th><th>Actions</th></tr></thead>
          <tbody>
            {rows.map((row, index) => (
              <tr key={index} data-cue-row={index} className={selectedCueIndex === index ? 'is-selected' : ''} onClick={() => setSelectedCueIndex(index)}>
                <td>{index + 1}</td>
                <td><input aria-label={`Cue ${index + 1} start`} value={row.start} onChange={(event) => updateRow(index, { start: event.target.value })} /></td>
                <td><input aria-label={`Cue ${index + 1} end`} value={row.end} onChange={(event) => updateRow(index, { end: event.target.value })} /></td>
                <td><input className="cue-speaker" aria-label={`Cue ${index + 1} speaker`} value={row.speaker ?? ''} onChange={(event) => updateRow(index, { speaker: event.target.value || null })} /></td>
                <td><button type="button" className="cue-align" aria-label={`Cue ${index + 1} alignment`} onClick={() => cycleAlignment(index)}>{row.alignment ?? 'auto'}</button></td>
                <td><textarea aria-label={`Cue ${index + 1} text`} rows={2} value={row.text} onChange={(event) => updateRow(index, { text: event.target.value })} /></td>
                <td className="cue-actions">
                  <button type="button" onClick={() => splitRow(index)}>Split</button>
                  <button type="button" disabled={index === rows.length - 1} onClick={() => mergeWithNext(index)}>Merge</button>
                  <button type="button" onClick={() => insertAfter(index)}>Insert</button>
                  <button type="button" onClick={() => duplicateRow(index)}>Duplicate</button>
                  <button type="button" onClick={() => deleteRow(index)}>Delete</button>
                </td>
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
  const [mode, setMode] = useState<'convert' | 'studio'>(() => window.localStorage.getItem('subtitle-mode') === 'studio' ? 'studio' : 'convert')
  const [sourceChoice, setSourceChoice] = useState<SourceFormatChoice>('auto')
  const [targetFormat, setTargetFormat] = useState<SubtitleFormat | 'inspect'>('vtt')
  const [targetTouched, setTargetTouched] = useState(false)
  const [detection, setDetection] = useState<DetectionSuccess | null>(null)
  const [input, setInput] = useState('')
  const [cleanSlateInput, setCleanSlateInput] = useState<string | null>(null)
  const [resetVersion, setResetVersion] = useState(0)
  const [studioEdited, setStudioEdited] = useState(false)
  const [resetNotice, setResetNotice] = useState(false)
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

  useEffect(() => {
    window.localStorage.setItem('subtitle-mode', mode)
  }, [mode])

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
        setCleanSlateInput(decoded.text)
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
    setCleanSlateInput(null)
    setStudioEdited(false)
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

  function handleSourcePaste(event: ClipboardEvent<HTMLTextAreaElement>) {
    const target = event.currentTarget
    const replacingWholeDocument = target.selectionStart === 0 && target.selectionEnd === input.length
    if (!input.trim() || replacingWholeDocument) {
      window.setTimeout(() => {
        setCleanSlateInput(target.value)
        setStudioEdited(false)
      })
    }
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
    setStudioEdited(false)
    setCleanSlateInput(samples[format])
    setInput(samples[format])
    if (sourceChoice !== 'auto') setSourceChoice(format)
    if (!targetTouched) setTargetFormat(format === 'vtt' ? 'srt' : 'vtt')
  }

  function clearAll() {
    setSourceFile(null)
    setSourceMeta(null)
    setSourceEdited(false)
    setStudioEdited(false)
    setResetNotice(false)
    setCleanSlateInput(null)
    setInput('')
    setResult(null)
    setEditedOutput('')
    setError(null)
    setDetection(null)
    setShiftAmount('')
  }

  function resetEdits() {
    if (cleanSlateInput !== null) {
      setInput(cleanSlateInput)
      setSourceEdited(false)
    }
    if (result) setEditedOutput(result.output)
    setStudioEdited(false)
    setResetVersion((version) => version + 1)
    setResetNotice(true)
    window.setTimeout(() => setResetNotice(false), 1600)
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
  const sourceDiffersFromCleanSlate = cleanSlateInput !== null && input !== cleanSlateInput
  const canResetEdits = sourceDiffersFromCleanSlate || outputIsEdited || studioEdited
  const showResetControl = canResetEdits || resetNotice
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
            <p className="signal-caption">preparing the structured text you need</p>
          </div>
        </section>

        <section className="console" aria-label="Subtitle format converter">
          <div className="console-strip">
            <div>
              <span className="strip-label">conversion path</span>
              <strong>{sourceLabel} <span aria-hidden="true">→</span> {targetLabel}</strong>
            </div>
            <div className="mode-switch" role="group" aria-label="Workflow mode">
              <button type="button" className={mode === 'convert' ? 'is-active' : ''} aria-pressed={mode === 'convert'} onClick={() => setMode('convert')}>Convert</button>
              <button type="button" className={mode === 'studio' ? 'is-active' : ''} aria-pressed={mode === 'studio'} onClick={() => setMode('studio')}>Studio</button>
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
              {showResetControl && (
                <button
                  type="button"
                  className="button ghost"
                  disabled={!canResetEdits}
                  title={cleanSlateInput !== null ? 'Restore the last opened or pasted source and discard local edits' : 'Discard output and Studio edits'}
                  onClick={resetEdits}
                >
                  {resetNotice ? 'Edits reset' : 'Reset edits'}
                </button>
              )}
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

          {result && (
            <div hidden={mode !== 'studio' && !inspectOnly}>
              <CueTimingEditor
                key={resetVersion}
                result={result}
                targetFormat={conversionTargetFormat}
                inspectOnly={inspectOnly || mode === 'studio'}
                onOutput={setEditedOutput}
                onDirtyChange={setStudioEdited}
              />
            </div>
          )}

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
                  onPaste={handleSourcePaste}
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
