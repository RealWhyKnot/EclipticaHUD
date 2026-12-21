pub(crate) const HUD_CSS: &str = r"
:root {
    color-scheme: dark;
    --bg: #14141c;
    --card: #1d1d29;
    --card-hi: #2a2a3c;
    --text: #e9e9f2;
    --dim: #9494ac;
    --accent: #8a6cff;
    --danger: #ff5c7c;
    --amber: #ffc857;
    --good: #57d99a;
    --edge: #74748f;
    --hover: #3a3a52;
    --ink-off: #55556b;
    --hairline: rgba(255, 255, 255, 0.06);
    --graph-well: #181822;
    --accent-hover: #9d85fc;
    --accent-tint: rgba(138, 108, 255, 0.18);
    --danger-tint: rgba(255, 92, 124, 0.18);
    --good-tint: rgba(87, 217, 154, 0.18);
    --amber-tint: rgba(255, 200, 87, 0.18);
    --shadow-float: 0 8px 24px rgba(8, 8, 14, 0.55);
    --gutter: 14px;
    --card-pad-y: 10px;
    --card-pad-x: 12px;
    --radius-xs: 4px;
    --radius-sm: 6px;
    --radius-md: 8px;
    --radius-lg: 10px;
    --radius-vr: 12px;
    --hero-size: 26px;
}

*, *::before, *::after { box-sizing: border-box; margin: 0; padding: 0; }
html { width: 100%; height: 100%; overflow: hidden; background: transparent; }
body { width: 100%; height: 100%; overflow: hidden; background: var(--bg); color: var(--text); font-family: 'Segoe UI', system-ui, sans-serif; font-size: 13px; line-height: 1.3; user-select: none; }
body.vr-mode { background: transparent; }
#hud-root { width: 100%; height: 100%; position: relative; overflow: hidden; }
#hud-tip { position: fixed; inset: 0; pointer-events: none; z-index: 100; }
.vr-mode .desktop-only { display: none !important; }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }

@media (prefers-reduced-motion: reduce) {
    *, *::before, *::after { transition: none !important; animation: none !important; }
}

.num { font-variant-numeric: tabular-nums; }
.t-tiny { font-size: 11px; font-weight: 400; }
.t-label { font-size: 11px; font-weight: 600; letter-spacing: 0.02em; }
.t-body { font-size: 13px; font-weight: 400; }
.t-boss { font-size: 16px; font-weight: 600; }
.t-hero { font-size: var(--hero-size); font-weight: 700; line-height: 1.1; font-variant-numeric: tabular-nums; }

.ink-text { color: var(--text); }
.ink-dim { color: var(--dim); }
.ink-accent { color: var(--accent); }
.ink-danger { color: var(--danger); }
.ink-amber { color: var(--amber); }
.ink-good { color: var(--good); }
.ink-off { color: var(--ink-off); }
.ellipsis { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.ws-pre { white-space: pre; }
.no-shrink { flex-shrink: 0; }
.t-right { text-align: right; }

.hud-shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 0 var(--gutter);
    background: var(--bg);
    border: 1px solid var(--hairline);
    overflow: hidden;
}
body.vr-mode .hud-shell { border-radius: var(--radius-vr); border: 1px solid rgba(255, 255, 255, 0.08); }
.hud-body { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 8px; padding-top: 2px; overflow: hidden; }

.resize-grip { position: absolute; right: 3px; bottom: 3px; width: 10px; height: 10px; color: var(--edge); pointer-events: none; opacity: 0.35; }
.resize-grip svg { display: block; width: 10px; height: 10px; }

.btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-sm);
    font-size: 11px;
    font-weight: 600;
    line-height: 1;
    white-space: nowrap;
    flex-shrink: 0;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text);
}
.btn svg { display: block; width: 14px; height: 14px; }
.btn-icon { width: 24px; height: 24px; padding: 0; }
.btn-sm { height: 20px; padding: 0 6px; }
.btn-md { height: 24px; padding: 0 10px; }
.btn-square { width: 26px; padding: 0; }
.btn-square-sm { width: 24px; padding: 0; }
.btn-lg { height: 36px; padding: 0 16px; border-radius: var(--radius-md); font-size: 13px; font-weight: 600; }

.ctrl-off { color: var(--ink-off); background: transparent; border-color: transparent; }
.ctrl-rest { color: var(--text); background: transparent; border-color: var(--edge); }
.ctrl-hover { color: var(--text); background: var(--hover); border-color: var(--edge); }
.ctrl-pressed { color: var(--bg); background: var(--accent); border-color: var(--accent); }
.ctrl-on { color: var(--bg); background: var(--accent); border-color: var(--accent); }
.ctrl-on-hover { color: var(--bg); background: var(--accent-hover); border-color: var(--accent-hover); }
.ctrl-danger { color: var(--danger); background: transparent; border-color: rgba(255, 92, 124, 0.6); }
.ctrl-danger.ctrl-hover { background: var(--danger-tint); border-color: var(--danger); }
.ctrl-danger-armed { color: var(--bg); background: var(--danger); border-color: var(--danger); }
.ctrl-danger-armed.ctrl-hover { background: #ff7a95; border-color: #ff7a95; }
.ctrl-good { color: var(--good); background: var(--good-tint); border-color: var(--good); }
.ctrl-good-hover { color: var(--good); background: rgba(87, 217, 154, 0.28); border-color: var(--good); }
.ctrl-choice-good { color: var(--text); background: rgba(87, 217, 154, 0.25); border-color: rgba(87, 217, 154, 0.45); }
.ctrl-choice-good.ctrl-hover { background: rgba(87, 217, 154, 0.40); border-color: var(--good); }
.ctrl-choice-good.ctrl-pressed { background: rgba(87, 217, 154, 0.55); border-color: var(--good); }

.titlebar { height: 36px; flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.titlebar-title { font-size: 11px; font-weight: 600; color: var(--accent); letter-spacing: 0.04em; white-space: nowrap; }
.titlebar-actions { display: flex; align-items: center; gap: 6px; flex-shrink: 0; }

.status-block { display: flex; flex-direction: column; gap: 4px; flex-shrink: 0; }
.status-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 18px; }
.status-main { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.status-meta { display: flex; align-items: center; gap: 10px; font-size: 11px; flex-shrink: 0; white-space: nowrap; font-variant-numeric: tabular-nums; }
.progress-track { width: 100%; height: 4px; border-radius: 2px; background: var(--card); overflow: hidden; }
.progress-fill { height: 100%; border-radius: 2px; background: linear-gradient(90deg, rgba(87, 217, 154, 0.65), var(--good)); }

.run-pager { display: flex; align-items: center; justify-content: space-between; gap: 6px; height: 24px; flex-shrink: 0; }
.run-pager-label { flex: 1; min-width: 0; text-align: center; font-size: 11px; font-weight: 600; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-variant-numeric: tabular-nums; }

.card { background: var(--card); border: 1px solid var(--hairline); border-radius: var(--radius-lg); padding: var(--card-pad-y) var(--card-pad-x); display: flex; flex-direction: column; }
.boss-card { gap: 4px; flex-shrink: 0; min-height: 92px; }
.boss-card.tone-stage { background: linear-gradient(180deg, rgba(138, 108, 255, 0.10), rgba(29, 29, 41, 0) 60%), var(--card); }
.boss-card.tone-boss { background: linear-gradient(180deg, rgba(255, 92, 124, 0.10), rgba(29, 29, 41, 0) 60%), var(--card); }
.boss-card.tone-aggro { background: linear-gradient(180deg, rgba(255, 92, 124, 0.22), rgba(255, 92, 124, 0.08)), var(--card); border-color: rgba(255, 92, 124, 0.35); }

.boss-head { display: flex; align-items: center; justify-content: space-between; gap: 6px; min-height: 20px; }
.boss-head-left { display: flex; align-items: center; gap: 8px; min-width: 0; flex: 1; }
.boss-pill { display: inline-flex; align-items: center; justify-content: center; height: 18px; padding: 0 6px; border-radius: var(--radius-xs); font-size: 11px; font-weight: 600; color: var(--text); flex-shrink: 0; }
.boss-pill.pill-stage { background: rgba(138, 108, 255, 0.72); }
.boss-pill.pill-boss { background: rgba(255, 92, 124, 0.72); }
.boss-pill.pill-dim { background: transparent; color: var(--dim); padding: 0; }
.boss-name { font-size: 16px; font-weight: 600; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }

.fight-pager { display: flex; align-items: center; gap: 4px; flex-shrink: 0; }
.fight-pager-index { min-width: 34px; text-align: center; font-size: 11px; color: var(--dim); font-variant-numeric: tabular-nums; }
.boss-actions { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
.boss-sub-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 20px; }
.boss-target-row { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; min-height: 30px; }
.boss-target-name { font-size: var(--hero-size); font-weight: 700; line-height: 1.1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.boss-result-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 22px; }
.boss-clearing-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 24px; }

.boss-strip { display: flex; align-items: center; gap: 4px; margin-top: 2px; }
.strip-pill { flex: 1; max-width: 40px; min-width: 24px; height: 16px; border-radius: var(--radius-xs); display: flex; align-items: center; justify-content: center; font-size: 11px; font-variant-numeric: tabular-nums; color: var(--dim); }
.strip-pill.stage { background: rgba(138, 108, 255, 0.22); }
.strip-pill.stage.active { background: rgba(138, 108, 255, 0.75); color: var(--text); }
.strip-pill.boss { background: rgba(255, 92, 124, 0.22); }
.strip-pill.boss.active { background: rgba(255, 92, 124, 0.75); color: var(--text); }

.metrics-grid { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr; grid-template-rows: auto 1fr; gap: 8px; }
.dealt-card { gap: 6px; position: relative; }
.taken-card { flex: 1; min-height: 0; gap: 6px; }
.card-head-row { display: flex; align-items: flex-start; justify-content: space-between; gap: 6px; }

.stat-row { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; flex: 1; min-width: 0; }
.stat-cell { display: flex; flex-direction: column; min-width: 0; }
.stat-label { font-size: 11px; font-weight: 600; color: var(--dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.stat-val { font-size: 16px; font-weight: 600; line-height: 1.25; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-variant-numeric: tabular-nums; }
.stat-val-hero { font-size: var(--hero-size); font-weight: 700; line-height: 1.1; font-variant-numeric: tabular-nums; }
.stat-val-sm { font-size: 13px; font-weight: 400; color: var(--text); line-height: 1.3; font-variant-numeric: tabular-nums; }

.graph-well {
    position: relative;
    width: 100%;
    height: 44px;
    min-height: 40px;
    flex-shrink: 0;
    background: var(--graph-well);
    border-radius: var(--radius-xs);
    padding: 2px;
    display: flex;
    align-items: flex-end;
    gap: 1px;
    overflow: hidden;
}
.graph-well-grow { flex: 1; min-height: 40px; max-height: 120px; }
.graph-empty { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; font-size: 11px; color: var(--dim); }
.graph-col { flex: 1; height: 100%; display: flex; align-items: flex-end; min-width: 1px; }
.graph-bar { width: 100%; min-height: 1px; border-radius: 1px 1px 0 0; }
.graph-bar.tone-amber { background: linear-gradient(180deg, rgba(255, 200, 87, 0.72), rgba(255, 200, 87, 0.25)); border-top: 1px solid var(--amber); }
.graph-bar.tone-accent { background: linear-gradient(180deg, rgba(138, 108, 255, 0.72), rgba(138, 108, 255, 0.25)); border-top: 1px solid var(--accent); }
.graph-bar.tone-danger { background: linear-gradient(180deg, rgba(255, 92, 124, 0.72), rgba(255, 92, 124, 0.25)); border-top: 1px solid var(--danger); }
.graph-phase { position: absolute; top: 2px; bottom: 2px; width: 1px; background: rgba(148, 148, 172, 0.6); pointer-events: none; }

.strike-row { display: flex; flex-direction: column; gap: 4px; }
.strike-text { font-size: 13px; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-variant-numeric: tabular-nums; }
.strike-bar { width: 100%; height: 3px; border-radius: 2px; background: rgba(138, 108, 255, 0.55); overflow: hidden; }
.strike-bar-fill { height: 100%; border-radius: 2px; background: var(--amber); }

.last-hit-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 18px; }
.attack-section { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 4px; }
.attack-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.attack-list { display: flex; flex-direction: column; gap: 2px; flex: 1; min-height: 0; }
.attack-row { display: flex; align-items: center; gap: 8px; height: 22px; }
.attack-name { flex: 1; min-width: 0; font-size: 13px; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.attack-hits { font-size: 11px; color: var(--dim); flex-shrink: 0; font-variant-numeric: tabular-nums; }
.attack-bar { width: 64px; height: 4px; border-radius: 2px; background: var(--bg); overflow: hidden; flex-shrink: 0; }
.attack-bar-fill { height: 100%; border-radius: 2px; background: linear-gradient(90deg, rgba(255, 92, 124, 0.55), var(--danger)); }
.attack-dmg { width: 64px; text-align: right; font-size: 13px; color: var(--text); flex-shrink: 0; font-variant-numeric: tabular-nums; }

.splits-card { flex: 1; min-height: 0; gap: 6px; overflow: hidden; }
.splits-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-shrink: 0; }
.splits-table { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 1px; overflow: hidden; }
.splits-cols { display: grid; grid-template-columns: minmax(0, 1fr) 44px 56px 50px 48px; gap: 4px; align-items: center; padding: 0 6px; }
.splits-row { height: 22px; border-radius: 5px; font-size: 13px; font-variant-numeric: tabular-nums; flex-shrink: 0; }
.splits-row.alt { background: rgba(42, 42, 60, 0.5); }
.splits-row.current { background: var(--accent-tint); }
.splits-cols .col-num { text-align: right; font-variant-numeric: tabular-nums; }
.splits-note { text-align: center; flex-shrink: 0; }
.splits-total { border-top: 1px solid var(--edge); margin-top: 4px; padding-top: 4px; height: 26px; font-size: 13px; font-variant-numeric: tabular-nums; flex-shrink: 0; }

.settings-overlay {
    position: absolute;
    inset: 36px 0 32px 0;
    padding: 8px var(--gutter);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    overflow: hidden;
    z-index: 20;
}
.settings-overlay.has-music, .hud-shell.has-music .settings-overlay { bottom: 72px; }
.settings-card {
    width: 100%;
    max-width: 460px;
    background: var(--card-hi);
    border: 1px solid var(--hairline);
    border-radius: var(--radius-lg);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: var(--shadow-float);
}
.setting-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 24px; }
.setting-label { font-size: 11px; font-weight: 600; color: var(--dim); white-space: nowrap; }
.setting-controls { display: flex; align-items: center; gap: 6px; flex-shrink: 0; }
.setting-value { min-width: 64px; text-align: center; font-size: 16px; font-weight: 600; color: var(--text); font-variant-numeric: tabular-nums; }
.slider-wrap { display: flex; align-items: center; gap: 10px; }
.slider-track { position: relative; width: 82px; height: 6px; border-radius: 3px; background: var(--card); }
.slider-fill { height: 100%; border-radius: 3px; background: var(--accent); }
.slider-knob { position: absolute; top: 50%; width: 14px; height: 14px; border-radius: 50%; background: var(--text); transform: translate(-50%, -50%); }
.slider-knob.active { width: 16px; height: 16px; }

.prompt-overlay {
    position: absolute;
    inset: 36px 0 32px 0;
    background: var(--bg);
    padding: 16px var(--gutter);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 30;
}
.prompt-overlay.has-music, .hud-shell.has-music .prompt-overlay { bottom: 72px; }
.prompt-card { width: 100%; max-width: 340px; display: flex; flex-direction: column; align-items: center; text-align: center; gap: 10px; }
.prompt-actions { display: flex; align-items: center; justify-content: center; gap: 8px; width: 100%; margin-top: 6px; }

.token-banner {
    position: absolute;
    left: var(--gutter);
    right: var(--gutter);
    top: 96px;
    padding: 14px 12px;
    border-radius: var(--radius-lg);
    border: 3px solid var(--amber);
    background: rgba(58, 44, 24, 0.96);
    box-shadow: var(--shadow-float);
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 6px;
    z-index: 40;
}

.music-strip {
    height: 32px;
    flex-shrink: 0;
    margin-top: 8px;
    padding: 0 10px 0 12px;
    border-radius: var(--radius-md);
    background: var(--card);
    border: 1px solid var(--hairline);
    display: flex;
    align-items: center;
    gap: 8px;
}
.music-track-info { display: flex; align-items: center; gap: 6px; flex: 1; min-width: 0; height: 100%; }
.music-track { flex: 1; min-width: 0; font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.music-origin {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 16px;
    padding: 0 5px;
    border-radius: var(--radius-xs);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.04em;
    flex-shrink: 0;
    white-space: nowrap;
}
.music-origin-ost {
    color: var(--dim);
    background: rgba(148, 148, 172, 0.10);
    border: 1px solid rgba(148, 148, 172, 0.22);
}
.music-origin-added {
    color: var(--amber);
    background: rgba(255, 200, 87, 0.12);
    border: 1px solid rgba(255, 200, 87, 0.32);
}
.music-origin.is-loading { opacity: 0.65; }

.footer { height: 32px; flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; gap: 8px; font-size: 11px; color: var(--dim); }
.footer-dots { display: flex; align-items: center; gap: 12px; min-width: 0; overflow: hidden; }
.status-pill { display: inline-flex; align-items: center; gap: 5px; white-space: nowrap; }
.dot { width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; }
.dot-good { background: var(--good); }
.dot-amber { background: var(--amber); }
.dot-danger { background: var(--danger); }
.dot-dim { background: var(--dim); }
.dot-accent { background: var(--accent); }
.footer-link { text-decoration: underline; text-underline-offset: 2px; white-space: nowrap; flex-shrink: 0; font-variant-numeric: tabular-nums; }

.party-summary { gap: 2px; flex-shrink: 0; }
.card.party-summary { padding: 6px var(--card-pad-x); }
.party-toggle-btn { min-width: 56px; }
.party-summary-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 18px; }
.party-rank-row { display: flex; align-items: center; gap: 10px; min-height: 34px; }
.party-rank-detail { display: flex; flex-direction: column; min-width: 0; flex: 1; }
.party-rank-text { display: flex; flex-direction: column; justify-content: center; min-height: 34px; }
.party-board { flex: 1; min-height: 0; gap: 2px; overflow: hidden; }
.card.party-board { padding: 6px; }
.party-section-label { padding: 0 6px; }
.party-empty { flex: 1; display: flex; align-items: center; justify-content: center; text-align: center; padding: 0 12px; }
.party-board-title { grid-column: 1 / 4; display: flex; align-items: center; gap: 8px; min-width: 0; }
.party-board-head { display: grid; grid-template-columns: 22px minmax(0, 1fr) 44px 64px 52px; gap: 6px; align-items: center; padding: 0 6px; min-height: 18px; flex-shrink: 0; }
.party-rows { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 1px; overflow: hidden; }
.party-row { display: grid; grid-template-columns: 22px minmax(0, 1fr) 44px 64px 52px; gap: 6px; align-items: center; height: 22px; padding: 0 6px; border-radius: 5px; font-size: 13px; flex-shrink: 0; font-variant-numeric: tabular-nums; }
.party-row.is-me { background: var(--card-hi); }
.party-row.is-down { background: rgba(255, 200, 87, 0.16); }
.party-row.is-out { background: rgba(255, 92, 124, 0.18); }
.party-name { flex: 1; }
.party-name-cell { display: flex; align-items: center; gap: 5px; min-width: 0; }
.party-bar-track { width: 100%; height: 4px; border-radius: 2px; background: var(--bg); overflow: hidden; }
.party-bar-fill { height: 100%; border-radius: 2px; background: linear-gradient(90deg, rgba(116, 116, 143, 0.6), var(--edge)); }
.party-bar-fill.is-me { background: linear-gradient(90deg, rgba(138, 108, 255, 0.65), var(--accent)); }
.party-badge { display: inline-flex; align-items: center; justify-content: center; height: 15px; padding: 0 4px; border-radius: 3px; font-size: 10px; font-weight: 600; flex-shrink: 0; }
.party-badge.badge-out { color: var(--text); }
.party-badge.badge-down { border: 1px solid var(--amber); color: var(--amber); }
.party-badge.badge-dim { color: var(--dim); }
.party-off { display: flex; flex-direction: column; gap: 10px; padding: 4px 6px 0 6px; font-size: 13px; color: var(--dim); line-height: 1.45; }
.party-footer-start { justify-self: start; }
.party-footer-end { justify-self: end; }
.party-footer { height: 34px; flex-shrink: 0; display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: 8px; }
.party-mode-switch { display: inline-flex; height: 20px; border-radius: var(--radius-sm); border: 1px solid var(--edge); overflow: hidden; flex-shrink: 0; }
.party-mode-opt { width: 42px; height: 100%; display: flex; align-items: center; justify-content: center; font-size: 11px; color: var(--dim); }
.party-mode-opt.active { background: var(--accent); color: var(--bg); font-weight: 600; }
.party-mode-switch.is-hover { background: var(--hover); }
.party-mode-opt.is-lit { color: var(--text); }
.party-mode-opt.active.is-hover { background: var(--accent-hover); }
.party-pager { justify-self: center; display: flex; align-items: center; gap: 4px; }
.party-pager-btn { width: 26px; padding: 0; }
.party-page-label { min-width: 48px; text-align: center; }
.party-copy-btn { min-width: 54px; }

.log-titlebar { height: 36px; flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.log-title-group { display: flex; align-items: center; gap: 8px; min-width: 0; }
.log-tabs { display: flex; align-items: center; gap: 4px; flex-shrink: 0; }
.log-main { flex: 1; min-height: 0; display: flex; gap: 6px; padding-bottom: 10px; }
.log-viewport { flex: 1; min-width: 0; height: 100%; position: relative; overflow: hidden; }
.log-rows { position: relative; width: 100%; display: flex; flex-direction: column; }
.log-row { display: flex; align-items: center; gap: 8px; height: 24px; flex-shrink: 0; font-size: 13px; font-variant-numeric: tabular-nums; }
.log-mark { width: 3px; height: 14px; border-radius: 1px; flex-shrink: 0; }
.log-time { width: 58px; font-size: 11px; color: var(--dim); flex-shrink: 0; font-variant-numeric: tabular-nums; }
.log-tag { width: 44px; text-align: right; flex-shrink: 0; font-variant-numeric: tabular-nums; }
.log-who { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.log-what { flex: 1; min-width: 0; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.log-fight-sep { display: flex; align-items: center; gap: 8px; height: 24px; flex-shrink: 0; }
.log-fight-sep-label { font-size: 11px; font-weight: 600; color: var(--dim); white-space: nowrap; font-variant-numeric: tabular-nums; }
.log-fight-sep-line { flex: 1; height: 1px; background: var(--card-hi); }
.log-scrollbar { width: 6px; height: 100%; border-radius: 3px; background: var(--card); position: relative; flex-shrink: 0; }
.log-thumb { position: absolute; left: 0; width: 6px; border-radius: 3px; background: var(--edge); }
.log-thumb.active { background: var(--accent); }

.tooltip {
    position: fixed;
    z-index: 100;
    padding: 5px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--accent);
    background: var(--card-hi);
    color: var(--text);
    font-size: 11px;
    line-height: 1.45;
    box-shadow: var(--shadow-float);
    pointer-events: none;
    text-align: center;
    white-space: pre-wrap;
    overflow-wrap: break-word;
}
.tooltip.left { text-align: left; }

@media (max-width: 340px) {
    :root { --gutter: 10px; --card-pad-y: 8px; --card-pad-x: 10px; --hero-size: 22px; }
    .footer { gap: 6px; font-size: 10px; }
    .footer-dots { gap: 6px; }
    .status-pill { gap: 4px; }
    .splits-cols { grid-template-columns: minmax(0, 1fr) 36px 46px 42px 42px; gap: 3px; padding: 0 4px; font-size: 11px; }
    .party-board-head, .party-row { grid-template-columns: 18px minmax(0, 1fr) 30px 56px 46px; gap: 4px; }
    .party-footer { grid-template-columns: auto 1fr auto; gap: 4px; }
    .party-mode-opt { width: 34px; }
    .party-footer .btn-sm { padding: 0 4px; }
    .party-pager { gap: 3px; }
    .party-footer .party-pager-btn { width: 22px; padding: 0; }
    .party-page-label { min-width: 34px; }
    .party-copy-btn { min-width: 44px; }
    .log-tabs { gap: 2px; }
    .log-tabs .btn-md { padding: 0 6px; }
}

@media (max-height: 580px) {
    .titlebar { height: 32px; }
    .footer { height: 28px; }
    .hud-body { gap: 4px; }
    .status-block { gap: 2px; }
    .run-pager { height: 20px; }
    .run-pager .btn-icon { width: 20px; height: 20px; }
    .card { padding: 6px 10px; }
    .boss-card { min-height: 70px; gap: 2px; }
    .boss-sub-row { min-height: 18px; }
    .boss-target-row { min-height: 22px; }
    .boss-target-name { font-size: 20px; }
    .boss-result-row { min-height: 18px; }
    .boss-strip { margin-top: 1px; }
    .strip-pill { height: 14px; }
    .metrics-grid { gap: 4px; }
    .dealt-card, .taken-card { gap: 3px; }
    .stat-label { line-height: 1.15; }
    .stat-val { font-size: 14px; line-height: 1.15; }
    .stat-val-hero { font-size: 20px; }
    .stat-val-sm { font-size: 12px; line-height: 1.15; }
    .graph-well { height: 26px; min-height: 24px; }
    .strike-row { gap: 2px; }
    .strike-text { font-size: 12px; line-height: 1.15; }
    .last-hit-row { min-height: 16px; }
    .attack-section { gap: 2px; }
    .attack-row { height: 18px; }
    .settings-overlay { top: 32px; bottom: 28px; padding: 4px var(--gutter); }
    .settings-overlay.has-music, .hud-shell.has-music .settings-overlay { bottom: 68px; }
    .prompt-overlay { top: 32px; bottom: 28px; padding: 8px var(--gutter); }
    .prompt-overlay.has-music, .hud-shell.has-music .prompt-overlay { bottom: 68px; }
    .prompt-card { gap: 6px; }
    .settings-card { gap: 3px; padding: 6px 10px; }
    .setting-row { min-height: 20px; }
    .settings-card .btn-md { height: 20px; }
    .settings-card .btn-icon { width: 22px; height: 20px; }
    .setting-value { font-size: 13px; }
    .settings-card .t-boss { font-size: 13px; }
}

@media (min-width: 540px) {
    .metrics-grid { grid-template-columns: 1fr 1fr; grid-template-rows: 1fr; align-items: stretch; }
    .dealt-card, .taken-card { height: 100%; }
    .dealt-card .graph-well-grow { max-height: none; }
    .splits-cols { grid-template-columns: minmax(0, 1.6fr) 56px 74px 66px 64px; }
    .party-board-head, .party-row { grid-template-columns: 24px minmax(0, 1.5fr) minmax(44px, 1fr) 74px 64px; }
}
";
