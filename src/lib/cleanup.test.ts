import { describe, expect, it } from 'vitest'
import { conservativeCleanup, needsCleanup } from './cleanup'

describe('conservativeCleanup', () => {
  it('normalizes line endings, trailing whitespace, nulls, and blank runs', () => {
    expect(conservativeCleanup('\uFEFFone  \r\n\r\n\r\ntwo\0\r')).toBe('one\n\ntwo�\n')
  })

  it('leaves already clean text unchanged', () => {
    expect(conservativeCleanup('one\n\ntwo\n')).toBe('one\n\ntwo\n')
    expect(needsCleanup('one\n\ntwo\n')).toBe(false)
  })
})
