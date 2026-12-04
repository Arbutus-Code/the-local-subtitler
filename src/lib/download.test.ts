import { describe, expect, it } from 'vitest'
import { editedSourceFileName, outputFileName, outputMimeType } from './download'

describe('outputFileName', () => {
  it('uses the target extension and preserves language suffixes', () => {
    expect(outputFileName('movie.en.srt', 'vtt')).toBe('movie.en.vtt')
  })

  it('removes path traversal and unsafe filename characters', () => {
    expect(outputFileName('../../bad<name>.srt', 'vtt')).toBe('bad_name_.vtt')
  })

  it('avoids empty dotfiles and Windows device names', () => {
    expect(outputFileName('...srt', 'vtt')).toBe('converted.vtt')
    expect(outputFileName('CON.srt', 'vtt')).toBe('_CON.vtt')
  })

  it('uses the correct extension for each target format', () => {
    expect(outputFileName('captions.vtt', 'srt')).toBe('captions.srt')
    expect(outputFileName('captions.vtt', 'sbv')).toBe('captions.sbv')
    expect(outputFileName('captions.vtt', 'ttml')).toBe('captions.ttml')
    expect(outputFileName('captions.vtt', 'ass')).toBe('captions.ass')
  })
})

describe('editedSourceFileName', () => {
  it('keeps the source stem while replacing the subtitle extension', () => {
    expect(editedSourceFileName('movie.en.dfxp', 'ttml')).toBe('movie.en.dfxp')
    expect(editedSourceFileName(undefined, null)).toBe('edited-subtitles.txt')
  })
})

describe('outputMimeType', () => {
  it('uses format-specific MIME types', () => {
    expect(outputMimeType('vtt')).toBe('text/vtt;charset=utf-8')
    expect(outputMimeType('srt')).toBe('application/x-subrip;charset=utf-8')
    expect(outputMimeType('ttml')).toBe('application/ttml+xml;charset=utf-8')
  })
})
