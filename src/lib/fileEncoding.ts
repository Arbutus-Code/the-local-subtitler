export type EncodingChoice = 'auto' | 'utf-8' | 'utf-16le' | 'utf-16be' | 'windows-1252'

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

  try {
    return { text: decode(bytes, 'utf-8', true), encoding: 'utf-8', byteLength: bytes.byteLength }
  } catch {
    return { text: decode(bytes, 'windows-1252'), encoding: 'windows-1252', byteLength: bytes.byteLength }
  }
}

export async function readSubtitleFile(file: File, encoding: EncodingChoice) {
  const bytes = new Uint8Array(await file.arrayBuffer())
  return decodeSubtitleBytes(bytes, encoding)
}

export function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
}
