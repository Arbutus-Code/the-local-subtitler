import type { ConversionDirection } from './converter'

const windowsReservedName = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i

export function outputFileName(sourceName: string | undefined, direction: ConversionDirection) {
  const extension = direction === 'srt-to-vtt' ? 'vtt' : 'srt'
  if (!sourceName) return `converted.${extension}`

  const fileName = sourceName.split(/[\\/]/).pop() ?? ''
  const withoutSubtitleExtension = fileName.replace(/\.(srt|vtt)$/i, '')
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

  if (!base) base = 'converted'
  if (windowsReservedName.test(base)) base = `_${base}`
  return `${base}.${extension}`
}

export function outputMimeType(direction: ConversionDirection) {
  return direction === 'srt-to-vtt'
    ? 'text/vtt;charset=utf-8'
    : 'application/x-subrip;charset=utf-8'
}
