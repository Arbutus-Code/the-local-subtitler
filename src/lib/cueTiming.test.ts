import { describe, expect, it } from 'vitest'
import { formatCueTime, parseCueTime } from './cueTiming'

describe('cue timing editor values', () => {
  it('formats and parses millisecond clock values', () => {
    expect(formatCueTime(3723456)).toBe('01:02:03.456')
    expect(parseCueTime('01:02:03.456')).toBe(3723456)
    expect(parseCueTime('02:03.5')).toBe(123500)
  })
  it('rejects malformed values', () => {
    expect(parseCueTime('soon')).toBeNull()
    expect(parseCueTime('01:99:00')).toBeNull()
  })
})
