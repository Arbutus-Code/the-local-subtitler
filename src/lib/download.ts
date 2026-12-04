import type { SubtitleFormat } from './converter'

const windowsReservedName = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i
const subtitleExtensions = ['srt', 'vtt', 'sbv', 'ttml', 'dfxp', 'xml', 'ass', 'ssa']

export const formatLabels: Record<SubtitleFormat, string> = {
  srt: 'SRT',
  vtt: 'VTT',
  sbv: 'SBV',
  ttml: 'TTML',
  ass: 'ASS',
  ssa: 'SSA',
}

export const formatExtensions: Record<SubtitleFormat, string> = {
  srt: 'srt',
  vtt: 'vtt',
  sbv: 'sbv',
  ttml: 'ttml',
  ass: 'ass',
  ssa: 'ssa',
}

function safeBaseName(sourceName: string | undefined, fallback: string) {
  if (!sourceName) return fallback
  const fileName = sourceName.split(/[\\/]/).pop() ?? ''
  const extensionPattern = new RegExp(`\\.(${subtitleExtensions.join('|')})$`, 'i')
  const withoutSubtitleExtension = fileName.replace(extensionPattern, '')
  const withoutAnyFinalExtension = withoutSubtitleExtension === fileName
    ? fileName.replace(/\.[^.]+$/, '')
    : withoutSubtitleExtension

  let base = withoutAnyFinalExtension
    .replace(/[\u0000-\u001f\u007f]/g, '')
    .replace(/[<>:"|?*]/g, '_')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/^\.+/, '')
    .slice(0, 80)
    .trim()

  if (!base) base = fallback
  if (windowsReservedName.test(base)) base = `_${base}`
  return base
}

export function outputFileName(sourceName: string | undefined, targetFormat: SubtitleFormat) {
  return `${safeBaseName(sourceName, 'converted')}.${formatExtensions[targetFormat]}`
}

export function editedSourceFileName(sourceName: string | undefined, sourceFormat: SubtitleFormat | null) {
  const originalExtension = sourceName?.split(/[\\/]/).pop()?.match(/\.([^.]+)$/)?.[1]?.toLowerCase()
  const extension = originalExtension && subtitleExtensions.includes(originalExtension)
    ? originalExtension
    : sourceFormat
      ? formatExtensions[sourceFormat]
      : 'txt'
  return `${safeBaseName(sourceName, 'edited-subtitles')}.${extension}`
}

export function outputMimeType(format: SubtitleFormat) {
  switch (format) {
    case 'vtt':
      return 'text/vtt;charset=utf-8'
    case 'srt':
      return 'application/x-subrip;charset=utf-8'
    case 'ttml':
      return 'application/ttml+xml;charset=utf-8'
    case 'ass':
    case 'ssa':
      return 'text/x-ssa;charset=utf-8'
    case 'sbv':
      return 'text/plain;charset=utf-8'
  }
}

export function sourceMimeType(format: SubtitleFormat | null) {
  return format ? outputMimeType(format) : 'text/plain;charset=utf-8'
}
