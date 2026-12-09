export type DomModifierCode =
  | 'ControlLeft'
  | 'ControlRight'
  | 'AltLeft'
  | 'AltRight'
  | 'ShiftLeft'
  | 'ShiftRight'
  | 'MetaLeft'
  | 'MetaRight';

const MODIFIER_CODES = new Set<string>([
  'ControlLeft',
  'ControlRight',
  'AltLeft',
  'AltRight',
  'ShiftLeft',
  'ShiftRight',
  'MetaLeft',
  'MetaRight',
]);

const SPECIAL_KEY_MAP: Record<string, string> = {
  Space: 'Space',
  Enter: 'Return',
  Tab: 'Tab',
  Escape: 'Escape',
  Backspace: 'Delete',
  Delete: 'ForwardDelete',
  Insert: 'Insert',
  Pause: 'Pause',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  Minus: '-',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backquote: '`',
  IntlBackslash: '§',
  NumpadDecimal: 'KeypadDecimal',
  NumpadMultiply: 'KeypadMultiply',
  NumpadAdd: 'KeypadPlus',
  NumpadDivide: 'KeypadDivide',
  NumpadEnter: 'KeypadEnter',
  NumpadSubtract: 'KeypadMinus',
  NumpadEqual: 'KeypadEquals',
  NumpadComma: 'KeypadComma',
  CapsLock: 'CapsLock',
  ScrollLock: 'ScrollLock',
  NumLock: 'NumLock',
  PrintScreen: 'PrintScreen',
  ContextMenu: 'ContextMenu',
  MediaPlayPause: 'PlayPause',
  MediaStop: 'Stop',
  MediaTrackPrevious: 'PrevTrack',
  MediaTrackNext: 'NextTrack',
};

export function isMacPlatform(): boolean {
  if (typeof navigator === 'undefined') return false;
  return /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent);
}

export function mapDomModifier(code: string): DomModifierCode | null {
  return MODIFIER_CODES.has(code) ? (code as DomModifierCode) : null;
}

export function mapDomKey(code: string): string | null {
  if (code in SPECIAL_KEY_MAP) {
    return SPECIAL_KEY_MAP[code];
  }

  if (code.length === 4 && code.startsWith('Key')) {
    const letter = code.slice(3);
    if (letter >= 'A' && letter <= 'Z') {
      return letter;
    }
  }

  if (code.length === 6 && code.startsWith('Digit')) {
    const digit = code.slice(5);
    if (digit >= '0' && digit <= '9') {
      return digit;
    }
  }

  if (code.length === 7 && code.startsWith('Numpad')) {
    const digit = code.slice(6);
    if (digit >= '0' && digit <= '9') {
      return `Keypad${digit}`;
    }
  }

  if (code.startsWith('F')) {
    const num = Number(code.slice(1));
    if (Number.isInteger(num) && num >= 1 && num <= 24 && `F${num}` === code) {
      return code;
    }
  }

  return null;
}

export function formatDomCombo(
  mods: ReadonlySet<DomModifierCode>,
  key: string | null,
  isMac: boolean
): string {
  const parts: string[] = [];

  if (mods.has('ControlLeft')) parts.push('Left Ctrl');
  if (mods.has('ControlRight')) parts.push('Right Ctrl');

  if (mods.has('AltLeft')) parts.push(isMac ? 'Left Option' : 'Left Alt');
  if (mods.has('AltRight')) parts.push(isMac ? 'Right Option' : 'Right Alt');

  if (mods.has('ShiftLeft')) parts.push('Left Shift');
  if (mods.has('ShiftRight')) parts.push('Right Shift');

  if (mods.has('MetaLeft')) parts.push('Left Cmd');
  if (mods.has('MetaRight')) parts.push('Right Cmd');

  if (key !== null) {
    parts.push(key);
  }

  return parts.join('+');
}

export interface DomShortcutSession {
  handleKeyDown: (e: KeyboardEvent) => { preview?: string };
  handleKeyUp: (e: KeyboardEvent) => { commit?: string };
}

export function createDomShortcutSession(isMac: boolean): DomShortcutSession {
  const heldMods = new Set<DomModifierCode>();
  let widestMods = new Set<DomModifierCode>();
  let keyedCombo: string | null = null;
  let lastCtrlLeftDownAt = 0;

  const pruneReleasedModifiers = (e: KeyboardEvent) => {
    if (!e.ctrlKey) {
      heldMods.delete('ControlLeft');
      heldMods.delete('ControlRight');
    }
    if (!e.altKey) {
      heldMods.delete('AltLeft');
      heldMods.delete('AltRight');
    }
    if (!e.shiftKey) {
      heldMods.delete('ShiftLeft');
      heldMods.delete('ShiftRight');
    }
    if (!e.metaKey) {
      heldMods.delete('MetaLeft');
      heldMods.delete('MetaRight');
    }
  };

  return {
    handleKeyDown(e: KeyboardEvent): { preview?: string } {
      if (e.repeat) return {};

      const mod = mapDomModifier(e.code);
      if (mod !== null) {
        if (mod === 'ControlLeft') {
          lastCtrlLeftDownAt = performance.now();
        }
        heldMods.add(mod);

        if (
          mod === 'AltRight' &&
          (e.key === 'AltGraph' ||
            e.getModifierState?.('AltGraph') ||
            (heldMods.has('ControlLeft') && performance.now() - lastCtrlLeftDownAt <= 30))
        ) {
          heldMods.delete('ControlLeft');
          widestMods.delete('ControlLeft');
        }

        if (keyedCombo === null) {
          if (heldMods.size >= widestMods.size) {
            widestMods = new Set(heldMods);
          }
          if (widestMods.size > 0) {
            return { preview: formatDomCombo(widestMods, null, isMac) };
          }
        }
        return {};
      }

      const key = mapDomKey(e.code);
      if (key !== null) {
        pruneReleasedModifiers(e);
        const combo = formatDomCombo(heldMods, key, isMac);
        keyedCombo = combo;
        return { preview: combo };
      }

      return {};
    },

    handleKeyUp(e: KeyboardEvent): { commit?: string } {
      const mod = mapDomModifier(e.code);
      if (mod !== null) {
        heldMods.delete(mod);
        pruneReleasedModifiers(e);
        if (heldMods.size === 0 && keyedCombo === null && widestMods.size > 0) {
          const combo = formatDomCombo(widestMods, null, isMac);
          widestMods.clear();
          return { commit: combo };
        }
        return {};
      }

      const key = mapDomKey(e.code);
      if (key !== null) {
        if (keyedCombo !== null) {
          const combo = keyedCombo;
          keyedCombo = null;
          widestMods.clear();
          return { commit: combo };
        }
        if (key === 'PrintScreen') {
          pruneReleasedModifiers(e);
          const combo = formatDomCombo(heldMods, key, isMac);
          widestMods.clear();
          return { commit: combo };
        }
      }

      return {};
    },
  };
}

export function isShortcutTokenHeld(
  expectedToken: string,
  heldTokens: readonly string[]
): boolean {
  const norm = expectedToken.trim().toLowerCase();
  if (!norm) return false;
  const held = new Set(heldTokens.map((t) => t.trim().toLowerCase()));
  if (held.has(norm)) return true;

  if (norm === 'ctrl' || norm === 'control') {
    return held.has('ctrl') || held.has('left ctrl') || held.has('right ctrl');
  }
  if (norm === 'shift') {
    return held.has('shift') || held.has('left shift') || held.has('right shift');
  }
  if (norm === 'alt' || norm === 'option' || norm === 'opt') {
    return (
      held.has('alt') ||
      held.has('left alt') ||
      held.has('right alt') ||
      held.has('option') ||
      held.has('left option') ||
      held.has('right option')
    );
  }
  if (norm === 'cmd' || norm === 'super' || norm === 'win' || norm === 'meta') {
    return held.has('cmd') || held.has('left cmd') || held.has('right cmd');
  }
  return false;
}

export function matchesShortcutCombo(
  shortcut: string,
  heldTokens: readonly string[]
): boolean {
  const tokens = shortcut
    .split('+')
    .map((s) => s.trim())
    .filter(Boolean);
  if (tokens.length === 0) return false;
  return tokens.every((token) => isShortcutTokenHeld(token, heldTokens));
}

export interface DomKeyMonitor {
  handleKeyDown: (e: KeyboardEvent) => string[];
  handleKeyUp: (e: KeyboardEvent) => string[];
  reset: () => string[];
}

export function createDomKeyMonitor(isMac: boolean): DomKeyMonitor {
  const heldMods = new Set<DomModifierCode>();
  const heldKeys = new Set<string>();
  let lastCtrlLeftDownAt = 0;

  const pruneReleasedModifiers = (e: KeyboardEvent) => {
    if (!e.ctrlKey) {
      heldMods.delete('ControlLeft');
      heldMods.delete('ControlRight');
    }
    if (!e.altKey) {
      heldMods.delete('AltLeft');
      heldMods.delete('AltRight');
    }
    if (!e.shiftKey) {
      heldMods.delete('ShiftLeft');
      heldMods.delete('ShiftRight');
    }
    if (!e.metaKey) {
      heldMods.delete('MetaLeft');
      heldMods.delete('MetaRight');
    }
  };

  const snapshot = (): string[] => {
    const combo = formatDomCombo(heldMods, null, isMac);
    const tokens = combo ? combo.split('+').filter(Boolean) : [];
    for (const k of heldKeys) {
      tokens.push(k);
    }
    return tokens;
  };

  return {
    handleKeyDown(e: KeyboardEvent): string[] {
      const mod = mapDomModifier(e.code);
      if (mod !== null) {
        if (mod === 'ControlLeft') {
          lastCtrlLeftDownAt = performance.now();
        }
        heldMods.add(mod);
        if (
          mod === 'AltRight' &&
          (e.key === 'AltGraph' ||
            e.getModifierState?.('AltGraph') ||
            (heldMods.has('ControlLeft') && performance.now() - lastCtrlLeftDownAt <= 30))
        ) {
          heldMods.delete('ControlLeft');
        }
      } else {
        pruneReleasedModifiers(e);
        const key = mapDomKey(e.code);
        if (key !== null) {
          heldKeys.add(key);
        }
      }
      return snapshot();
    },

    handleKeyUp(e: KeyboardEvent): string[] {
      const mod = mapDomModifier(e.code);
      if (mod !== null) {
        heldMods.delete(mod);
        pruneReleasedModifiers(e);
      } else {
        pruneReleasedModifiers(e);
        const key = mapDomKey(e.code);
        if (key !== null) {
          heldKeys.delete(key);
        }
      }
      return snapshot();
    },

    reset(): string[] {
      heldMods.clear();
      heldKeys.clear();
      return [];
    },
  };
}
