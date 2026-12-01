export type DeckFrameworkMode = 'canonical' | 'legacy_compatible';
export function renderDeckFrameworkDirective(): string {
  throw new Error('deck framework is out of scope for this app');
}

export function renderLegacyDeckCompatibilityDirective(): string {
  throw new Error('deck framework is out of scope for this app');
}
