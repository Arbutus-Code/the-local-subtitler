import init, {
  convert_subtitles,
  converter_version,
  detect_subtitle_format,
  repair_subtitles,
  serialize_cues,
  repair_timing_subtitles,
} from '../wasm/pkg/local_subtitler_wasm.js'

export type SubtitleFormat = 'srt' | 'vtt' | 'sbv' | 'ttml' | 'ass' | 'ssa'
export type SourceFormatChoice = 'auto' | SubtitleFormat

export interface CueData {
  identifier: string | null
  startMs: number
  endMs: number
  text: string
  speaker?: string | null
  alignment?: 'start' | 'center' | 'end' | string | null
  vttSettings?: string | null
  assLayer?: string | null
  assStyle?: string | null
  assMarginL?: string | null
  assMarginR?: string | null
  assMarginV?: string | null
  assEffect?: string | null
  ttmlStyle?: string | null
  ttmlRegion?: string | null
}

export interface DocumentData {
  format?: string | null
  vttHeader?: string | null
  vttMetadataBlocks?: string[]
  assScriptInfo?: string | null
  assStyles?: string | null
  ttmlRootOpen?: string | null
  ttmlHead?: string | null
}

export interface ConversionSuccess {
  ok: true
  inputFormat: SubtitleFormat
  outputFormat: SubtitleFormat
  output: string
  cues: CueData[]
  cueCount: number
  skippedBlocks: number
  warningCount: number
  warnings: string[]
  droppedFeatures: string[]
  durationMs: number
  document: DocumentData
}

export interface DetectionSuccess {
  ok: true
  format: SubtitleFormat | null
  confidence: 'high' | 'medium' | 'low'
  reason: string
}

interface ConversionFailure {
  ok: false
  error: string
}

type ConversionPayload = ConversionSuccess | ConversionFailure
type DetectionPayload = DetectionSuccess | ConversionFailure

let modulePromise: Promise<unknown> | undefined

async function loadConverter() {
  modulePromise ??= init()
  await modulePromise
}

export async function getConverterVersion() {
  await loadConverter()
  return converter_version()
}

export async function convertSubtitles(
  input: string,
  inputFormat: SourceFormatChoice,
  outputFormat: SubtitleFormat,
  timeShiftMs = 0,
  filenameHint = '',
): Promise<ConversionSuccess> {
  await loadConverter()
  const raw = convert_subtitles(input, inputFormat, outputFormat, BigInt(timeShiftMs), filenameHint)
  const payload = JSON.parse(raw) as ConversionPayload
  if (!payload.ok) {
    throw new Error(payload.error)
  }
  return payload
}

export async function detectSubtitleFormat(input: string, filenameHint = ''): Promise<DetectionSuccess> {
  await loadConverter()
  const payload = JSON.parse(detect_subtitle_format(input, filenameHint)) as DetectionPayload
  if (!payload.ok) {
    throw new Error(payload.error)
  }
  return payload
}

export async function repairSubtitles(input: string, inputFormat: SourceFormatChoice, filenameHint = ''): Promise<ConversionSuccess> {
  await loadConverter()
  const payload = JSON.parse(repair_subtitles(input, inputFormat, filenameHint)) as ConversionPayload
  if (!payload.ok) {
    throw new Error(payload.error)
  }
  return payload
}

export async function serializeCueData(cues: CueData[], outputFormat: SubtitleFormat, document?: DocumentData): Promise<string> {
  await loadConverter()
  const payload = JSON.parse(serialize_cues(JSON.stringify(cues), outputFormat, document ? JSON.stringify(document) : null)) as { ok: true; output: string } | ConversionFailure
  if (!payload.ok) throw new Error(payload.error)
  return payload.output
}

export async function repairTimingSubtitles(input: string, inputFormat: SourceFormatChoice, filenameHint = ''): Promise<ConversionSuccess> {
  await loadConverter()
  const payload = JSON.parse(repair_timing_subtitles(input, inputFormat, filenameHint)) as ConversionPayload
  if (!payload.ok) throw new Error(payload.error)
  return payload
}
