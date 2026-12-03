import { describe, expect, it } from 'vitest'
import { outputFileName, outputMimeType } from './download'

describe('outputFileName', () => {
  it('uses the target extension and preserves language suffixes', () => {
    expect(outputFileName('movie.en.srt', 'srt-to-vtt')).toBe('movie.en.vtt')
  })

  it('removes path traversal and unsafe filename characters', () => {
    expect(outputFileName('../../bad<name>.srt', 'srt-to-vtt')).toBe('bad_name_.vtt')
  })

  it('avoids empty dotfiles and Windows device names', () => {
    expect(outputFileName('...srt', 'srt-to-vtt')).toBe('converted.vtt')
    expect(outputFileName('CON.srt', 'srt-to-vtt')).toBe('_CON.vtt')
  })

  it('uses the correct extension in reverse conversion', () => {
    expect(outputFileName('captions.vtt', 'vtt-to-srt')).toBe('captions.srt')
  })
})

describe('outputMimeType', () => {
  it('uses format-specific MIME types', () => {
    expect(outputMimeType('srt-to-vtt')).toBe('text/vtt;charset=utf-8')
    expect(outputMimeType('vtt-to-srt')).toBe('application/x-subrip;charset=utf-8')
  })
})
