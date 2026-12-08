"""
Minimalist Focus Progress Analytics Screen for Brain Workshop (Phase 3).

Replaces the legacy Graph screen with a responsive, interactive pure-Pyglet
analytics dashboard supporting:
- Daily Trend (Average + Max lines) AND Session-by-Session view (works even on Day 1!)
- Clickable Mode switcher (N), Metric style selector (M), and Time Range filter (7D/30D/90D/All)
- KPI summary strip (Peak N-Back, Avg N-Back, Avg Accuracy, Total Sessions & Days)
- Interactive mouse hover crosshair + floating tooltip on chart data points
- Recent 50-session per-modality accuracy breakdown bars
- Light & Dark theme parity + automatic window resize/maximize reflow
"""

from datetime import date, timedelta
import math
import os

import pyglet
from pyglet import shapes
from pyglet.graphics import Group
from pyglet.window import key, mouse

from ui_theme import UIBuilder, clamp, get_palette, pt_in, truncate, ui_scale_for


METRIC_STYLES = [
    ('weighted', 'Weighted N', 'N + (score - flb)/(adv - flb)'),
    ('n', 'N-Back Level', 'Raw N-Back level'),
    ('pct', 'Accuracy %', 'Session accuracy percentage'),
    ('n_pct', 'N.Accuracy', 'N + score/100'),
    ('n_2pct', 'N + 2*Score - 1', 'N - 1 + 2*(score/100)'),
]

TIME_RANGES = [
    ('7d', '7D', 7),
    ('30d', '30D', 30),
    ('90d', '90D', 90),
    ('all', 'All', None),
]

MODALITY_LABELS = {
    'position1': 'Position',
    'position2': 'Position 2',
    'position3': 'Position 3',
    'position4': 'Position 4',
    'audio': 'Audio 1',
    'audio2': 'Audio 2',
    'color': 'Color',
    'image': 'Image',
    'vis1': 'Visual 1',
    'vis2': 'Visual 2',
    'vis3': 'Visual 3',
    'vis4': 'Visual 4',
    'visvis': 'Vis-Vis',
    'visaudio': 'Vis-Aud',
    'audiovis': 'Aud-Vis',
    'arithmetic': 'Arithmetic',
}

_STAT_COL_IDX = {
    'position1': 9, 'audio': 10, 'color': 11, 'visvis': 12, 'audiovis': 13,
    'arithmetic': 14, 'image': 15, 'visaudio': 16, 'audio2': 17,
    'position2': 18, 'position3': 19, 'position4': 20,
    'vis1': 21, 'vis2': 22, 'vis3': 23, 'vis4': 24,
}


def parse_stats_records(stats_path, mode_modalities, rollover_hour=4):
    """
    Parse Brain Workshop stats.txt into {mode_id: [session_dict, ...]}.
    Only includes standard (non-manual) sessions, matching Brain Workshop Graph semantics.
    """
    by_mode = {}
    if not stats_path or not os.path.isfile(stats_path):
        return by_mode

    with open(stats_path, 'r', encoding='utf-8', errors='replace') as f:
        for raw_line in f:
            line = raw_line.strip()
            if not line or line[0] not in '0123456789':
                continue
            try:
                d = date(int(line[:4]), int(line[5:7]), int(line[8:10]))
                hr = int(line[11:13])
                if hr < rollover_hour:
                    d = date.fromordinal(d.toordinal() - 1)
                sep = '\t' if '\t' in line else ','
                parts = line.split(sep)
                if len(parts) < 9:
                    continue
                if int(parts[7]) != 0:  # skip manual sessions
                    continue
                pct = int(parts[2])
                m_id = int(parts[3])
                n_val = int(parts[4])
                ticks = int(parts[5])
                trials = int(parts[6])
                sess_no = int(parts[8])
            except Exception:
                continue

            while len(parts) < 25:
                parts.append('0')

            mod_pcts = {}
            for mod_name in mode_modalities.get(m_id, ()):
                c_idx = _STAT_COL_IDX.get(mod_name)
                if c_idx is not None:
                    try:
                        mod_pcts[mod_name] = int(parts[c_idx])
                    except Exception:
                        mod_pcts[mod_name] = 0

            rec = {
                'date': d,
                'ts': parts[0][:16],
                'mode': m_id,
                'n': n_val,
                'pct': pct,
                'ticks': ticks,
                'trials': trials,
                'session': sess_no,
                'mod_pcts': mod_pcts,
            }
            by_mode.setdefault(m_id, []).append(rec)
    return by_mode


def compute_metric(n_val, pct, style_key, adv_th=80, flb_th=50):
    if style_key == 'n':
        return float(n_val)
    if style_key == 'pct':
        return float(pct)
    if style_key == 'n_pct':
        return float(n_val) + 0.01 * float(pct)
    if style_key == 'n_2pct':
        return float(n_val) - 1.0 + 0.02 * float(pct)
    # Default weighted formula: N + (pct - flb)/(adv - flb)
    denom = float(adv_th - flb_th)
    if abs(denom) < 1e-6:
        return float(n_val)
    return float(n_val) + (float(pct) - float(flb_th)) / denom


class ProgressScreen:
    """Interactive Minimalist Focus Progress Analytics overlay."""

    _active_instance = None

    def __init__(
        self,
        window,
        stats_path,
        mode_obj,
        cfg_obj,
        adv_th=80,
        flb_th=50,
        dark=False,
        on_close_callback=None,
    ):
        self.window = window
        self.stats_path = stats_path
        self.mode = mode_obj
        self.cfg = cfg_obj
        self.adv_th = adv_th
        self.flb_th = flb_th
        self.dark = bool(dark)
        self.on_close_callback = on_close_callback

        self.records_by_mode = parse_stats_records(
            stats_path, mode_obj.modalities, rollover_hour=getattr(cfg_obj, 'ROLLOVER_HOUR', 4)
        )
        self.available_modes = sorted(self.records_by_mode.keys())
        if mode_obj.mode in self.records_by_mode:
            self.active_mode = mode_obj.mode
        elif self.available_modes:
            self.active_mode = self.available_modes[0]
        else:
            self.active_mode = mode_obj.mode

        # Smart initial view: Daily if >= 2 days, otherwise Sessions so Day 1 is immediately charted
        recs = self.records_by_mode.get(self.active_mode, [])
        distinct_days = len({r['date'] for r in recs})
        self.view_mode = 'daily' if distinct_days >= 2 else 'sessions'
        self.style_idx = 0
        self.range_idx = 3  # 'all'

        self.batch = pyglet.graphics.Batch()
        self.g_bg = Group(order=0)
        self.g_grid = Group(order=1)
        self.g_line = Group(order=2)
        self.g_node = Group(order=3)
        self.g_ctrl = Group(order=4)
        self.g_text = Group(order=5)
        self.g_tip_bg = Group(order=10)
        self.g_tip_text = Group(order=11)

        self._objects = []
        self._hitboxes = []
        self._plot_points = []  # list of dicts with x, y, y2, tip_title, tip_lines
        self._chart_rect = (0, 0, 0, 0)
        self._dirty = True
        self._last_size = (window.width, window.height)
        self.hover_id = None
        self.hover_pt_idx = -1

        self._prev_mouse_visible = getattr(window, '_mouse_visible', True)
        try:
            window.set_mouse_visible(True)
        except Exception:
            pass

        self._handlers = (
            self.on_draw,
            self.on_key_press,
            self.on_mouse_press,
            self.on_mouse_motion,
            self.on_mouse_scroll,
        )
        window.push_handlers(*self._handlers)
        ProgressScreen._active_instance = self

    def _add_hit(self, rect, action_id, payload=None):
        self._hitboxes.append((rect, action_id, payload))

    def _filtered_records(self):
        recs = self.records_by_mode.get(self.active_mode, [])
        days_limit = TIME_RANGES[self.range_idx][2]
        if days_limit is None or not recs:
            return recs
        latest = max(r['date'] for r in recs)
        cutoff = latest - timedelta(days=days_limit - 1)
        return [r for r in recs if r['date'] >= cutoff]

    def _cycle_mode(self, delta=1):
        if len(self.available_modes) <= 1:
            return
        idx = self.available_modes.index(self.active_mode) if self.active_mode in self.available_modes else 0
        self.active_mode = self.available_modes[(idx + delta) % len(self.available_modes)]
        recs = self.records_by_mode.get(self.active_mode, [])
        if len({r['date'] for r in recs}) < 2 and self.view_mode == 'daily':
            self.view_mode = 'sessions'
        self.hover_pt_idx = -1
        self._dirty = True

    def _rebuild(self):
        self._objects.clear()
        self._hitboxes.clear()
        self._plot_points.clear()
        self.batch = pyglet.graphics.Batch()

        w, h = self.window.width, self.window.height
        self._last_size = (w, h)
        scale = ui_scale_for(w, h)
        P = get_palette(dark=self.dark)
        ui = UIBuilder(self.batch, self._objects, P, scale=scale, default_text_group=self.g_text)
        sc = ui.sc

        ui.rect(0, 0, w, h, P['bg'], self.g_bg)

        # ---- Top Header Bar (auto-wraps to 2 clean rows on narrow windows) ----
        btn_h = sc(30)
        right_ctrl_w = 4 * sc(38) + 3 * sc(4) + sc(10) + sc(142) + sc(12) + 2 * sc(74) + sc(4)
        avail_single_left = w - sc(22) - right_ctrl_w - sc(20) - sc(148)
        two_row_hdr = (avail_single_left < sc(230))
        top_h = sc(92) if two_row_hdr else sc(58)
        top_y = h - top_h
        ui.rect(0, top_y, w, 1, P['hairline'], self.g_grid)

        row1_y = (h - sc(44)) if two_row_hdr else (top_y + (top_h - btn_h) // 2)
        row2_y = (top_y + sc(10)) if two_row_hdr else row1_y

        # Back button
        back_r = (sc(22), row1_y, sc(112), btn_h)
        hov = (self.hover_id == 'close')
        ui.brect(*back_r, P['surface_hover'] if hov else P['bg'], P['border'] if hov else P['hairline'], self.g_ctrl)
        ui.label('<- Back (Esc)', back_r[0] + back_r[2] / 2, back_r[1] + btn_h / 2,
                 size=9.5, color=P['text'], anchor_x='center')
        self._add_hit(back_r, 'close')

        # Mode title & switcher
        mx = sc(148)
        mode_name = self.mode.long_mode_names.get(self.active_mode, str(self.active_mode)) + ' N-Back'
        max_mode_area = (w - mx - sc(22)) if two_row_hdr else avail_single_left
        if len(self.available_modes) > 1:
            prev_r = (mx, row1_y, sc(26), btn_h)
            ui.brect(*prev_r, P['btn_hover'] if self.hover_id == 'mode_prev' else P['btn'], P['hairline'], self.g_ctrl)
            ui.label('<', prev_r[0] + prev_r[2] / 2, prev_r[1] + btn_h / 2, size=10, bold=True, anchor_x='center')
            self._add_hit(prev_r, 'mode_prev')
            mx += sc(34)
            text_budget = max(sc(90), max_mode_area - sc(72))
            max_chars = max(10, int(text_budget / (8.8 * ui.scale)))
            disp_mode = truncate(mode_name, max_chars)
            ui.label(disp_mode, mx, row1_y + btn_h / 2, size=12, bold=True, color=P['text'])
            est_w = min(text_budget, int(len(disp_mode) * 8.8 * ui.scale) + sc(12))
            next_r = (mx + est_w, row1_y, sc(26), btn_h)
            ui.brect(*next_r, P['btn_hover'] if self.hover_id == 'mode_next' else P['btn'], P['hairline'], self.g_ctrl)
            ui.label('>', next_r[0] + next_r[2] / 2, next_r[1] + btn_h / 2, size=10, bold=True, anchor_x='center')
            self._add_hit(next_r, 'mode_next')
        else:
            max_chars = max(12, int(max_mode_area / (8.8 * ui.scale)))
            ui.label(truncate(mode_name, max_chars), mx, row1_y + btn_h / 2, size=12, bold=True, color=P['text'])

        # Right-side controls: [Daily | Sessions]  [Metric: ...]  [7D 30D 90D All]
        cur_x = w - sc(22)

        # Time range pills
        for r_idx in range(len(TIME_RANGES) - 1, -1, -1):
            r_key, r_lbl, _ = TIME_RANGES[r_idx]
            rw = sc(38)
            rr = (cur_x - rw, row2_y, rw, btn_h)
            active = (self.range_idx == r_idx)
            aid = f'range:{r_idx}'
            ui.brect(*rr, P['accent'] if active else (P['surface_hover'] if self.hover_id == aid else P['bg']),
                     P['accent'] if active else P['hairline'], self.g_ctrl)
            ui.label(r_lbl, rr[0] + rw / 2, rr[1] + btn_h / 2, size=8.8, bold=active,
                     color=P['accent_text'] if active else P['text_secondary'], anchor_x='center')
            self._add_hit(rr, aid, r_idx)
            cur_x -= (rw + sc(4))

        cur_x -= sc(10)

        # Metric cycler pill
        st_key, st_name, _ = METRIC_STYLES[self.style_idx]
        met_w = sc(142)
        met_r = (cur_x - met_w, row2_y, met_w, btn_h)
        hov = (self.hover_id == 'next_style')
        ui.brect(*met_r, P['surface_hover'] if hov else P['bg'], P['border'] if hov else P['hairline'], self.g_ctrl)
        ui.label(f'Metric: {st_name}', met_r[0] + met_w / 2, met_r[1] + btn_h / 2,
                 size=8.8, color=P['text'], anchor_x='center')
        self._add_hit(met_r, 'next_style')
        cur_x -= (met_w + sc(12))

        # View toggle: Daily | Sessions
        vw = sc(74)
        for v_key, v_lbl in (('sessions', 'Sessions'), ('daily', 'Daily')):
            vr = (cur_x - vw, row2_y, vw, btn_h)
            active = (self.view_mode == v_key)
            aid = f'view:{v_key}'
            ui.brect(*vr, P['accent'] if active else (P['surface_hover'] if self.hover_id == aid else P['bg']),
                     P['accent'] if active else P['hairline'], self.g_ctrl)
            ui.label(v_lbl, vr[0] + vw / 2, vr[1] + btn_h / 2, size=9, bold=active,
                     color=P['accent_text'] if active else P['text_secondary'], anchor_x='center')
            self._add_hit(vr, aid, v_key)
            cur_x -= (vw + sc(4))

        # ---- KPI Summary Strip ----
        recs = self._filtered_records()
        pad_x = sc(32)
        kpi_h = sc(68)
        kpi_y = top_y - kpi_h - sc(10)
        kpi_w = w - 2 * pad_x

        if recs:
            peak_n = max(r['n'] for r in recs)
            avg_n = sum(r['n'] for r in recs) / float(len(recs))
            avg_pct = sum(r['pct'] for r in recs) / float(len(recs))
            n_days = len({r['date'] for r in recs})
            day_w = 'day' if n_days == 1 else 'days'
            kpis = [
                ('PEAK N-BACK', f'{peak_n}-Back', P['accent']),
                ('AVERAGE N-BACK', f'{avg_n:.2f}', P['text']),
                ('AVERAGE ACCURACY', f'{avg_pct:.0f}%', P['ok'] if avg_pct >= self.adv_th else P['text']),
                ('SESSIONS', f'{len(recs)}   ({n_days} {day_w})', P['text']),
            ]
        else:
            kpis = [
                ('PEAK N-BACK', '--', P['text_muted']),
                ('AVERAGE N-BACK', '--', P['text_muted']),
                ('AVERAGE ACCURACY', '--', P['text_muted']),
                ('SESSIONS', '0', P['text_muted']),
            ]

        col_w = kpi_w // 4
        for idx, (klbl, kval, kcol) in enumerate(kpis):
            kx = pad_x + idx * col_w
            if idx > 0:
                ui.rect(kx, kpi_y + sc(10), 1, kpi_h - sc(20), P['hairline'], self.g_grid)
            ui.label(klbl, kx + sc(16), kpi_y + kpi_h * 0.72, size=8, bold=True, color=P['text_muted'])
            ui.label(kval, kx + sc(16), kpi_y + kpi_h * 0.30, size=15, bold=True, color=kcol)

        ui.rect(pad_x, kpi_y - sc(4), kpi_w, 1, P['hairline'], self.g_grid)

        # ---- Bottom Modality Accuracy Strip (auto-wraps to 2 rows for 6-10 modalities) ----
        mods_for_mode = list(self.mode.modalities.get(self.active_mode, ()))
        mod_gap = sc(20)
        max_per_row = max(1, (kpi_w + mod_gap) // max(1, sc(112) + mod_gap))
        mod_rows = 1 if len(mods_for_mode) <= max_per_row else int(math.ceil(len(mods_for_mode) / float(max_per_row)))
        mod_h = sc(66) if mod_rows <= 1 else (sc(30) + mod_rows * sc(36))
        mod_y = sc(24)
        self._build_modality_strip(ui, P, recs, pad_x, mod_y, kpi_w, mod_h, mod_rows=mod_rows, gap=mod_gap)

        # ---- Main Chart Area ----
        chart_left = pad_x + sc(54)
        chart_right = w - pad_x - sc(18)
        chart_bottom = mod_y + mod_h + sc(48)
        chart_top = kpi_y - sc(38)
        self._chart_rect = (chart_left, chart_bottom, max(100, chart_right - chart_left), max(80, chart_top - chart_bottom))

        self._build_chart(ui, P, recs, st_key, chart_left, chart_bottom, chart_right, chart_top)

        # Footer hint
        ui.label('N: Next Mode   ·   M: Switch Metric   ·   V: Daily / Sessions   ·   Esc / G: Return',
                 w / 2, sc(12), size=8, color=P['text_muted'], anchor_x='center')

        self._dirty = False

    def _build_modality_strip(self, ui, P, recs, x0, y0, w, h, mod_rows=1, gap=None):
        sc = ui.sc
        ui.rect(x0, y0 + h, w, 1, P['hairline'], self.g_grid)
        mods = list(self.mode.modalities.get(self.active_mode, ()))
        if not mods:
            return
        ui.label('RECENT MODALITY ACCURACY (LAST 50 SESSIONS)', x0, y0 + h - sc(14),
                 size=8, bold=True, color=P['text_muted'])

        recent50 = recs[-50:]
        count = len(mods)
        gap = sc(20) if gap is None else gap
        rows = max(1, int(mod_rows))
        cols = max(1, int(math.ceil(count / float(rows))))
        bw = min(sc(220), max(sc(64), (w - (cols - 1) * gap) // cols))
        row_h = sc(36)
        top_row_y = y0 + h - sc(46) if rows > 1 else (y0 + sc(16))
        for i, m_name in enumerate(mods):
            r_i, c_i = divmod(i, cols)
            mx = x0 + c_i * (bw + gap)
            by = top_row_y - r_i * row_h
            vals = [r['mod_pcts'].get(m_name) for r in recent50 if m_name in r['mod_pcts']]
            avg = (sum(vals) / float(len(vals))) if vals else 0.0
            pretty = MODALITY_LABELS.get(m_name, m_name.title())
            ui.label(truncate(pretty, max(8, int(bw / max(1.0, 7.8 * ui.scale)))), mx, by + sc(16),
                     size=8.8 if rows > 1 else 9, color=P['text_secondary'])
            ui.label(f'{avg:.0f}%' if vals else '--', mx + bw, by + sc(16),
                     size=8.8 if rows > 1 else 9, bold=True,
                     color=P['text'] if vals else P['text_muted'], anchor_x='right')
            # Progress track + fill
            ui.rect(mx, by, bw, sc(6), P['surface_subtle'], self.g_grid)
            if vals and avg > 0:
                fill_w = max(2, int(bw * clamp(avg / 100.0, 0.0, 1.0)))
                fcol = P['ok'] if avg >= self.adv_th else (P['danger'] if avg < self.flb_th else P['accent'])
                ui.rect(mx, by, fill_w, sc(6), fcol, self.g_node)

    def _draw_line(self, x1, y1, x2, y2, color, thickness, group):
        ln = shapes.Line(x1, y1, x2, y2, thickness=thickness, color=color, batch=self.batch, group=group)
        self._objects.append(ln)
        return ln

    def _build_chart(self, ui, P, recs, style_key, left, bottom, right, top):
        sc = ui.sc
        cw = max(1, right - left)
        ch = max(1, top - bottom)

        # Chart legend top-right
        if self.view_mode == 'daily':
            ui.circle(right - sc(138), top + sc(16), sc(4), P['accent'], self.g_node)
            ui.label('Average', right - sc(128), top + sc(16), size=8.5, color=P['text_secondary'])
            ui.circle(right - sc(58), top + sc(16), sc(4), P['warn'], self.g_node)
            ui.label('Daily Max', right - sc(48), top + sc(16), size=8.5, color=P['text_secondary'])
        else:
            ui.circle(right - sc(180), top + sc(16), sc(4), P['ok'], self.g_node)
            ui.label('Advance', right - sc(170), top + sc(16), size=8.5, color=P['text_secondary'])
            ui.circle(right - sc(108), top + sc(16), sc(4), P['accent'], self.g_node)
            ui.label('Hold', right - sc(98), top + sc(16), size=8.5, color=P['text_secondary'])
            ui.circle(right - sc(52), top + sc(16), sc(4), P['danger'], self.g_node)
            ui.label('Low', right - sc(42), top + sc(16), size=8.5, color=P['text_secondary'])

        if not recs:
            ui.rect(left, bottom, cw, 1, P['hairline'], self.g_grid)
            ui.rect(left, bottom, 1, ch, P['hairline'], self.g_grid)
            ui.label('No standard sessions recorded for this mode yet.',
                     left + cw / 2, bottom + ch / 2, size=11, color=P['text_muted'], anchor_x='center')
            return

        # Build series data
        series = []
        if self.view_mode == 'daily':
            by_day = {}
            for r in recs:
                by_day.setdefault(r['date'], []).append(r)
            days = sorted(by_day.keys())
            if len(days) < 2:
                # Gracefully guide user to Sessions view if they manually clicked Daily with 1 day
                ui.rect(left, bottom, cw, 1, P['hairline'], self.g_grid)
                ui.rect(left, bottom, 1, ch, P['hairline'], self.g_grid)
                ui.label('Daily Trend requires at least 2 training days. Switch to "Sessions" view to inspect today.',
                         left + cw / 2, bottom + ch / 2, size=10.5, color=P['text_muted'], anchor_x='center')
                return
            for d in days:
                items = by_day[d]
                vals = [compute_metric(it['n'], it['pct'], style_key, self.adv_th, self.flb_th) for it in items]
                avg_v = sum(vals) / float(len(vals))
                max_v = max(vals)
                avg_p = sum(it['pct'] for it in items) / float(len(items))
                series.append({
                    'label': d.strftime('%m-%d'),
                    'v1': avg_v,
                    'v2': max_v,
                    'color': P['accent'],
                    'tip_title': d.strftime('%Y-%m-%d'),
                    'tip_lines': [
                        f'Avg: {avg_v:.2f}   ·   Max: {max_v:.2f}',
                        f'Sessions: {len(items)}   ·   Avg Acc: {avg_p:.0f}%',
                    ],
                })
        else:
            for idx, r in enumerate(recs, 1):
                v = compute_metric(r['n'], r['pct'], style_key, self.adv_th, self.flb_th)
                if r['pct'] >= self.adv_th:
                    col = P['ok']
                elif r['pct'] < self.flb_th:
                    col = P['danger']
                else:
                    col = P['accent']
                series.append({
                    'label': f'#{idx}',
                    'v1': v,
                    'v2': None,
                    'color': col,
                    'tip_title': f"Session #{idx}  ({r['date'].strftime('%m-%d')})",
                    'tip_lines': [
                        f"Level: {r['n']}-Back   ·   Score: {r['pct']}%",
                        f"Metric: {v:.2f}",
                    ],
                })

        # Compute clean, human-readable Y bounds and step ticks
        all_y = [pt['v1'] for pt in series] + [pt['v2'] for pt in series if pt['v2'] is not None]
        raw_min = min(all_y)
        raw_max = max(all_y)
        if style_key == 'pct':
            span = max(20.0, raw_max - raw_min)
            step = 10.0 if span <= 50.0 else 20.0
            ymin = max(0.0, math.floor((raw_min - step * 0.5) / step) * step)
            ymax = min(100.0, math.ceil((raw_max + step * 0.5) / step) * step)
            if ymax - ymin < step * 2:
                ymin, ymax = 0.0, 100.0
                step = 20.0
            y_steps = max(2, int(round((ymax - ymin) / step)))
        else:
            span = max(0.5, raw_max - raw_min)
            pad = max(0.25, span * 0.15)
            lo_t = max(0.0, raw_min - pad) if raw_min >= 0.0 else (raw_min - pad)
            hi_t = raw_max + pad
            step = 0.25
            for cand in (0.25, 0.5, 1.0, 2.0, 5.0):
                lo_c = math.floor(lo_t / cand) * cand
                hi_c = math.ceil(hi_t / cand) * cand
                if hi_c <= lo_c:
                    hi_c = lo_c + cand * 4
                cnt = int(round((hi_c - lo_c) / cand))
                step = cand
                ymin, ymax, y_steps = lo_c, hi_c, cnt
                if cnt <= 6:
                    break

        # Horizontal gridlines + Y labels
        for i in range(y_steps + 1):
            frac = i / float(y_steps)
            yv = ymin + i * step
            py = int(bottom + frac * ch)
            ui.rect(left, py, cw, 1, P['hairline'], self.g_grid)
            lbl_s = f'{yv:.0f}%' if style_key == 'pct' else f'{yv:.2f}'.rstrip('0').rstrip('.')
            ui.label(lbl_s, left - sc(10), py, size=8.5, color=P['text_muted'], anchor_x='right')

        # Axes
        ui.rect(left, bottom, cw, 1, P['border'], self.g_grid)
        ui.rect(left, bottom, 1, ch, P['border'], self.g_grid)

        # Map X, Y coordinates
        n_pts = len(series)
        x_step = (cw / float(max(1, n_pts - 1))) if n_pts > 1 else 0
        max_x_labels = max(2, int(cw // sc(68)))
        label_stride = max(1, int(math.ceil(n_pts / float(max_x_labels))))

        for idx, pt in enumerate(series):
            px = (left + cw / 2.0) if n_pts == 1 else (left + idx * x_step)
            py1 = bottom + ((pt['v1'] - ymin) / float(ymax - ymin)) * ch
            py2 = (bottom + ((pt['v2'] - ymin) / float(ymax - ymin)) * ch) if pt['v2'] is not None else None
            self._plot_points.append({
                'x': px, 'y1': py1, 'y2': py2,
                'color': pt['color'],
                'tip_title': pt['tip_title'],
                'tip_lines': pt['tip_lines'],
            })
            is_last = (idx == n_pts - 1)
            if is_last or (idx % label_stride == 0 and (n_pts <= 1 or (right - px) >= sc(48))):
                ui.rect(int(px), bottom - sc(5), 1, sc(5), P['border'], self.g_grid)
                ui.label(pt['label'], px, bottom - sc(16), size=8, color=P['text_muted'], anchor_x='center')

        # Draw connecting lines
        thick = max(2.0, round(2.2 * ui.scale, 1))
        for i in range(len(self._plot_points) - 1):
            p0 = self._plot_points[i]
            p1 = self._plot_points[i + 1]
            self._draw_line(p0['x'], p0['y1'], p1['x'], p1['y1'], P['accent'][:3], thick, self.g_line)
            if p0['y2'] is not None and p1['y2'] is not None:
                self._draw_line(p0['x'], p0['y2'], p1['x'], p1['y2'], P['warn'][:3], thick, self.g_line)

        # Draw circular nodes
        node_r = sc(4) if n_pts <= 40 else (sc(3) if n_pts <= 80 else sc(2))
        for idx, pt in enumerate(self._plot_points):
            is_hov = (idx == self.hover_pt_idx)
            r = node_r + (sc(2) if is_hov else 0)
            ui.circle(pt['x'], pt['y1'], r, pt['color'], self.g_node)
            if pt['y2'] is not None:
                ui.circle(pt['x'], pt['y2'], r, P['warn'], self.g_node)

        # Draw hover crosshair & floating tooltip
        if 0 <= self.hover_pt_idx < len(self._plot_points):
            hp = self._plot_points[self.hover_pt_idx]
            ui.rect(int(hp['x']), bottom, 1, ch, P['border'], self.g_grid)

            tw = sc(200)
            th = sc(58)
            tx = hp['x'] + sc(14)
            if tx + tw > right:
                tx = hp['x'] - tw - sc(14)
            ty = clamp(hp['y1'] - th / 2, bottom + sc(6), top - th - sc(6))
            ui.brect(tx, ty, tw, th, P['modal_bg'], P['accent'], self.g_tip_bg, border=1)
            ui.label(hp['tip_title'], tx + sc(10), ty + th - sc(14), size=9, bold=True,
                     color=P['text'], group=self.g_tip_text)
            for li, line in enumerate(hp['tip_lines'][:2]):
                ui.label(line, tx + sc(10), ty + th - sc(32) - li * sc(15), size=8.3,
                         color=P['text_secondary'], group=self.g_tip_text)

    def close(self):
        try:
            self.window.remove_handlers(*self._handlers)
        except Exception:
            pass
        try:
            self.window.set_mouse_visible(self._prev_mouse_visible)
        except Exception:
            pass
        if ProgressScreen._active_instance is self:
            ProgressScreen._active_instance = None
        if self.on_close_callback:
            self.on_close_callback()

    def on_draw(self):
        if self._dirty or self._last_size != (self.window.width, self.window.height):
            self._rebuild()
        self.window.clear()
        self.batch.draw()
        return pyglet.event.EVENT_HANDLED

    def on_key_press(self, symbol, modifiers):
        if symbol in (key.ESCAPE, key.G, key.X):
            self.close()
        elif symbol == key.N:
            self._cycle_mode(+1)
        elif symbol == key.M:
            self.style_idx = (self.style_idx + 1) % len(METRIC_STYLES)
            self._dirty = True
        elif symbol == key.V:
            self.view_mode = 'sessions' if self.view_mode == 'daily' else 'daily'
            self.hover_pt_idx = -1
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_mouse_scroll(self, x, y, scroll_x, scroll_y):
        return pyglet.event.EVENT_HANDLED

    def on_mouse_motion(self, x, y, dx, dy):
        new_hov_id = None
        for rect, aid, _ in reversed(self._hitboxes):
            if pt_in(x, y, rect):
                new_hov_id = aid
                break

        new_pt = -1
        if self._plot_points and pt_in(x, y, (
            self._chart_rect[0] - 12, self._chart_rect[1] - 12,
            self._chart_rect[2] + 24, self._chart_rect[3] + 24,
        )):
            best_d = 999999
            for idx, pt in enumerate(self._plot_points):
                d = abs(x - pt['x'])
                if d < best_d:
                    best_d = d
                    new_pt = idx
            if best_d > 40:
                new_pt = -1

        if new_hov_id != self.hover_id or new_pt != self.hover_pt_idx:
            self.hover_id = new_hov_id
            self.hover_pt_idx = new_pt
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_mouse_press(self, x, y, button, modifiers):
        if button != mouse.LEFT:
            return pyglet.event.EVENT_HANDLED
        for rect, aid, payload in reversed(self._hitboxes):
            if not pt_in(x, y, rect):
                continue
            if aid == 'close':
                self.close()
            elif aid == 'mode_prev':
                self._cycle_mode(-1)
            elif aid == 'mode_next':
                self._cycle_mode(+1)
            elif aid == 'next_style':
                self.style_idx = (self.style_idx + 1) % len(METRIC_STYLES)
                self._dirty = True
            elif aid.startswith('view:'):
                self.view_mode = payload
                self.hover_pt_idx = -1
                self._dirty = True
            elif aid.startswith('range:'):
                self.range_idx = payload
                self.hover_pt_idx = -1
                self._dirty = True
            return pyglet.event.EVENT_HANDLED
        return pyglet.event.EVENT_HANDLED
