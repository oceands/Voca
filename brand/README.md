# Voca Brand Kit — *The Acoustic Blossom*

**Voca** is an open-source desktop voice-to-text assistant built around fast, natural speech capture. Its pictorial mark pairs a morphing **Cymatic Orb**—inspired by standing acoustic waves—with a carved four-lobed **Acoustic Blossom** star and a pulsing central vocal pearl.

---

## 1. Pictorial Mark Concept — *The Acoustic Blossom*

- **Single Unified Cymatic Orb:** A $C^1$-continuous 4-segment cubic Bézier orb (`128×128` viewBox) rendered in a smooth diagonal **Electric Teal → Soft Rose** gradient (`#00F0CE` → `#00D4B4` → `#FF4D79`) with a soft radial highlight sheen.
- **Carved Acoustic Blossom & Vocal Pearl:** A breathing four-lobed cymatic star (`B0 → B1 → B2 → B0`) carved via `<mask>` through the orb, edged with an etched-glass highlight, and anchored at `(64, 64)` by a pulsing **Pearl (`#F8F9FA`)** core (`2.6s` cycle).

### Motion Specification
- **Engine:** Native SVG SMIL `<animate attributeName="d">` using four matched $C^1$-continuous outer orb keyframes (`5.2s` cycle) and three symmetric Acoustic Blossom resonance keyframes (`2.6s` cycle).
- **Easing:** Symmetric cubic-bezier spline (`0.45 0 0.55 1`).

### Floating Dictation Pill HUD
- **Trigger:** Pressing the global hotkey (`⌘ + Shift + Space` or `Space` in preview) springs a compact `40px`-tall obsidian capsule up from the bottom-center of the screen.
- **Anatomy:** Circular state core dot on the left (Soft Rose `#FF4D79` while listening, Electric Teal `#00D4B4` while transcribing), **9 reactive micro-beads** in the center that morph from `3.5×3.5` dots into audio-wave micro-bars during speech, and a subtle circular `×` dismiss button on the right.

### Logo Assets (`brand/logos/`)

| File | Purpose | Format |
| :--- | :--- | :--- |
| `voca-icon-animated.svg` | Desktop app squircle icon with single unified morphing orb, Acoustic Blossom cutout & central pearl | Animated SVG (SMIL) |
| `voca-icon-static.svg` | Static desktop app icon frozen at balanced crown (`F0` + `B0`) | Static SVG |
| `voca-mark-animated.svg` | Transparent animated pictorial mark adapting pearl & edge contrast to `prefers-color-scheme` | Animated SVG (SMIL) |
| `voca-mark-dark.svg` | Transparent static pictorial mark for dark backgrounds | Static SVG |
| `voca-mark-light.svg` | Transparent static pictorial mark with deeper teal/rose contrast for light backgrounds | Static SVG |
| `voca-wordmark-animated.svg` | Horizontal lockup combining the animated pictorial icon + `"Voca"` in `Instrument Serif` | Animated SVG (SMIL) |
| `voca-tray-monochrome.svg` | `24×24` single-color (`currentColor`, `fill-rule="evenodd"`) menubar / system tray pictorial icon | Static SVG |

### Usage & Clearspace
- **Minimum Clearspace:** Maintain at least `0.25×` the icon width around the squircle or mark.
- **Minimum Size:** Use `voca-icon-static.svg` down to `16px × 16px` for dock/taskbar/favicon exports; use `voca-tray-monochrome.svg` for macOS menubar & Windows/Linux system trays.
- **Do Not:** Distort aspect ratios, replace the carved Acoustic Blossom mask with an opaque sticker, or place low-contrast grays behind the orb.

---

## 2. Color System

Voca pairs two crisp neutral canvases (**Obsidian** & **Pearl**) with dual acoustic accents: **Electric Teal (`#00D4B4`)** and **Soft Rose (`#FF4D79`)**.

### Brand Accents

| Token | Dark Value | Light Value | Role |
| :--- | :--- | :--- | :--- |
| `--voca-teal` | `#00D4B4` | `#00B89C` | Primary cymatic core & resonance accent |
| `--voca-teal-text` | `#2CE6C8` | `#007A68` | WCAG AA text & link accent |
| `--voca-rose` | `#FF4D79` | `#E63963` | Harmonic counter-wave & live mic pulse |
| `--voca-rose-text` | `#FF6B90` | `#C81E4B` | WCAG AA rose text accent |

### Obsidian (Default Dark Theme)

| Token | Value | Role |
| :--- | :--- | :--- |
| `--voca-bg` | `#0B0C0F` | App window & canvas background (Obsidian Void) |
| `--voca-surface` | `#13151B` | Floating HUD, cards, popovers (Liquid Slate) |
| `--voca-surface-subtle` | `#1C1F28` | Elevated controls, hotkey chips (Elevated Carbon) |
| `--voca-border` | `rgba(248, 249, 250, 0.09)` | Hairline dividers |
| `--voca-border-strong` | `rgba(248, 249, 250, 0.16)` | Focused inputs & active strokes |
| `--voca-text` | `#F8F9FA` | Primary text (Pearl) |
| `--voca-text-muted` | `#A4AAB8` | Secondary labels (Cool Mist) |
| `--voca-text-subtle` | `#878E9E` | Metadata & placeholders (Silver Slate) |

### Pearl (Light Theme)

| Token | Value | Role |
| :--- | :--- | :--- |
| `--voca-bg` | `#F8F9FA` | Light canvas background (Pearl) |
| `--voca-surface` | `#FFFFFF` | Cards & floating panels |
| `--voca-surface-subtle` | `#EFF1F5` | Recessed inputs & chips |
| `--voca-border` | `#E1E5EC` | Hairline dividers |
| `--voca-border-strong` | `#CBD2DE` | Focused inputs & active strokes |
| `--voca-text` | `#0B0C0F` | Primary text (Obsidian) |
| `--voca-text-muted` | `#4B5162` | Secondary labels |
| `--voca-text-subtle` | `#5E6577` | Metadata & placeholders |

### Voice Pipeline Semantic States

| State | Dark Hex | Light Hex | Meaning |
| :--- | :--- | :--- | :--- |
| **Listening** | `#FF4D79` | `#D92654` | Active microphone capture |
| **Transcribing** | `#00D4B4` | `#007A68` | Audio processing / Whisper inference |
| **Ready** | `#34D399` | `#0F8A5F` | Text inserted / pipeline ready |
| **Local Mode** | `#7C9BFF` | `#3B5BDB` | Offline / on-device model active |
| **Error** | `#F87171` | `#DC2626` | Mic permission or engine failure |

---

## 3. Typography System

All three typefaces are open-source (SIL Open Font License) and distinctive across editorial display, desktop UI, and technical telemetry.

| Role | Font Family | Weights | Purpose |
| :--- | :--- | :--- | :--- |
| **Display & Wordmark** | `Instrument Serif` | `400` (Regular & Italic) | Editorial wordmark, hero titles, onboarding headlines |
| **UI & Live Transcripts** | `Manrope` | `400`, `500`, `600`, `700` | Settings UI, dictation history, controls, body copy |
| **Hotkeys & Telemetry** | `JetBrains Mono` | `400`, `500` | Global shortcuts (`⌘ + Shift + Space`), sample rates, latency (`ms`) |

### Type Scale

| Level | Family | Size | Line Height | Letter Spacing | Weight |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `display` | Instrument Serif | `56px` (`3.5rem`) | `1.02` | `-0.025em` | `400` |
| `h1` | Instrument Serif | `38px` (`2.375rem`) | `1.08` | `-0.02em` | `400` |
| `h2` | Instrument Serif | `28px` (`1.75rem`) | `1.14` | `-0.015em` | `400` |
| `h3` | Manrope | `20px` (`1.25rem`) | `1.30` | `-0.015em` | `600` |
| `body-lg` | Manrope | `17px` (`1.0625rem`) | `1.55` | `-0.005em` | `400` |
| `body` | Manrope | `15px` (`0.9375rem`) | `1.55` | `0em` | `400` |
| `caption` | Manrope | `13px` (`0.8125rem`) | `1.45` | `0.01em` | `500` |
| `micro` | JetBrains Mono | `12px` (`0.75rem`) | `1.35` | `0.06em` | `500` |

---

## 4. Tokens & Interactive Preview

- **CSS Variables:** `brand/tokens/brand-tokens.css`
- **JSON Tokens:** `brand/tokens/brand-tokens.json`
- **Interactive Preview Board:** Open `brand/preview.html` in any browser to test real-time cymatic path interpolation across voice states (`Listening`, `Idle`, `Transcribing`, `Ready`), toggle Obsidian / Pearl themes, copy color hex codes, and inspect live typography specimens.
