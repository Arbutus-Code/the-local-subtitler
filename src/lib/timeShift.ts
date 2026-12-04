export interface TimeShiftParseSuccess {
  ok: true
  milliseconds: number
  normalized: string
}

export interface TimeShiftParseFailure {
  ok: false
  error: string
}

export type TimeShiftParseResult = TimeShiftParseSuccess | TimeShiftParseFailure
export type TimeShiftUnit = 'ms' | 's' | 'min'

export function isTimeShiftDraft(value: string) {
  return /^[+-]?(?:\d*(?:\.\d*)?)?$/.test(value)
}

export function parseNumericTimeShift(value: string, unit: TimeShiftUnit): TimeShiftParseResult {
  const input = value.trim()
  if (!input) return { ok: true, milliseconds: 0, normalized: '' }
  if (!/^[+-]?(?:\d+(?:\.\d+)?|\.\d+)$/.test(input)) {
    return { ok: false, error: 'Enter a complete numeric offset, such as -0.5 or 1.25.' }
  }

  const multiplier = unit === 'min' ? 60_000 : unit === 's' ? 1_000 : 1
  const milliseconds = Math.round(Number(input) * multiplier)
  if (!Number.isSafeInteger(milliseconds)) {
    return { ok: false, error: 'That time shift is too large to apply safely.' }
  }
  return { ok: true, milliseconds, normalized: formatShift(milliseconds) }
}

function formatShift(milliseconds: number) {
  if (milliseconds === 0) return ''
  const sign = milliseconds < 0 ? '-' : '+'
  const absolute = Math.abs(milliseconds)
  return absolute % 1000 === 0 ? `${sign}${absolute / 1000}s` : `${sign}${absolute}ms`
}
