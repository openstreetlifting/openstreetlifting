import { describe, expect, it } from 'vitest';
import { countryName } from './format.js';
import { byLabel } from './sort.js';

describe('byLabel', () => {
  const codes = ['DE', 'CH', 'ES', 'FR'];

  it('orders countries by their name in the given locale', () => {
    expect(byLabel(codes, (code) => countryName(code, 'fr'), 'fr')).toEqual([
      'DE',
      'ES',
      'FR',
      'CH',
    ]);
    expect(byLabel(codes, (code) => countryName(code, 'en'), 'en')).toEqual([
      'FR',
      'DE',
      'ES',
      'CH',
    ]);
  });

  it('ignores accents and case', () => {
    expect(byLabel(['Zed', 'Équipe', 'eagle'], (name) => name, 'fr')).toEqual([
      'eagle',
      'Équipe',
      'Zed',
    ]);
  });

  it('leaves the input untouched', () => {
    byLabel(codes, (code) => code, 'en');
    expect(codes).toEqual(['DE', 'CH', 'ES', 'FR']);
  });
});
