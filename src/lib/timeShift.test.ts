import { describe, expect, it } from 'vitest'
import { isTimeShiftDraft, parseNumericTimeShift } from './timeShift'

describe('structured numeric time shifts', () => {
  it('treats an empty value as no shift', () => {
    expect(parseNumericTimeShift('', 's')).toEqual({ ok: true, milliseconds: 0, normalized: '' })
  })

  it('accepts only numeric drafts while typing', () => {
    expect(isTimeShiftDraft('-12.5')).toBe(true)
    expect(isTimeShiftDraft('+')).toBe(true)
    expect(isTimeShiftDraft('1.5s')).toBe(false)
    expect(isTimeShiftDraft('later')).toBe(false)
    expect(isTimeShiftDraft('1.2.3')).toBe(false)
  })

  it('applies milliseconds, seconds, and minutes explicitly', () => {
    expect(parseNumericTimeShift('-250', 'ms')).toMatchObject({ milliseconds: -250 })
    expect(parseNumericTimeShift('1.5', 's')).toMatchObject({ milliseconds: 1500 })
    expect(parseNumericTimeShift('-0.5', 'min')).toMatchObject({ milliseconds: -30000 })
  })

  it('rejects incomplete numeric input before conversion', () => {
    expect(parseNumericTimeShift('-', 's').ok).toBe(false)
    expect(parseNumericTimeShift('.', 's').ok).toBe(false)
  })
})
