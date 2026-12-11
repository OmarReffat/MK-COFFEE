import { describe, expect, it } from 'vitest'
import { parseMinor, parseWeight } from './transport'

describe('amount entry', () => {
  it('reads Western, Arabic and Persian decimal forms as integers', () => {
    expect(parseMinor('135.25')).toBe(13525)
    expect(parseMinor('١٣٥٫٢٥')).toBe(13525)
    expect(parseMinor('۱۳۵٫۲۵')).toBe(13525)
    expect(parseMinor('0.1')).toBe(10)
  })

  it('rejects malformed, negative, excess precision and oversized money input', () => {
    for (const value of ['', '-1', '1.001', '1e2', '1.23.4', '90000000000.01']) {
      expect(parseMinor(value)).toBeNull()
    }
    expect(parseMinor('90000000000.00')).toBe(9_000_000_000_000)
  })
})

describe('weight entry', () => {
  it('converts grams and localized kilograms to exact integer grams', () => {
    expect(parseWeight('250', false)).toBe(250)
    expect(parseWeight('٠٫٢٥٠', true)).toBe(250)
    expect(parseWeight('۱٫۱۲۵', true)).toBe(1125)
  })

  it('rejects fractional grams, nonpositive, and out-of-range weights', () => {
    expect(parseWeight('1.5', false)).toBeNull()
    expect(parseWeight('0.0005', true)).toBeNull()
    expect(parseWeight('0', false)).toBeNull()
    expect(parseWeight('1000.001', true)).toBeNull()
  })
})
