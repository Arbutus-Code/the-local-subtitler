export type EncodingChoice = 'auto' | 'utf-8' | 'utf-16le' | 'utf-16be' | 'windows-1252'

export const MAX_SUBTITLE_FILE_BYTES = 10 * 1024 * 1024

export interface DecodedSubtitle {
  text: string
  encoding: string
  byteLength: number
}

function decode(bytes: Uint8Array, encoding: string, fatal = false) {
  return new TextDecoder(encoding, { fatal }).decode(bytes)
}

export function decodeSubtitleBytes(bytes: Uint8Array, choice: EncodingChoice = 'auto'): DecodedSubtitle {
  if (choice !== 'auto') {
    return { text: decode(bytes, choice), encoding: choice, byteLength: bytes.byteLength }
  }

  if (bytes.length >= 3 && bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) {
    return { text: decode(bytes, 'utf-8'), encoding: 'utf-8', byteLength: bytes.byteLength }
  }
  if (bytes.length >= 2 && bytes[0] === 0xff && bytes[1] === 0xfe) {
    return { text: decode(bytes, 'utf-16le'), encoding: 'utf-16le', byteLength: bytes.byteLength }
  }
  if (bytes.length >= 2 && bytes[0] === 0xfe && bytes[1] === 0xff) {
    return { text: decode(bytes, 'utf-16be'), encoding: 'utf-16be', byteLength: bytes.byteLength }
  }

  const utf16Encoding = detectUtf16WithoutBom(bytes)
  if (utf16Encoding) {
    return { text: decode(bytes, utf16Encoding), encoding: utf16Encoding, byteLength: bytes.byteLength }
  }

  try {
    return { text: decode(bytes, 'utf-8', true), encoding: 'utf-8', byteLength: bytes.byteLength }
  } catch {
    return { text: decode(bytes, 'windows-1252'), encoding: 'windows-1252', byteLength: bytes.byteLength }
  }
}

function detectUtf16WithoutBom(bytes: Uint8Array): 'utf-16le' | 'utf-16be' | null {
  const sampleLength = Math.min(bytes.length, 4096)
  if (sampleLength < 8) return null

  let evenCount = 0
  let oddCount = 0
  let evenZeros = 0
  let oddZeros = 0

  for (let index = 0; index < sampleLength; index += 1) {
    if (index % 2 === 0) {
      evenCount += 1
      if (bytes[index] === 0) evenZeros += 1
    } else {
      oddCount += 1
      if (bytes[index] === 0) oddZeros += 1
    }
  }

  const evenZeroRate = evenZeros / evenCount
  const oddZeroRate = oddZeros / oddCount
  if (oddZeroRate > 0.3 && evenZeroRate < 0.05) return 'utf-16le'
  if (evenZeroRate > 0.3 && oddZeroRate < 0.05) return 'utf-16be'
  return null
}

export async function readSubtitleFile(file: File, encoding: EncodingChoice) {
  if (file.size > MAX_SUBTITLE_FILE_BYTES) {
    throw new Error('That file is larger than the 10 MiB local conversion limit.')
  }
  const bytes = new Uint8Array(await file.arrayBuffer())
  return decodeSubtitleBytes(bytes, encoding)
}

export function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
}
