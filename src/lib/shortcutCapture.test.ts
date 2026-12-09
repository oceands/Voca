import { describe, expect, it } from 'vitest';
import { isShortcutTokenHeld, matchesShortcutCombo } from './shortcutCapture';

describe('shortcutCapture matcher', () => {
  it('matches generic modifiers with side-specific held tokens', () => {
    expect(isShortcutTokenHeld('Ctrl', ['Left Ctrl'])).toBe(true);
    expect(isShortcutTokenHeld('Ctrl', ['Right Ctrl'])).toBe(true);
    expect(isShortcutTokenHeld('Shift', ['Right Shift'])).toBe(true);
    expect(isShortcutTokenHeld('Alt', ['Right Alt'])).toBe(true);

    expect(matchesShortcutCombo('Ctrl+Shift+Space', ['Left Ctrl', 'Left Shift', 'Space'])).toBe(
      true
    );
    expect(matchesShortcutCombo('Ctrl+Shift+Space', ['Left Ctrl', 'Left Shift'])).toBe(false);
  });

  it('enforces exact side matching for side-specific shortcuts', () => {
    expect(isShortcutTokenHeld('Right Ctrl', ['Left Ctrl'])).toBe(false);
    expect(isShortcutTokenHeld('Right Ctrl', ['Right Ctrl'])).toBe(true);

    expect(
      matchesShortcutCombo('Right Ctrl+Right Shift', ['Right Ctrl', 'Right Shift'])
    ).toBe(true);
    expect(matchesShortcutCombo('Right Ctrl+Right Shift', ['Left Ctrl', 'Right Shift'])).toBe(
      false
    );
    expect(matchesShortcutCombo('Right Alt', ['Right Alt'])).toBe(true);
    expect(matchesShortcutCombo('Right Alt', ['Left Alt'])).toBe(false);
  });
});
