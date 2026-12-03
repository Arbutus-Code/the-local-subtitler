import { describe, expect, it } from 'vitest'
import { decodeSubtitleBytes, formatBytes } from './fileEncoding'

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
})

describe('formatBytes', () => {
  it('formats compact byte sizes', () => {
    expect(formatBytes(900)).toBe('900 B')
    expect(formatBytes(2048)).toBe('2.0 KB')
  })
})
