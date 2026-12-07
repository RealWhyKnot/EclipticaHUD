# EclipticaHUD Design System

EclipticaHUD is a combat telemetry overlay for Ecliptica players in VRChat. Players keep it open during every run to track the active boss target, live and historical DPS and damage taken, shared party damage, and the combat event log on desktop windows and SteamVR wrist overlays.

## Direction and restraint

Dense, dark, quiet telemetry built for glanceable reading mid-fight. The Pageframe UI preserves the existing GDI layout, dark color palette, and information density, adding only targeted visual upgrades:

- Anti-aliased rounded geometry (`border-radius`) and quiet 1px card hairlines (`rgba(255, 255, 255, 0.06)`).
- `font-variant-numeric: tabular-nums` on every live figure, timer, split, rank, and table column so digits stay steady while updating.
- Crisp 14px inline SVG icons replacing `Segoe MDL2 Assets` glyph codes.
- Restrained top-to-bottom or left-to-right gradient fills on progress bars, DPS/taken histograms, and party bars using the existing `--accent`, `--danger`, and `--good` hues.
- Subtle elevation shadow reserved strictly for floating tooltips, the settings overlay, and the token warning banner.
- True per-pixel alpha rounded window frame in `.vr-mode` for SteamVR overlays, with desktop-only chrome hidden.

## References and rejected defaults

The primary anchor is the existing EclipticaHUD GDI layout (`src/hud/render/`). Every card order, metric slot, and compact hierarchy carries over directly. Secondary references are compact combat parsers (ACT, FFLogs) for scannable tabular rows and aligned damage bars, and Linear dark surfaces for flat elevation, quiet 1px hairlines, and single-accent controls.

Avoid these defaults on all screens:

- `backdrop-filter` glass blur (Pageframe blurs only its own DOM, not the desktop or game behind it).
- Neon glows, drop shadows on static cards, or multi-hue gradients.
- Pill badges on every stat, emoji icons, card-in-card nesting, or decorative headers.
- Unnecessary layout churn or per-screen isolated stylesheets that bypass shared tokens.

## Design tokens

All three screens load one shared token stylesheet. Screen CSS reads colors, radii, spacing, and control heights from those custom properties rather than hardcoding values.

### Color roles

Values match `src/hud/render/theme.rs`, plus derived hairline, graph well, hover, and tint tokens.

| Token | Value | Role |
| --- | --- | --- |
| `--bg` | `#14141c` | Window canvas and active-button ink |
| `--card` | `#1d1d29` | Primary card surface and bar track |
| `--card-hi` | `#2a2a3c` | Highlighted row, tooltip fill, fight divider |
| `--text` | `#e9e9f2` | Primary text and live values |
| `--dim` | `#9494ac` | Secondary labels, timestamps, muted metadata |
| `--accent` | `#8a6cff` | Primary accent, dealt DPS, active tabs/toggles |
| `--danger` | `#ff5c7c` | Damage taken, deaths, critical warnings |
| `--amber` | `#ffc857` | Max hit, downed/revive state, connecting status |
| `--good` | `#57d99a` | Connected state, synced status, positive splits |
| `--edge` | `#74748f` | Resting control border and scrollbar thumb base |
| `--hover` | `#3a3a52` | Hovered control background |
| `--ink-off` | `#55556b` | Disabled control icon and label ink |
| `--hairline` | `rgba(255, 255, 255, 0.06)` | 1px card and panel border |
| `--graph-well` | `#181822` | Inset 77-bar histogram well (`mix(--card, --bg, 55%)`) |
| `--accent-hover` | `#9d85fc` | Active control hover (`mix(--accent, --text, 20%)`) |
| `--accent-tint` | `rgba(138, 108, 255, 0.18)` | Local-player highlight and subtle active fill |
| `--danger-tint` | `rgba(255, 92, 124, 0.18)` | Subtle taken-damage gradient base |
| `--good-tint` | `rgba(87, 217, 154, 0.18)` | Subtle positive-state fill |
| `--shadow-float` | `0 8px 24px rgba(8, 8, 14, 0.55)` | Floating tooltips, settings overlay, token warning |

### Typography

Font stack: `'Segoe UI', system-ui, sans-serif`. Keep `font-variant-numeric: tabular-nums` on all numeric outputs, timers, counts, and columns.

| Role | Size | Weight | Usage |
| --- | --- | --- | --- |
| Tiny | `11px` | `400` | Timestamps, tooltips, footer status, secondary metadata |
| Label | `11px` | `600` | Section headers, button text, column headers, tabs |
| Body | `13px` | `400` | Attack names, player rows, settings labels, log text |
| Boss | `16px` | `600` | Active boss/target heading, prompt titles |
| Hero | `26px` | `700` | Primary DPS and DTPS figures (`22px` in narrow Main mode) |

### Spacing, radii, and controls

| Scale | Steps | Usage |
| --- | --- | --- |
| Spacing (4px grid) | `4 / 8 / 12 / 16px` | `4px` tight icon/bar gaps, `8px` card and control gaps, `12px` card padding, `16px` wide outer padding. Default desktop outer gutter stays `14px` to match GDI, tightening to `10px` at narrow widths. |
| Radii | `4 / 6 / 8 / 10 / 12px` | `4px` graph wells and bars, `6px` buttons/tabs/tooltips, `8px` music strip and highlighted rows, `10px` cards, `12px` outer `.vr-mode` frame. |
| Control heights | `20 / 24 / 32 / 36px` | `20px` pager/mode/copy/stages buttons, `24px` titlebar buttons, filter tabs, and settings controls, `32px` music strip and footer, `36px` titlebar hit row and prompt action buttons. |

## Components and icons

All 15 `Segoe MDL2 Assets` glyphs in `theme.rs` (close, mute, volume, party, previous, next, log, pin, unpin, settings, minus, plus, table/splits, music note, music skip) map to 14px inline SVGs (`viewBox="0 0 16 16"`, `1.5px` stroke, `stroke-linecap="round"`, `currentColor`). Every icon-only button carries a tooltip and `aria-label`.

Controls follow five visual states matching the existing renderer: transparent fill with `1px solid var(--edge)` and `--text` ink at rest; `--hover` fill with `--edge` border on hover; `--accent` fill with `--bg` ink when active (`--accent-hover` on hover); and `--ink-off` with no border when disabled.

Progress bars, party bars, top-attack bars, and the 77-bar DPS/taken histograms use subtle single-hue gradients (`--accent`, `--danger`, or `--good` fading into a softer body tone) with a 1px top cap on histogram columns. Interactive controls are pointer-driven on desktop with hover and active states, and pressing `Esc` closes the focused HUD window. Desktop windows carry a quiet `1px solid var(--hairline)` outer border and a subtle bottom-right resize grip; `.vr-mode` hides the resize grip and uses a `12px` rounded `rgba(255, 255, 255, 0.08)` frame border over a transparent canvas.

## Screens and responsive resize rules

Each window resizes between its minimum and maximum bounds without clipping labels, overlapping controls, or triggering horizontal scrollbars.

### 1. Main HUD

Bounds: `360x640` default (`360x680` with Music Strip); `300x480` min; `760x1080` max.

At the default `360px` width, sections stack vertically in the existing GDI order:
1. Titlebar (title, Party, Settings, Pin, Log, Close).
2. Status line and stage/boss progress bar.
3. Run pager (previous/next run and fight selectors).
4. Boss/Target card (target name, mute button, stage/splits button).
5. Dealt card (hero DPS, 77-bar DPS histogram, Strike breakdown line).
6. Taken card (DTPS/taken hero row, 77-bar Taken histogram, Last Hit, 3-column stats, Top Attacks list).
7. Optional Music Strip (track name, mute, skip).
8. Footer (Discord and VR status indicators, version/update trigger).

Splits replaces the Dealt/Taken body area and scrolls vertically via the mouse wheel when a run has more stages than fit the viewport. Settings overlays the body above the footer (and above the Music Strip when active) with `--shadow-float`, compacting at short heights (`<= 580px`) so all 13 rows fit without clipping. Update/Usage prompts and the token warning banner appear over the body on desktop only.

- Narrow (`300-340px`): outer gutter and card padding tighten to `10px`; hero numbers step down from `26px` to `22px`; large counts fall back to compact notation (`1.2M`); the boss history strip fits available card width; Splits columns tighten with compact numbers; the ready or failed update link shortens to `update` or `retry` so footer status labels stay single-line without wrapping or clipping.
- Short (`<= 580px` height): titlebar, footer, card padding, histograms, attack rows, and Settings controls tighten vertically, and Top Attacks adapts down to 1 row so every metric slot fits cleanly down to `300x480` (`300x520` with Music Strip).
- Wide (`>= 540px`): Dealt and Taken cards sit side-by-side in a balanced 2-column grid beneath the Boss card (`1fr 1fr`, equal card heights), with the Dealt histogram filling the stretched card; the Splits table expands stage names and columns; the Settings card centers with `max-width: 460px`.
- Taller viewports: histograms, Top Attacks, and Splits grow vertically to fill available height without dead space, while Music Strip and Footer stay pinned to the bottom.

### 2. Party (Shared Damage)

Bounds: `360x420` default; `280x300` min; `720x960` max.

Layout: Titlebar (`SHARED DAMAGE`, Share toggle, Close), Summary card (fight title, status, local player rank/gap), Leaderboard card (rank, player name, damage bar, dealt, taken), and Footer (Boss/Total switch, pagination, Copy button).

- Adaptive height: Leaderboard adapts its visible row count to the viewport height (from 4 up to 32 rows, 5 at `300px` and 10 at `420px`) without hidden clipped rows, pinning the local player into the last visible slot whenever they rank below the cutoff.
- Wider viewports: extra width expands the player name and damage bar columns while rank, dealt, and taken stay compact and tabular.
- Narrow (`280-340px`): outer and card padding tighten to `10px`, bars narrow so rank, name, dealt, and taken stay readable (ellipsizing only long player names with a full-row tooltip), and footer controls compact (`auto 1fr auto`) so the mode switch, pager, and Copy button stay on one line.

### 3. Event Log

Bounds: `420x560` default; `320x320` min; `960x1080` max.

Layout: Titlebar (`EVENT LOG`, event count, `All` / `Damage` / `Targets` filter tabs, Close), full-height event timeline scrolled via the mouse wheel or scrollbar thumb, and a thin `6px` custom scrollbar. Press `Esc` to close the window.

- Narrow (`320-360px`): filter tabs tighten horizontal padding and gap to stay on one line; attacker and attack/boss names ellipsize before colliding with timestamps or damage tags.
- Wide viewports: timestamp and damage/tag columns keep fixed widths while attacker and attack/boss names expand to use the extra room.

### 4. VR mode (`.vr-mode`)

VR mode applies to Main and Party textures rendered for SteamVR wrist overlays. The outer canvas stays transparent with `border-radius: 12px` on the root frame for per-pixel alpha corners. Desktop-only controls, close buttons, hover tooltips, update prompts, usage prompts, and interactive desktop footer links are hidden. Both panels render at fixed VR logical sizes (`360x640`, `360x680` with music strip, `360x420` for Party) or scale the user's resized aspect ratio within sensible VR bounds so text stays sharp in-headset.

## Copy, states, and verification

- Leaderboard: while it is on and the VRChat name is known, the setting tooltip reads `On the leaderboard as <name>`; the row itself keeps its height.
- Discord status art: boss, class and map images come from the wiki art list at `ecliptica.whyknot.dev/wiki-data/art.tsv`, checked in the background every 6 hours (every 15 minutes after a failed fetch) and cached on disk, with a built-in list for first runs and the older Discord asset keys as the last fallback.
- Styling: static styles live as classes in `HUD_CSS`; inline `style` stays only for values computed per frame (bar widths, tints, animated colors).
- Keep UI labels short and literal (1 to 4 words) and start action buttons with verbs (`Copy`, `Clear`, `Update now`).
- Render empty, connecting, retrying, full, taken, and error states in place (such as "Nothing logged yet" or "Can't reach the server"). Omit drill-downs or chrome when there is no backing data.
- Keep all tracked files free of em dashes and en dashes (`style_check.py`).
- Verify every screen and overlay state (Main default, Splits, Settings, Party, Log, `.vr-mode`) at min, default, and wide/tall sizes via headless Pageframe DOM layout checks with zero clipped text, zero overlaps, and consistent control heights.
