import { describe, expect, it } from 'vitest'
import { scaled, amountFor, matchesSearch } from './transport'
describe('business quantity and price input',()=>{
  it('uses exact decimals and rejects invalid, oversized or over-precise values',()=>{
    expect(scaled('0.25')).toBe(250000)
    expect(scaled('1.50',2)).toBe(150)
    expect(scaled('100',0)).toBe(100)
    expect(scaled('0.0000001')).toBeNaN()
    expect(scaled('1e2')).toBeNaN()
    expect(scaled('-1')).toBeNaN()
    expect(scaled('90000000000')).toBeNaN()
  })
  it('finds Arabic diacritics, digits and multiple terms across fields',()=>{
    expect(matchesSearch('ايس ٢','آيس كوفي','2')).toBe(true)
    expect(matchesSearch('CARAMEL sauce','Caramel','Sauce')).toBe(true)
    expect(matchesSearch('vanilla','Caramel')).toBe(false)
  })
  it('rounds minor-unit prices using integer math',()=>{
    expect(amountFor(1000,2000000)).toBe(2000)
    expect(amountFor(60000,250000)).toBe(15000)
    expect(amountFor(1,500000)).toBe(1)
  })
})
