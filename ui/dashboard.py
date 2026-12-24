"""
Minimalist Focus Dashboard for Brain Workshop (Phase 1).

Replaces the legacy two-step Title Screen + cluttered Workshop idle screen
with a single calm, high-clarity English dashboard featuring:
- Generous whitespace, crisp typography, whisper-thin dividers, Light/Dark themes
- Centered focus zone: hero mode title, session metrics, Start Session CTA,
  Standard/Manual toggle with inline N/Trials/Speed steppers, fallback indicator,
  post-session result banner, and quiet action links (Mode/Sounds/Images/Progress)
- Lightweight right rail: Today & 24h summary, mode average, thresholds, and
  recent 20 sessions
- Quiet top bar: User profile, live Light/Dark theme switch, Settings (O), and
  a discreet "?" menu holding Help / Website / Forum / Donate / Saccadic
"""

import pyglet
from pyglet.graphics import Group
from pyglet.window import mouse

from ui.theme import UIBuilder, get_palette, pt_in, truncate, ui_scale_for


def _fmt_duration(seconds):
    sec = max(0, int(seconds))
    m, s = divmod(sec, 60)
    if m >= 60:
        h, m = divmod(m, 60)
        return f'{h}h {m}m'
    if m > 0:
        return f'{m}m {s:02d}s'
    return f'{s}s'


class DashboardScreen:
    """
    Pure-Pyglet Minimalist Focus Dashboard rendered whenever `not mode.started`
    (and no modal menu / graph / saccadic overlay is active).
    """

    def __init__(self, window, callbacks, state_provider):
        """
        callbacks: dict of callables:
            start_session, open_mode, open_sounds, open_images, open_graph,
            open_user, open_settings, toggle_manual, toggle_theme,
            adjust_nback(delta), adjust_trials(delta), adjust_ticks(delta),
            open_help, open_website, open_forum, open_donate, open_morse,
            start_saccadic, clear_stats
        state_provider: callable returning a dict snapshot of live Brain Workshop state.
        """
        self.window = window
        self.cb = callbacks
        self.get_state = state_provider

        self.batch = pyglet.graphics.Batch()
        self.g_bg = Group(order=0)
        self.g_surface = Group(order=1)
        self.g_ctrl = Group(order=2)
        self.g_ctrl_top = Group(order=3)
        self.g_text = Group(order=4)
        self.g_pop_bg = Group(order=10)
        self.g_pop_ctrl = Group(order=11)
        self.g_pop_text = Group(order=12)

        self._objects = []
        self._hitboxes = []
        self._dirty = True
        self._last_size = (0, 0)

        self.hover_id = None
        self.help_menu_open = False
        self.confirm_clear = False
        self.notice_text = ''
        self.session_banner = None  # dict: {headline, detail, tone}

    def mark_dirty(self):
        self._dirty = True

    def set_session_banner(self, headline, detail, tone='neutral'):
        if not headline and not detail:
            self.session_banner = None
        else:
            self.session_banner = {
                'headline': headline or '',
                'detail': detail or '',
                'tone': tone,
            }
        self._dirty = True

    def clear_session_banner(self):
        if self.session_banner is not None:
            self.session_banner = None
            self._dirty = True

    def set_notice(self, text):
        self.notice_text = text or ''
        self._dirty = True

    def close_popovers(self):
        changed = False
        if self.help_menu_open:
            self.help_menu_open = False
            changed = True
        if self.confirm_clear:
            self.confirm_clear = False
            changed = True
        if changed:
            self._dirty = True
        return changed

    def _add_hit(self, rect, action_id, payload=None):
        self._hitboxes.append((rect, action_id, payload))

    def _rebuild(self):
        self._objects.clear()
        self._hitboxes.clear()
        self.batch = pyglet.graphics.Batch()

        st = self.get_state()
        w, h = self.window.width, self.window.height
        self._last_size = (w, h)
        scale = ui_scale_for(w, h)
        P = get_palette(dark=bool(st.get('black_background')))
        ui = UIBuilder(self.batch, self._objects, P, scale=scale, default_text_group=self.g_text)
        sc = ui.sc

        # Full background
        ui.rect(0, 0, w, h, P['bg'], self.g_bg)

        # ---- Top Bar ----
        top_h = sc(56)
        top_y = h - top_h
        ui.rect(0, top_y, w, 1, P['hairline'], self.g_surface)

        # Brand left
        brand_x = sc(28)
        ui.label('Brain Workshop', brand_x, top_y + top_h / 2, size=12.5, bold=True, color=P['text'])
        ver_str = f"v{st.get('version', '5.1.0')}"
        ui.label(ver_str, brand_x + sc(132), top_y + top_h / 2 - 1, size=9, color=P['text_muted'])

        if st.get('update_available'):
            upd_r = (brand_x + sc(178), top_y + (top_h - sc(24)) // 2, sc(126), sc(24))
            hov = (self.hover_id == 'open_website')
            ui.rect(*upd_r, P['accent_hover'] if hov else P['accent_soft'], self.g_ctrl)
            ui.label('Update available', upd_r[0] + upd_r[2] / 2, upd_r[1] + upd_r[3] / 2,
                     size=8.5, bold=True,
                     color=P['accent_text'] if hov else P['accent'], anchor_x='center')
            self._add_hit(upd_r, 'open_website')

        # Top-right subtle utility actions: [User]  [Dark/Light]  [Settings (O)]  [?]
        btn_h = sc(30)
        btn_y = top_y + (top_h - btn_h) // 2
        cur_x = w - sc(22)

        # "?" corner button
        q_w = sc(30)
        q_r = (cur_x - q_w, btn_y, q_w, btn_h)
        q_active = self.help_menu_open or (self.hover_id == 'toggle_help')
        ui.brect(*q_r, P['surface_active'] if self.help_menu_open else (P['surface_hover'] if q_active else P['bg']),
                 P['accent'] if self.help_menu_open else P['hairline'], self.g_ctrl)
        ui.label('?', q_r[0] + q_w / 2, q_r[1] + btn_h / 2, size=10.5, bold=True,
                 color=P['accent'] if self.help_menu_open else P['text_secondary'], anchor_x='center')
        self._add_hit(q_r, 'toggle_help')
        cur_x -= (q_w + sc(8))

        # Settings button
        set_w = sc(96)
        set_r = (cur_x - set_w, btn_y, set_w, btn_h)
        hov = (self.hover_id == 'open_settings')
        ui.brect(*set_r, P['surface_hover'] if hov else P['bg'], P['border'] if hov else P['hairline'], self.g_ctrl)
        ui.label('Settings (O)', set_r[0] + set_w / 2, set_r[1] + btn_h / 2,
                 size=9.5, color=P['text'], anchor_x='center')
        self._add_hit(set_r, 'open_settings')
        cur_x -= (set_w + sc(8))

        # Theme toggle button
        thm_lbl = 'Light' if st.get('black_background') else 'Dark'
        thm_w = sc(62)
        thm_r = (cur_x - thm_w, btn_y, thm_w, btn_h)
        hov = (self.hover_id == 'toggle_theme')
        ui.brect(*thm_r, P['surface_hover'] if hov else P['bg'], P['border'] if hov else P['hairline'], self.g_ctrl)
        ui.label(thm_lbl, thm_r[0] + thm_w / 2, thm_r[1] + btn_h / 2,
                 size=9.5, color=P['text_secondary'], anchor_x='center')
        self._add_hit(thm_r, 'toggle_theme')
        cur_x -= (thm_w + sc(8))

        # User profile pill
        user_name = truncate(str(st.get('user', 'default')), 14)
        usr_txt = f'User: {user_name}'
        usr_w = max(sc(96), sc(56 + len(user_name) * 7))
        usr_r = (cur_x - usr_w, btn_y, usr_w, btn_h)
        hov = (self.hover_id == 'open_user')
        ui.brect(*usr_r, P['surface_hover'] if hov else P['bg'], P['border'] if hov else P['hairline'], self.g_ctrl)
        ui.label(usr_txt, usr_r[0] + usr_w / 2, usr_r[1] + btn_h / 2,
                 size=9.5, color=P['text_secondary'], anchor_x='center')
        self._add_hit(usr_r, 'open_user')

        # ---- Main Two-Column Split ----
        rail_w = max(sc(255), min(sc(320), int(w * 0.28)))
        main_w = w - rail_w
        body_h = top_y

        # Subtle 1px divider between focus zone and right rail
        ui.rect(main_w, sc(24), 1, max(10, body_h - sc(48)), P['hairline'], self.g_surface)

        # ---- Right Rail: Today + Thresholds + Recent Sessions ----
        self._build_right_rail(ui, P, st, main_w, 0, rail_w, body_h)

        # ---- Left/Center Focus Zone ----
        self._build_focus_zone(ui, P, st, 0, 0, main_w, body_h)

        # ---- Quiet "?" Popover Menu ----
        if self.help_menu_open:
            self._build_help_popover(ui, P, st, q_r)

        self._dirty = False

    def _build_focus_zone(self, ui, P, st, x0, y0, w, h):
        sc = ui.sc
        cx = x0 + w // 2
        jaeggi = bool(st.get('jaeggi_mode'))
        manual = bool(st.get('manual'))

        # Optical center; content sits ~49*sc below cy, so bias cy upward
        cy = y0 + int(h * 0.57)

        # 1. Post-session summary banner (if present, sits cleanly above mode title)
        if self.session_banner:
            bn = self.session_banner
            bw = min(sc(520), w - sc(72))
            bh = sc(56) if bn['detail'] else sc(38)
            bx = cx - bw // 2
            by = min(h - bh - sc(18), cy + sc(146))
            tone = bn.get('tone', 'neutral')
            if tone == 'advance':
                bg_c, bar_c, head_c = P['ok_soft'], P['ok'], P['ok']
            elif tone == 'fallback':
                bg_c, bar_c, head_c = P['danger_soft'], P['danger'], P['danger']
            else:
                bg_c, bar_c, head_c = P['surface_subtle'], P['accent'], P['text']
            ui.brect(bx, by, bw, bh, bg_c, P['hairline'], self.g_surface)
            ui.rect(bx, by, sc(4), bh, bar_c, self.g_ctrl)
            if bn['detail']:
                ui.label(truncate(bn['headline'], 54), bx + sc(16), by + bh * 0.67,
                         size=10.5, bold=True, color=head_c)
                ui.label(truncate(bn['detail'], 68), bx + sc(16), by + bh * 0.28,
                         size=9, color=P['text_secondary'])
            else:
                ui.label(truncate(bn['headline'], 58), bx + sc(16), by + bh / 2,
                         size=10.5, bold=True, color=head_c)
            # Dismiss 'x'
            dx_r = (bx + bw - sc(28), by + bh - sc(26), sc(22), sc(22))
            ui.label('x', dx_r[0] + dx_r[2] / 2, dx_r[1] + dx_r[3] / 2,
                     size=9.5, color=P['text_muted'], anchor_x='center')
            self._add_hit(dx_r, 'dismiss_banner')

        # 2. Eyebrow tags (protocol / flags)
        tags = []
        if jaeggi:
            tags.append('JAEGGI PROTOCOL')
        elif manual:
            tags.append('MANUAL MODE')
        else:
            tags.append('STANDARD MODE')
        if st.get('variable_nback'):
            tags.append('VARIABLE')
        if st.get('crab'):
            tags.append('CRAB')
        if st.get('selfpaced'):
            tags.append('SELF-PACED')
        eyebrow = '   ·   '.join(tags)
        ui.label(eyebrow, cx, cy + sc(112), size=8.5, bold=True,
                 color=P['accent'] if manual else P['text_muted'], anchor_x='center')

        # 3. Hero Mode Title (auto-scale & wrap cleanly for long multi-modality names)
        mode_title = st.get('mode_title', 'Dual 2-Back')
        max_title_px = max(240, w - sc(56))
        title_size = 30.0
        est_px = len(mode_title) * title_size * ui.scale * 0.72
        if est_px <= max_title_px:
            ui.label(mode_title, cx, cy + sc(74), size=title_size, bold=True,
                     color=P['text'], anchor_x='center')
        elif len(mode_title) * 19.0 * ui.scale * 0.72 <= max_title_px:
            fit_sz = max(19.0, title_size * (max_title_px / est_px))
            ui.label(mode_title, cx, cy + sc(74), size=round(fit_sz, 1), bold=True,
                     color=P['text'], anchor_x='center')
        else:
            wrap_sz = max(12.5, min(17.5, (max_title_px * 1.85) / max(1.0, len(mode_title) * ui.scale * 0.72)))
            ui.label(mode_title, cx, cy + sc(74), size=round(wrap_sz, 1), bold=True,
                     color=P['text'], anchor_x='center', anchor_y='center',
                     width=max_title_px, multiline=True, align='center')

        # 4. Clickable Sensory & Keys summary pill (shows what you see/hear/press at a glance)
        sensory_summary = st.get('sensory_summary', '')
        if sensory_summary:
            pill_txt = truncate(sensory_summary, max(36, int((w - sc(80)) / max(1.0, 6.2 * ui.scale))))
            pill_w = min(w - sc(48), max(sc(220), int(len(pill_txt) * 6.0 * ui.scale) + sc(28)))
            pill_h = sc(24)
            pill_r = (cx - pill_w // 2, cy + sc(24), pill_w, pill_h)
            hov_s = (not jaeggi) and (self.hover_id == 'open_sensory')
            ui.brect(*pill_r, P['surface_hover'] if hov_s else P['surface_subtle'],
                     P['border'] if hov_s else P['hairline'], self.g_ctrl)
            ui.label(pill_txt, cx, pill_r[1] + pill_h / 2, size=8.6,
                     color=P['text'] if hov_s else P['text_secondary'], anchor_x='center')
            if not jaeggi:
                self._add_hit(pill_r, 'open_sensory')

        # 5. Crisp one-line session metrics + Lures (click to adjust in Setup)
        sec_per = st.get('sec_per_trial', 3.0)
        base_t = st.get('num_trials', 20)
        extra_t = st.get('num_trials_extra', 0)
        total_t = st.get('num_trials_total', base_t + extra_t)
        est_sec = int(round(total_t * sec_per))
        trials_txt = f'{total_t} trials ({base_t}+{extra_t})' if extra_t else f'{total_t} trials'
        lure_pct = float(st.get('lure_chance', 0.125)) * 100.0
        lure_txt = f'{lure_pct:.1f}%' if (lure_pct % 1) else f'{int(round(lure_pct))}%'
        meta_line = f'{sec_per:.2f}s / trial   ·   {trials_txt}   ·   ~{_fmt_duration(est_sec)}   ·   Lures {lure_txt}'
        hov_m = (not jaeggi) and (self.hover_id == 'open_mode')
        ui.label(meta_line, cx, cy + sc(4), size=9.2,
                 color=P['accent'] if hov_m else P['text_secondary'], anchor_x='center')
        if not jaeggi:
            mw = min(w - sc(48), sc(420))
            self._add_hit((cx - mw // 2, cy - sc(8), mw, sc(24)), 'open_mode')

        # 6. Primary CTA Button: Start Session
        cta_w = sc(256)
        cta_h = sc(48)
        cta_r = (cx - cta_w // 2, cy - sc(62), cta_w, cta_h)
        hov = (self.hover_id == 'start_session')
        ui.rect(*cta_r, P['accent_hover'] if hov else P['accent'], self.g_ctrl)
        sess_next = st.get('next_session_num', 1)
        cta_txt = 'Start Manual Session' if manual else f'Start Session #{sess_next}'
        ui.label(cta_txt, cx, cta_r[1] + cta_h / 2,
                 size=12.5, bold=True, color=P['accent_text'], anchor_x='center')
        self._add_hit(cta_r, 'start_session')

        # 7. Standard / Manual Segmented Switch + Contextual Controls
        if not jaeggi:
            seg_w = sc(196)
            seg_h = sc(30)
            seg_x = cx - seg_w // 2
            seg_y = cy - sc(110)
            half = seg_w // 2
            ui.brect(seg_x, seg_y, seg_w, seg_h, P['surface_subtle'], P['hairline'], self.g_surface)

            std_r = (seg_x + 2, seg_y + 2, half - 3, seg_h - 4)
            man_r = (seg_x + half + 1, seg_y + 2, half - 3, seg_h - 4)
            if not manual:
                ui.brect(*std_r, P['surface'], P['border'], self.g_ctrl)
            else:
                ui.brect(*man_r, P['surface'], P['border'], self.g_ctrl)

            ui.label('Standard', std_r[0] + std_r[2] / 2, std_r[1] + std_r[3] / 2,
                     size=9.5, bold=(not manual),
                     color=P['text'] if not manual else P['text_muted'], anchor_x='center')
            ui.label('Manual', man_r[0] + man_r[2] / 2, man_r[1] + man_r[3] / 2,
                     size=9.5, bold=manual,
                     color=P['text'] if manual else P['text_muted'], anchor_x='center')
            self._add_hit(std_r, 'set_standard')
            self._add_hit(man_r, 'set_manual')

            # Contextual row directly beneath segmented switch
            ctx_y = seg_y - sc(48)
            if manual:
                self._build_manual_steppers(ui, P, st, cx, ctx_y)
            else:
                self._build_fallback_strikes(ui, P, st, cx, ctx_y + sc(22))
                ui.label('Auto level-up & charted in Progress', cx, ctx_y + sc(2),
                         size=8.2, color=P['text_muted'], anchor_x='center')
        else:
            ui.label('Jaeggi protocol locks game mode & manual adjustments.',
                     cx, cy - sc(92), size=9, color=P['text_muted'], anchor_x='center')

        # 8. Two Clean Secondary Actions: Training Setup + Progress
        act_y = cy - sc(210)
        actions = [
            ('open_setup', 'Training Setup (C)', not jaeggi, True),
            ('open_graph', 'Progress (G)', True, False),
        ]
        item_w = sc(168)
        item_h = sc(34)
        gap = sc(12)
        total_w = len(actions) * item_w + (len(actions) - 1) * gap
        ax = cx - total_w // 2
        for act_id, lbl, enabled, is_primary_sec in actions:
            r = (ax, act_y, item_w, item_h)
            hov = enabled and (self.hover_id == act_id)
            if hov:
                ui.brect(*r, P['surface_hover'], P['accent'] if is_primary_sec else P['border'], self.g_ctrl)
            else:
                ui.brect(*r, P['bg'], P['border'] if (is_primary_sec and enabled) else P['hairline'], self.g_ctrl)
            tcol = (P['accent'] if (is_primary_sec and hov) else P['text']) if enabled else P['text_muted']
            ui.label(lbl, r[0] + item_w / 2, r[1] + item_h / 2,
                     size=9.5, bold=is_primary_sec, color=tcol, anchor_x='center')
            self._add_hit(r, act_id)
            ax += item_w + gap

        # Inline notice (e.g., if user clicks Setup in Jaeggi mode)
        if self.notice_text:
            ui.label(self.notice_text, cx, act_y - sc(24), size=8.8, color=P['warn'], anchor_x='center')

        # 9. Quiet bottom hint strip
        ui.label('Space: Start   ·   M: Manual   ·   C / I / S: Setup   ·   O: Settings   ·   Esc: Exit',
                 cx, sc(22), size=8.3, color=P['text_muted'], anchor_x='center')

    def _build_fallback_strikes(self, ui, P, st, cx, y):
        sc = ui.sc
        total_dots = max(0, int(st.get('fallback_slots', 2)))
        active_dots = max(0, min(total_dots, int(st.get('progress', 0))))
        if total_dots <= 0:
            return
        lbl = 'Fallback strikes:'
        dot_r = sc(5)
        dot_gap = sc(18)
        dots_w = total_dots * dot_gap
        start_x = cx - (sc(98) + dots_w) // 2
        ui.label(lbl, start_x, y, size=9, color=P['text_muted'])
        dx = start_x + sc(104)
        for i in range(total_dots):
            col = P['strike_on'] if i < active_dots else P['strike_off']
            ui.circle(dx + i * dot_gap, y, dot_r, col, self.g_ctrl)

    def _build_manual_steppers(self, ui, P, st, cx, y):
        sc = ui.sc
        groups = [
            ('N-Back', str(st.get('back', 2)), 'nback_dec', 'nback_inc'),
            ('Trials', str(st.get('num_trials_total', st.get('num_trials', 20))), 'trials_dec', 'trials_inc'),
            ('Speed', f"{st.get('sec_per_trial', 3.0):.1f}s", 'speed_dec', 'speed_inc'),
        ]
        gw = sc(142)
        gap = sc(14)
        total_w = len(groups) * gw + (len(groups) - 1) * gap
        gx = cx - total_w // 2
        bh = sc(26)
        bw = sc(24)

        for title, val_str, dec_id, inc_id in groups:
            ui.label(title, gx + gw / 2, y + bh + sc(9), size=8, color=P['text_muted'], anchor_x='center')
            dec_r = (gx, y, bw, bh)
            inc_r = (gx + gw - bw, y, bw, bh)
            mid_r = (gx + bw + 2, y, gw - 2 * bw - 4, bh)

            ui.brect(*dec_r, P['btn_hover'] if self.hover_id == dec_id else P['btn'], P['hairline'], self.g_ctrl)
            ui.label('-', dec_r[0] + bw / 2, dec_r[1] + bh / 2, size=11, bold=True, anchor_x='center')
            self._add_hit(dec_r, dec_id)

            ui.brect(*inc_r, P['btn_hover'] if self.hover_id == inc_id else P['btn'], P['hairline'], self.g_ctrl)
            ui.label('+', inc_r[0] + bw / 2, inc_r[1] + bh / 2, size=11, bold=True, anchor_x='center')
            self._add_hit(inc_r, inc_id)

            ui.brect(*mid_r, P['surface'], P['hairline'], self.g_surface)
            ui.label(val_str, mid_r[0] + mid_r[2] / 2, mid_r[1] + bh / 2,
                     size=9.5, bold=True, anchor_x='center')
            gx += gw + gap

    def _build_right_rail(self, ui, P, st, x0, y0, w, h):
        sc = ui.sc
        pad = sc(24)
        rx = x0 + pad
        rw = w - 2 * pad
        y = y0 + h - sc(28)

        # ---- TODAY section ----
        ui.label('TODAY', rx, y, size=8.5, bold=True, color=P['text_muted'])
        y -= sc(26)

        t_today = _fmt_duration(st.get('time_today', 0))
        s_today = int(st.get('sessions_today', 0))
        sess_word = 'session' if s_today == 1 else 'sessions'
        ui.label(t_today, rx, y, size=18, bold=True, color=P['text'])
        ui.label(f'{s_today} {sess_word}', rx + rw, y - 1, size=9.5,
                 color=P['text_secondary'], anchor_x='right')
        y -= sc(24)

        t_24 = _fmt_duration(st.get('time_24h', 0))
        s_24 = int(st.get('sessions_24h', 0))
        ui.label(f'Last 24h:  {t_24}  ({s_24})', rx, y, size=9, color=P['text_muted'])
        y -= sc(20)

        avg_lbl = st.get('average_text', '')
        if avg_lbl:
            ui.label(avg_lbl, rx, y, size=9.5, bold=True, color=P['text_secondary'])
            y -= sc(18)

        # Hairline divider
        y -= sc(6)
        ui.rect(rx, y, rw, 1, P['hairline'], self.g_surface)
        y -= sc(18)

        # ---- THRESHOLDS section ----
        ui.label('THRESHOLDS', rx, y, size=8.5, bold=True, color=P['text_muted'])
        y -= sc(20)
        adv = st.get('threshold_advance', 80)
        flb = st.get('threshold_fallback', 50)
        adv_txt = f'Advance >= {adv}%' if adv <= 100 else 'Advance: Off'
        flb_txt = f'Fallback < {flb}%' if flb > 0 else 'Fallback: Off'
        ui.label(adv_txt, rx, y, size=9, color=P['ok'])
        ui.label(flb_txt, rx + rw, y, size=9, color=P['text_muted'], anchor_x='right')

        # Hairline divider
        y -= sc(16)
        ui.rect(rx, y, rw, 1, P['hairline'], self.g_surface)
        y -= sc(18)

        # ---- RECENT SESSIONS section ----
        recent = st.get('recent_sessions', [])
        ui.label("TODAY'S RECENT", rx, y, size=8.5, bold=True, color=P['text_muted'])
        if recent:
            clr_lbl = 'Confirm?' if self.confirm_clear else 'Clear'
            clr_w = sc(58) if self.confirm_clear else sc(42)
            clr_r = (rx + rw - clr_w, y - sc(10), clr_w, sc(20))
            hov = (self.hover_id == 'clear_stats')
            clr_col = P['danger'] if self.confirm_clear else (P['accent'] if hov else P['text_muted'])
            ui.label(clr_lbl, rx + rw, y, size=8.5, bold=self.confirm_clear,
                     color=clr_col, anchor_x='right')
            self._add_hit(clr_r, 'clear_stats')
        y -= sc(22)

        if not recent:
            ui.label('No sessions recorded yet today.', rx, y, size=9, color=P['text_muted'])
            return

        row_h = sc(21)
        # Show most recent sessions first so the newest score is always at the top
        for item in reversed(recent[-20:]):
            if y < sc(22):
                break
            tag, short_name, pct, status = item
            if status == 'advance':
                col = P['ok']
            elif status == 'fallback':
                col = P['danger']
            else:
                col = P['text_secondary']
            ui.label(tag, rx, y, size=9, color=P['text_muted'], mono=True)
            ui.label(short_name, rx + sc(42), y, size=9, color=P['text'], mono=True)
            ui.label(f'{pct}%', rx + rw, y, size=9, bold=(status != 'normal'),
                     color=col, anchor_x='right', mono=True)
            y -= row_h

    def _build_help_popover(self, ui, P, st, anchor_rect):
        sc = ui.sc
        items = [
            ('open_help', 'Help / Tutorial', 'H'),
            ('open_website', 'Brain Workshop Website', 'W'),
            ('open_forum', 'Forum / Mailing List', 'F'),
            ('open_donate', 'Donate', 'D'),
        ]
        if st.get('has_morse'):
            items.append(('open_morse', 'Morse Code Reference', 'J'))
        if st.get('fullscreen'):
            items.append(('start_saccadic', 'Saccadic Eye Exercise', 'E'))

        pw = sc(232)
        item_h = sc(32)
        ph = len(items) * item_h + sc(16)
        px = min(self.window.width - pw - sc(16), anchor_rect[0] + anchor_rect[2] - pw)
        py = anchor_rect[1] - ph - sc(6)

        # Popover card
        ui.brect(px, py, pw, ph, P['modal_bg'], P['border'], self.g_pop_bg, border=1)
        self._add_hit((px, py, pw, ph), 'popover_card')

        iy = py + ph - sc(8)
        for act_id, title, shortcut in items:
            iy -= item_h
            r = (px + sc(6), iy, pw - sc(12), item_h)
            hov = (self.hover_id == act_id)
            if hov:
                ui.rect(*r, P['surface_hover'], self.g_pop_ctrl)
            ui.label(title, r[0] + sc(10), r[1] + item_h / 2, size=9.5,
                     color=P['text'], group=self.g_pop_text)
            ui.label(shortcut, r[0] + r[2] - sc(10), r[1] + item_h / 2, size=8.5,
                     color=P['text_muted'], anchor_x='right', group=self.g_pop_text)
            self._add_hit(r, act_id)

    # --- Rendering & mouse handlers ---

    def draw(self):
        if self._dirty or self._last_size != (self.window.width, self.window.height):
            self._rebuild()
        self.batch.draw()

    def _hit_at(self, x, y):
        # Search in reverse so popover / top controls take precedence
        for rect, action_id, payload in reversed(self._hitboxes):
            if pt_in(x, y, rect):
                return action_id, payload
        return None, None

    def on_mouse_motion(self, x, y):
        act, _ = self._hit_at(x, y)
        if act == 'popover_card':
            act = None
        if act != self.hover_id:
            self.hover_id = act
            self._dirty = True

    def clear_hover(self):
        if self.hover_id is not None:
            self.hover_id = None
            self._dirty = True

    def on_mouse_press(self, x, y, button):
        if button != mouse.LEFT:
            return False
        act, _ = self._hit_at(x, y)

        if self.help_menu_open:
            if act == 'popover_card':
                return True
            if act == 'toggle_help':
                self.help_menu_open = False
                self._dirty = True
                return True
            # Close popover before executing action (or if clicked outside)
            self.help_menu_open = False
            self._dirty = True
            if act is None:
                return True

        if not act:
            if self.confirm_clear:
                self.confirm_clear = False
                self._dirty = True
            return False

        if act != 'clear_stats' and self.confirm_clear:
            self.confirm_clear = False
            self._dirty = True

        if act == 'clear_stats':
            if not self.confirm_clear:
                self.confirm_clear = True
                self._dirty = True
                return True
            self.confirm_clear = False
            self.cb['clear_stats']()
            self._dirty = True
            return True

        if act == 'toggle_help':
            self.help_menu_open = not self.help_menu_open
            self._dirty = True
            return True
        if act == 'dismiss_banner':
            self.clear_session_banner()
            return True

        dispatch = {
            'start_session': lambda: self.cb['start_session'](),
            'open_setup': lambda: self.cb['open_mode'](),
            'open_sensory': lambda: self.cb.get('open_sensory', self.cb['open_images'])(),
            'open_mode': lambda: self.cb['open_mode'](),
            'open_sounds': lambda: self.cb['open_sounds'](),
            'open_images': lambda: self.cb['open_images'](),
            'open_graph': lambda: self.cb['open_graph'](),
            'open_user': lambda: self.cb['open_user'](),
            'open_settings': lambda: self.cb['open_settings'](),
            'toggle_theme': lambda: self.cb['toggle_theme'](),
            'set_standard': lambda: self.cb['set_manual'](False),
            'set_manual': lambda: self.cb['set_manual'](True),
            'nback_dec': lambda: self.cb['adjust_nback'](-1),
            'nback_inc': lambda: self.cb['adjust_nback'](+1),
            'trials_dec': lambda: self.cb['adjust_trials'](-5),
            'trials_inc': lambda: self.cb['adjust_trials'](+5),
            'speed_dec': lambda: self.cb['adjust_ticks'](-1),
            'speed_inc': lambda: self.cb['adjust_ticks'](+1),
            'open_help': lambda: self.cb['open_help'](),
            'open_website': lambda: self.cb['open_website'](),
            'open_forum': lambda: self.cb['open_forum'](),
            'open_donate': lambda: self.cb['open_donate'](),
            'open_morse': lambda: self.cb['open_morse'](),
            'start_saccadic': lambda: self.cb['start_saccadic'](),
            'clear_stats': lambda: self.cb['clear_stats'](),
        }
        fn = dispatch.get(act)
        if fn:
            fn()
            self._dirty = True
            return True
        return False
