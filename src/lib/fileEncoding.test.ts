import { describe, expect, it } from 'vitest'
import { decodeSubtitleBytes, formatBytes, MAX_SUBTITLE_FILE_BYTES, readSubtitleFile } from './fileEncoding'

describe('decodeSubtitleBytes', () => {
  it('decodes UTF-8 with a BOM', () => {
    const bytes = new Uint8Array([0xef, 0xbb, 0xbf, 0x68, 0x69])
    expect(decodeSubtitleBytes(bytes)).toMatchObject({ text: 'hi', encoding: 'utf-8' })
  })

  it('detects UTF-16LE by BOM', () => {
    const bytes = new Uint8Array([0xff, 0xfe, 0x68, 0x00, 0x69, 0x00])
    expect(decodeSubtitleBytes(bytes)).toMatchObject({ text: 'hi', encoding: 'utf-16le' })
  })

  it('falls back to windows-1252 for non UTF-8 bytes', () => {
    const bytes = new Uint8Array([0x93, 0x68, 0x69, 0x94])
    expect(decodeSubtitleBytes(bytes)).toMatchObject({ text: '“hi”', encoding: 'windows-1252' })
  })

  it('detects UTF-16LE without a BOM using null-byte distribution', () => {
    const text = '1\n00:00:01,000 --> 00:00:02,000\nHello\n'
    const bytes = new Uint8Array(text.length * 2)
    for (let index = 0; index < text.length; index += 1) {
      bytes[index * 2] = text.charCodeAt(index)
      bytes[index * 2 + 1] = 0
    }
    expect(decodeSubtitleBytes(bytes)).toMatchObject({ text, encoding: 'utf-16le' })
  })

  it('detects UTF-16BE without a BOM using null-byte distribution', () => {
    const text = '1\n00:00:01,000 --> 00:00:02,000\nHello\n'
    const bytes = new Uint8Array(text.length * 2)
    for (let index = 0; index < text.length; index += 1) {
      bytes[index * 2] = 0
      bytes[index * 2 + 1] = text.charCodeAt(index)
    }
    expect(decodeSubtitleBytes(bytes)).toMatchObject({ text, encoding: 'utf-16be' })
  })
})

describe('readSubtitleFile', () => {
  it('rejects files above the local conversion limit before reading them', async () => {
    const file = new File([], 'large.srt')
    Object.defineProperty(file, 'size', { value: MAX_SUBTITLE_FILE_BYTES + 1 })
    await expect(readSubtitleFile(file, 'auto')).rejects.toThrow('10 MiB local conversion limit')
  })
})

describe('formatBytes', () => {
  it('formats compact byte sizes', () => {
    expect(formatBytes(900)).toBe('900 B')
    expect(formatBytes(2048)).toBe('2.0 KB')
  })
})
