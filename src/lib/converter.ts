import init, { convert_srt_to_vtt, convert_vtt_to_srt, converter_version } from '../wasm/pkg/local_subtitler_wasm.js'

export interface ConversionSuccess {
  ok: true
  inputFormat: string
  outputFormat: string
  output: string
  cueCount: number
  skippedBlocks: number
  warnings: string[]
  droppedFeatures: string[]
  durationMs: number
}

interface ConversionFailure {
  ok: false
  error: string
}

type ConversionPayload = ConversionSuccess | ConversionFailure

let modulePromise: Promise<unknown> | undefined

async function loadConverter() {
  modulePromise ??= init()
  await modulePromise
}

export async function getConverterVersion() {
  await loadConverter()
  return converter_version()
}

export type ConversionDirection = 'srt-to-vtt' | 'vtt-to-srt'

export async function convertSubtitles(input: string, direction: ConversionDirection): Promise<ConversionSuccess> {
  await loadConverter()
  const raw = direction === 'srt-to-vtt' ? convert_srt_to_vtt(input) : convert_vtt_to_srt(input)
  const payload = JSON.parse(raw) as ConversionPayload
  if (!payload.ok) {
    throw new Error(payload.error)
  }
  return payload
}
