"""
Minimalist Focus dialogs for Brain Workshop:
- TrainingSetupDialog: Unified 3-tab training configurator replacing fragmented
  Mode / Sounds / Images menus:
    1. Mode: Classic one-click presets, first-class Lures (Interference),
       Self-Paced / Variable toggles, and a collapsible Custom drawer preserving
       all 220 Brain Workshop mode combinations.
    2. Visual: Grid & square appearance controls with live 3x3 mini-preview +
       context-aware Image Sprite Packs with real scaled sprite thumbnails.
    3. Audio: Live SFX/Music volume & reward audio controls + context-aware
       dual-channel sound sets with stereo pan and one-click Play preview.
- UserProfileDialog: Profile switcher with session counts + inline New Profile creation.
"""

import os
import random
import re

import pyglet
from pyglet.graphics import Group
from pyglet.window import key, mouse

from ui.theme import UIBuilder, clamp, get_palette, pt_in, truncate, ui_scale_for


def _format_pack_name(folder_name):
    return folder_name.replace('-', ' ').replace('_', ' ').title()


def _format_key_short(code):
    try:
        name = key.symbol_string(int(code))
    except Exception:
        return '?'
    if name == 'SEMICOLON':
        return ';'
    if name.startswith('_') and len(name) == 2 and name[1].isdigit():
        return name[1]
    return name


class OverlayDialog:
    """
    Base class for centered pure-Pyglet modal dialogs matching the Minimalist Focus theme.
    Handles window event pushing/popping, responsive scaling, resize auto-reflow,
    hover state, mouse-leave cleanup, and strong reference retention.
    """

    _active_instance = None

    def __init__(self, window, dark=False, title='', subtitle=''):
        self.window = window
        self.dark = bool(dark)
        self.title = title
        self.subtitle = subtitle

        self.batch = pyglet.graphics.Batch()
        self.g_bg = Group(order=0)
        self.g_card = Group(order=1)
        self.g_ctrl = Group(order=2)
        self.g_ctrl_top = Group(order=3)
        self.g_text = Group(order=4)

        self._objects = []
        self._hitboxes = []
        self._dirty = True
        self._last_size = (window.width, window.height)
        self.hover_id = None
        self.status_msg = ''
        self.status_is_error = False

        self._prev_mouse_visible = getattr(window, '_mouse_visible', True)
        try:
            window.set_mouse_visible(True)
        except Exception:
            pass

        self._handlers = (
            self.on_draw,
            self.on_key_press,
            self.on_text,
            self.on_text_motion,
            self.on_mouse_press,
            self.on_mouse_motion,
            self.on_mouse_leave,
            self.on_mouse_scroll,
        )
        window.push_handlers(*self._handlers)
        OverlayDialog._active_instance = self

    def _dialog_size(self, w, h, sc):
        return min(sc(640), w - 48), min(sc(520), h - 48)

    def _add_hit(self, rect, action_id, payload=None):
        self._hitboxes.append((rect, action_id, payload))

    def _set_status(self, msg, is_error=False):
        self.status_msg = msg
        self.status_is_error = is_error
        self._dirty = True

    def _draw_button(self, ui, P, rect, text, btn_id, style='normal', enabled=True):
        hov = enabled and (self.hover_id == btn_id)
        if not enabled:
            bg = P['surface_subtle']
            fg = P['text_muted']
            border = P['hairline']
        elif style == 'accent':
            bg = P['accent_hover'] if hov else P['accent']
            fg = P['accent_text']
            border = bg
        else:
            bg = P['btn_hover'] if hov else P['btn']
            fg = P['text']
            border = P['border'] if hov else P['hairline']
        ui.brect(rect[0], rect[1], rect[2], rect[3], bg, border, self.g_ctrl)
        ui.label(text, rect[0] + rect[2] / 2, rect[1] + rect[3] / 2,
                 size=9.5, bold=(style == 'accent'), color=fg, anchor_x='center')
        if enabled:
            self._add_hit(rect, btn_id)

    def _build_header_extra(self, ui, P, header_rect, close_rect):
        pass

    def _rebuild(self):
        self._objects.clear()
        self._hitboxes.clear()
        self.batch = pyglet.graphics.Batch()

        w, h = self.window.width, self.window.height
        self._last_size = (w, h)
        scale = ui_scale_for(w, h)
        P = get_palette(dark=self.dark)
        ui = UIBuilder(self.batch, self._objects, P, scale=scale, default_text_group=self.g_text)
        sc = ui.sc

        # Backdrop
        ui.rect(0, 0, w, h, P['bg'], self.g_bg)

        cw, ch = self._dialog_size(w, h, sc)
        cx = (w - cw) // 2
        cy = (h - ch) // 2
        card = (cx, cy, cw, ch)
        ui.brect(*card, P['surface'], P['border'], self.g_card, border=1)
        self._add_hit(card, '_card')

        # Header
        hdr_h = sc(60)
        hdr_y = cy + ch - hdr_h
        ui.rect(cx + 1, hdr_y, cw - 2, 1, P['hairline'], self.g_ctrl)
        ui.label(self.title, cx + sc(22), hdr_y + hdr_h * 0.63, size=14, bold=True, color=P['text'])
        if self.subtitle:
            ui.label(self.subtitle, cx + sc(22), hdr_y + hdr_h * 0.25, size=8.8, color=P['text_muted'])

        # Close 'x' top-right
        x_sz = sc(28)
        x_r = (cx + cw - x_sz - sc(14), hdr_y + (hdr_h - x_sz) // 2, x_sz, x_sz)
        hov_x = (self.hover_id == '_cancel')
        if hov_x:
            ui.rect(*x_r, P['surface_hover'], self.g_ctrl)
        ui.label('x', x_r[0] + x_sz / 2, x_r[1] + x_sz / 2, size=11,
                 color=P['text'] if hov_x else P['text_muted'], anchor_x='center')
        self._add_hit(x_r, '_cancel')

        self._build_header_extra(ui, P, (cx, hdr_y, cw, hdr_h), x_r)

        # Footer divider
        ftr_h = sc(54)
        ui.rect(cx + 1, cy + ftr_h, cw - 2, 1, P['hairline'], self.g_ctrl)

        content_rect = (cx + sc(22), cy + ftr_h + sc(10), cw - sc(44), ch - hdr_h - ftr_h - sc(20))
        footer_rect = (cx + sc(22), cy, cw - sc(44), ftr_h)
        self._build_body(ui, P, content_rect, footer_rect)
        self._dirty = False

    def _build_body(self, ui, P, content_rect, footer_rect):
        raise NotImplementedError

    def _handle_action(self, action_id, payload):
        pass

    def _on_apply(self):
        self.close()

    def close(self):
        try:
            self.window.remove_handlers(*self._handlers)
        except Exception:
            pass
        try:
            self.window.set_mouse_visible(self._prev_mouse_visible)
        except Exception:
            pass
        if OverlayDialog._active_instance is self:
            OverlayDialog._active_instance = None

    def on_draw(self):
        if self._dirty or self._last_size != (self.window.width, self.window.height):
            self._rebuild()
        self.window.clear()
        self.batch.draw()
        return pyglet.event.EVENT_HANDLED

    def on_key_press(self, symbol, modifiers):
        if symbol == key.ESCAPE:
            self.close()
        elif symbol in (key.RETURN, key.ENTER):
            self._on_apply()
        return pyglet.event.EVENT_HANDLED

    def on_text(self, text):
        return pyglet.event.EVENT_HANDLED

    def on_text_motion(self, motion):
        return pyglet.event.EVENT_HANDLED

    def on_mouse_scroll(self, x, y, scroll_x, scroll_y):
        return pyglet.event.EVENT_HANDLED

    def on_mouse_leave(self, x, y):
        if self.hover_id is not None:
            self.hover_id = None
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def _hit_at(self, x, y):
        for rect, act, payload in reversed(self._hitboxes):
            if pt_in(x, y, rect):
                return act, payload
        return None, None

    def on_mouse_motion(self, x, y, dx, dy):
        act, _ = self._hit_at(x, y)
        if act == '_card':
            act = None
        if act != self.hover_id:
            self.hover_id = act
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_mouse_press(self, x, y, button, modifiers):
        if button != mouse.LEFT:
            return pyglet.event.EVENT_HANDLED
        act, payload = self._hit_at(x, y)
        if act is None:
            return pyglet.event.EVENT_HANDLED
        if act == '_card':
            return pyglet.event.EVENT_HANDLED
        if act == '_cancel':
            self.close()
            return pyglet.event.EVENT_HANDLED
        if act == '_apply':
            self._on_apply()
            return pyglet.event.EVENT_HANDLED
        self._handle_action(act, payload)
        return pyglet.event.EVENT_HANDLED


# ---------------------------------------------------------------------------
# 1. Unified 3-Tab Training Setup Dialog (Mode / Visual / Audio)
# ---------------------------------------------------------------------------

class TrainingSetupDialog(OverlayDialog):
    """
    Unified 3-tab training setup modal:
      - Tab 'mode'   : Classic presets, first-class Lures (Interference),
                       Self-Paced & Variable toggles, and collapsible Custom
                       drawer supporting all 220 Brain Workshop modes.
      - Tab 'visual' : Live 3x3 grid/square style preview & toggles +
                       context-aware Image Sprite Packs with real thumbnails.
      - Tab 'audio'  : Live SFX/Music volume & reward toggles + context-aware
                       dual-channel Sound Sets with stereo pan & Play preview.
    """

    TABS = [
        ('mode', 'Mode (C)'),
        ('visual', 'Visual (I)'),
        ('audio', 'Audio (S)'),
    ]

    PRESETS = [
        ('dual', 'Dual', 'Pos + Audio', {'position1', 'audio'}),
        ('triple', 'Triple', 'Pos + Col + Aud', {'position1', 'color', 'audio'}),
        ('quad', 'Quad', 'Pos+Col+Img+Aud', {'position1', 'color', 'image', 'audio'}),
        ('dualaudio', 'Dual Audio', 'Audio 1 + 2', {'audio', 'audio2'}),
        ('arithmetic', 'Arithmetic', 'Mental Math', {'arithmetic'}),
    ]

    MODALITIES = [
        ('position1', 'Position', '3x3 grid'),
        ('color', 'Color', 'Square color'),
        ('image', 'Image', 'Sprite shape'),
        ('audio', 'Audio 1', 'Primary voice'),
        ('audio2', 'Audio 2', 'Dual audio'),
        ('arithmetic', 'Arithmetic', 'Mental math'),
    ]

    LURE_QUICK = [0.0, 0.125, 0.25, 0.375, 0.5, 0.75]

    def __init__(
        self,
        window,
        mode_obj,
        cfg_obj,
        resourcepaths,
        sounds_dict,
        on_apply_callback,
        initial_tab='mode',
        dark=False,
    ):
        self.mode = mode_obj
        self.cfg = cfg_obj
        self.resourcepaths = resourcepaths or {}
        self.sounds = sounds_dict or {}
        self.on_apply_callback = on_apply_callback
        self.active_tab = initial_tab if initial_tab in ('mode', 'visual', 'audio') else 'mode'

        # --- Mode & Difficulty state (exact 220-mode fidelity) ---
        base_mode_id = mode_obj.mode & ~(128 | 768 | 1024)
        curmodes = mode_obj.modalities.get(base_mode_id, mode_obj.modalities[mode_obj.mode])
        self.vals = {m[0]: (m[0] in curmodes) for m in self.MODALITIES}
        self.vals['combination'] = 'visvis' in curmodes
        self.vals['variable'] = bool(cfg_obj.VARIABLE_NBACK)
        self.vals['crab'] = bool(mode_obj.flags[mode_obj.mode]['crab'])
        self.vals['selfpaced'] = bool(mode_obj.flags[mode_obj.mode]['selfpaced'])
        self.multi = int(mode_obj.flags[mode_obj.mode]['multi'])  # 1..4
        self.multimode = cfg_obj.MULTI_MODE if cfg_obj.MULTI_MODE in ('color', 'image') else 'color'
        if self.multi > 1:
            if self.vals['color'] and not self.vals['image']:
                self.multimode = 'image'
            elif self.vals['image'] and not self.vals['color']:
                self.multimode = 'color'

        # Lures / Interference options (0%..100% in 12.5% steps + custom config value)
        inf_opts = [i / 8.0 for i in range(0, 9)]
        if cfg_obj.DEFAULT_CHANCE_OF_INTERFERENCE not in inf_opts:
            inf_opts.append(cfg_obj.DEFAULT_CHANCE_OF_INTERFERENCE)
        if cfg_obj.CHANCE_OF_INTERFERENCE not in inf_opts:
            inf_opts.append(cfg_obj.CHANCE_OF_INTERFERENCE)
        inf_opts.sort()
        self.inf_opts = inf_opts
        if cfg_obj.CHANCE_OF_INTERFERENCE in inf_opts:
            self.inf_idx = inf_opts.index(cfg_obj.CHANCE_OF_INTERFERENCE)
        else:
            self.inf_idx = min(1, len(inf_opts) - 1)

        self.newmode = mode_obj.mode
        self._calc_mode()
        # Expand custom drawer automatically only if current mode isn't a classic preset
        self.custom_open = (self._matching_preset() is None)

        # --- Visual appearance & Image packs state ---
        self.old_style_squares = bool(getattr(cfg_obj, 'OLD_STYLE_SQUARES', False))
        self.gridlines = bool(getattr(cfg_obj, 'GRIDLINES', True))
        self.crosshairs = bool(getattr(cfg_obj, 'CROSSHAIRS', True))
        self.animate_squares = bool(getattr(cfg_obj, 'ANIMATE_SQUARES', False))
        self.show_feedback = bool(getattr(cfg_obj, 'SHOW_FEEDBACK', True))

        self.sprite_paths = self.resourcepaths.get('sprites', {})
        self.img_packs = sorted(self.sprite_paths.keys())
        self.img_selected = {k for k in self.img_packs if k in cfg_obj.IMAGE_SETS} or (
            {self.img_packs[0]} if self.img_packs else set()
        )
        self.img_scroll_row = 0
        self._img_vis_rows = 2
        self._thumb_images = {}
        for pack in self.img_packs:
            paths = self.sprite_paths.get(pack, [])
            step = max(1, len(paths) // 4)
            chosen = paths[::step][:4]
            imgs = []
            for p in chosen:
                try:
                    imgs.append(pyglet.image.load(p))
                except Exception:
                    pass
            self._thumb_images[pack] = imgs

        # --- Audio volume & dual-channel Sound sets state ---
        self.sfx_volume = round(float(getattr(cfg_obj, 'SFX_VOLUME', 1.0)), 2)
        self.music_volume = round(float(getattr(cfg_obj, 'MUSIC_VOLUME', 1.0)), 2)
        self.use_music = bool(getattr(cfg_obj, 'USE_MUSIC', True))
        self.use_applause = bool(getattr(cfg_obj, 'USE_APPLAUSE', True))

        all_sets = sorted(k for k in self.resourcepaths.get('sounds', {}).keys() if k != 'operations')
        self.all_sound_sets = all_sets
        self.sel1 = {k for k in all_sets if k in cfg_obj.AUDIO1_SETS} or ({all_sets[0]} if all_sets else set())
        self.sel2 = {k for k in all_sets if k in cfg_obj.AUDIO2_SETS} or ({all_sets[0]} if all_sets else set())
        self.chan1 = cfg_obj.CHANNEL_AUDIO1 if cfg_obj.CHANNEL_AUDIO1 in ('left', 'center', 'right') else 'left'
        self.chan2 = cfg_obj.CHANNEL_AUDIO2 if cfg_obj.CHANNEL_AUDIO2 in ('left', 'center', 'right') else 'right'
        self.snd_scroll_offset = 0
        self._snd_vis_rows = 5
        self._preview_player = None
        self._last_preview = ''

        super().__init__(
            window, dark=dark,
            title='Training Setup',
            subtitle='Configure mode, visuals, and audio in one place.',
        )

    def _dialog_size(self, w, h, sc):
        return min(sc(724), w - 36), min(sc(572), h - 26)

    def _build_header_extra(self, ui, P, header_rect, close_rect):
        sc = ui.sc
        _, hdr_y, _, hdr_h = header_rect
        tab_h = sc(30)
        tab_y = hdr_y + (hdr_h - tab_h) // 2
        tab_w = sc(78)
        gap = sc(4)
        total_w = len(self.TABS) * tab_w + (len(self.TABS) - 1) * gap
        tx = close_rect[0] - sc(16) - total_w
        # Subtle pill container behind tabs
        ui.brect(tx - sc(3), tab_y - sc(3), total_w + sc(6), tab_h + sc(6),
                 P['surface_subtle'], P['hairline'], self.g_ctrl)
        for tid, tlbl in self.TABS:
            r = (tx, tab_y, tab_w, tab_h)
            active = (self.active_tab == tid)
            aid = f'tab:{tid}'
            hov = (self.hover_id == aid)
            if active:
                ui.brect(*r, P['accent'], P['accent'], self.g_ctrl_top)
                fg = P['accent_text']
            else:
                if hov:
                    ui.rect(*r, P['surface_hover'], self.g_ctrl_top)
                fg = P['text'] if hov else P['text_secondary']
            ui.label(tlbl, r[0] + tab_w / 2, r[1] + tab_h / 2,
                     size=8.8, bold=active, color=fg, anchor_x='center')
            self._add_hit(r, aid, tid)
            tx += tab_w + gap

    # --- Mode calculation & preset helpers ---

    def _matching_preset(self):
        if self.vals['crab'] or self.vals['combination'] or self.multi != 1:
            return None
        active_mods = {m[0] for m in self.MODALITIES if self.vals[m[0]]}
        for pid, _, _, req in self.PRESETS:
            if active_mods == req:
                return pid
        return None

    def _apply_preset(self, pid):
        for p_id, _, _, req in self.PRESETS:
            if p_id == pid:
                for m_key, _, _ in self.MODALITIES:
                    self.vals[m_key] = (m_key in req)
                self.vals['crab'] = False
                self.vals['combination'] = False
                self.multi = 1
                self._calc_mode()
                self._dirty = True
                return

    def _calc_mode(self):
        modes = [k for k, v in self.vals.items() if v]
        if 'variable' in modes:
            modes.remove('variable')
        if 'combination' in modes:
            modes.remove('combination')
            modes.extend(['visvis', 'visaudio', 'audiovis'])
        base = 256 * (self.multi - 1)
        if 'crab' in modes:
            modes.remove('crab')
            base += 128
        if 'selfpaced' in modes:
            modes.remove('selfpaced')
            base += 1024

        candidates = {
            k for k, v in self.mode.modalities.items()
            if k in range(0, 128)
            and all(m in v for m in modes)
            and all(m in modes for m in v)
        }
        if len(candidates) == 1:
            candidate = next(iter(candidates)) + base
            self.newmode = candidate if candidate in self.mode.modalities else False
        else:
            self.newmode = False

    def _toggle_option(self, choice):
        if choice == 'combination':
            self.vals['arithmetic'] = False
            self.vals['image'] = False
            self.vals['audio2'] = False
            self.vals['audio'] = True
            self.multi = 1
        elif choice == 'arithmetic':
            self.vals['image'] = False
            self.vals['audio'] = False
            self.vals['audio2'] = False
            self.vals['combination'] = False
            self.multi = 1
        elif choice == 'audio':
            self.vals['arithmetic'] = False
            if self.vals['audio']:
                self.vals['combination'] = False
                self.vals['audio2'] = False
        elif choice == 'audio2':
            self.vals['audio'] = True
            self.vals['combination'] = False
            self.vals['arithmetic'] = False
        elif choice == 'image':
            self.vals['combination'] = False
            self.vals['arithmetic'] = False
            if self.multi > 1 and not self.vals['image']:
                self.vals['color'] = False
                self.multimode = 'color'
        elif choice == 'color':
            if self.multi > 1 and not self.vals['color']:
                self.vals['image'] = False
                self.multimode = 'image'

        self.vals[choice] = not self.vals[choice]
        self._enforce_nonempty()
        self._calc_mode()
        self._dirty = True

    def _set_multi(self, val):
        self.multi = val
        if val > 1:
            self.vals['arithmetic'] = False
            self.vals['combination'] = False
            self.vals[self.multimode] = False
        self._enforce_nonempty()
        self._calc_mode()
        self._dirty = True

    def _set_multimode(self, new_mm):
        if new_mm == self.multimode:
            return
        if self.multi > 1:
            old_mm = self.multimode
            self.vals[old_mm] = self.vals[new_mm]
            self.vals[new_mm] = False
        self.multimode = new_mm
        self._enforce_nonempty()
        self._calc_mode()
        self._dirty = True

    def _enforce_nonempty(self):
        active = [k for k, v in self.vals.items() if v]
        core = [k for k in active if k not in ('crab', 'combination', 'variable', 'selfpaced')]
        if not core or (len(core) == 1 and core[0] in ('image', 'color')):
            self.vals['position1'] = True

    def _active_keys_preview(self):
        if not self.newmode:
            return 'Select a valid combination of modalities.'
        mods = self.mode.modalities[self.newmode]
        parts = []
        pretty = {
            'position1': 'Pos', 'position2': 'Pos2', 'position3': 'Pos3', 'position4': 'Pos4',
            'color': 'Color', 'image': 'Image', 'audio': 'Audio', 'audio2': 'Audio2',
            'vis1': 'Vis1', 'vis2': 'Vis2', 'vis3': 'Vis3', 'vis4': 'Vis4',
            'visvis': 'V-V', 'visaudio': 'V-A', 'audiovis': 'A-V',
        }
        for m in mods:
            if m == 'arithmetic':
                parts.append('0-9 Math')
            else:
                kc = self.cfg.get(f'KEY_{m.upper()}')
                if kc is not None:
                    parts.append(f'{_format_key_short(kc)} {pretty.get(m, m)}')
        if self.vals['selfpaced']:
            parts.append(f'{_format_key_short(self.cfg.KEY_ADVANCE)} Next')
        return 'Keys: ' + ' · '.join(parts)

    def _lure_str(self):
        v = self.inf_opts[self.inf_idx] * 100.0
        return f'{v:.1f}%' if (v % 1) else f'{int(round(v))}%'

    def _play_preview(self, set_name):
        clips = self.sounds.get(set_name)
        if not clips:
            return
        try:
            if self._preview_player:
                self._preview_player.pause()
        except Exception:
            pass
        try:
            clip_key = random.choice(list(clips.keys()))
            src = clips[clip_key]
            player = src.play()
            player.volume = float(self.sfx_volume)
            self._preview_player = player
            self._last_preview = f'Previewing: {_format_pack_name(set_name)} ({clip_key}) at {int(round(self.sfx_volume * 100))}%'
            self._dirty = True
        except Exception as e:
            self._set_status(f'Could not play sample: {e}', is_error=True)

    # --- Shared body & tab builders ---

    def _build_body(self, ui, P, content_rect, footer_rect):
        sc = ui.sc
        x0, y0, cw, ch = content_rect
        y = y0 + ch

        # Shared Live Mode Summary Banner
        bh = sc(46)
        y -= bh
        valid = bool(self.newmode)
        bg = P['accent_soft'] if valid else P['danger_soft']
        bar = P['accent'] if valid else P['danger']
        ui.brect(x0, y, cw, bh, bg, P['hairline'], self.g_ctrl)
        ui.rect(x0, y, sc(4), bh, bar, self.g_ctrl_top)
        if valid:
            v_str = ' V.' if self.vals['variable'] else ''
            title = f'{self.mode.long_mode_names[self.newmode]}{v_str} N-Back'
        else:
            title = 'Invalid modality combination'
        ui.label(truncate(title, 52), x0 + sc(14), y + bh * 0.68, size=11, bold=True,
                 color=P['text'] if valid else P['danger'])
        sub_txt = f'{self._active_keys_preview()}   |   Lures: {self._lure_str()}'
        ui.label(truncate(sub_txt, 82), x0 + sc(14), y + bh * 0.27,
                 size=8.3, color=P['text_secondary'])

        tab_rect = (x0, y0, cw, y - sc(12) - y0)
        if self.active_tab == 'mode':
            self._build_mode_tab(ui, P, tab_rect)
        elif self.active_tab == 'visual':
            self._build_visual_tab(ui, P, tab_rect)
        else:
            self._build_audio_tab(ui, P, tab_rect)

        # Footer
        fx, fy, fw, fh = footer_rect
        bh_f = sc(34)
        by_f = fy + (fh - bh_f) // 2
        if self.status_msg:
            ui.label(truncate(self.status_msg, 46), fx, fy + fh / 2, size=8.5,
                     color=P['danger'] if self.status_is_error else P['ok'])
        elif self.active_tab == 'audio' and self._last_preview:
            ui.label(truncate(self._last_preview, 46), fx, fy + fh / 2, size=8.5, color=P['accent'])
        else:
            ui.label('Tab / C I S: Switch tab  ·  Apply (Enter) saves to config.ini',
                     fx, fy + fh / 2, size=8.3, color=P['text_muted'])
        self._draw_button(ui, P, (fx + fw - sc(224), by_f, sc(102), bh_f), 'Cancel (Esc)', '_cancel')
        self._draw_button(ui, P, (fx + fw - sc(112), by_f, sc(112), bh_f), 'Apply (Enter)', '_apply',
                          style='accent', enabled=valid)

    def _build_mode_tab(self, ui, P, rect):
        sc = ui.sc
        x0, y0, cw, ch = rect
        y = y0 + ch

        # 1. Classic Presets (5 cards)
        ui.label('CLASSIC PRESETS', x0, y - sc(6), size=8.2, bold=True, color=P['text_muted'])
        y -= sc(18)
        cur_preset = self._matching_preset()
        p_gap = sc(8)
        p_w = (cw - (len(self.PRESETS) - 1) * p_gap) // len(self.PRESETS)
        p_h = sc(46)
        y -= p_h
        for idx, (pid, pname, pdesc, _) in enumerate(self.PRESETS):
            px = x0 + idx * (p_w + p_gap)
            active = (cur_preset == pid)
            aid = f'preset:{pid}'
            hov = (self.hover_id == aid)
            bg = P['surface_active'] if active else (P['surface_hover'] if hov else P['bg'])
            bd = P['accent'] if active else (P['border'] if hov else P['hairline'])
            ui.brect(px, y, p_w, p_h, bg, bd, self.g_ctrl, border=2 if active else 1)
            ui.label(pname, px + sc(10), y + p_h * 0.66, size=9.8, bold=True,
                     color=P['accent'] if active else P['text'])
            ui.label(truncate(pdesc, 16), px + sc(10), y + p_h * 0.28, size=7.8, color=P['text_muted'])
            self._add_hit((px, y, p_w, p_h), aid, pid)

        # 2. Training Difficulty (First-class Lures + Self-Paced + Variable)
        y -= sc(16)
        ui.label('TRAINING DIFFICULTY', x0, y - sc(4), size=8.2, bold=True, color=P['text_muted'])
        y -= sc(16)
        row_h = sc(66)
        y -= row_h

        # Left card: Lures (Interference)
        tog_w = sc(218)
        lure_w = cw - tog_w - sc(12)
        ui.brect(x0, y, lure_w, row_h, P['bg'], P['border'], self.g_ctrl)
        ui.label(f'Lures (Interference): {self._lure_str()}', x0 + sc(12), y + row_h - sc(16),
                 size=9.2, bold=True, color=P['text'])
        ui.label('Near-miss distractors at N+/-1', x0 + lure_w - sc(12), y + row_h - sc(16),
                 size=7.8, color=P['text_muted'], anchor_x='right')

        # Quick lure pills + fine steppers
        pill_y = y + sc(10)
        pill_h = sc(26)
        cur_inf = self.inf_opts[self.inf_idx]
        step_w = sc(24)
        # Fine < > buttons at right edge
        inc_r = (x0 + lure_w - sc(10) - step_w, pill_y, step_w, pill_h)
        dec_r = (inc_r[0] - step_w - sc(4), pill_y, step_w, pill_h)
        avail_pills_w = dec_r[0] - (x0 + sc(12)) - sc(8)
        p_cnt = len(self.LURE_QUICK)
        pw = max(sc(38), (avail_pills_w - (p_cnt - 1) * sc(4)) // p_cnt)
        lx = x0 + sc(12)
        for qv in self.LURE_QUICK:
            pr = (lx, pill_y, pw, pill_h)
            active = abs(cur_inf - qv) < 1e-6
            aid = f'lure_set:{qv}'
            hov = (self.hover_id == aid)
            ui.brect(*pr, P['accent'] if active else (P['btn_hover'] if hov else P['btn']),
                     P['accent'] if active else P['hairline'], self.g_ctrl_top)
            lbl = f'{int(qv * 100)}%' if (qv * 100) % 1 == 0 else f'{qv * 100:.1f}%'
            ui.label(lbl, pr[0] + pw / 2, pr[1] + pill_h / 2, size=8.2, bold=active,
                     color=P['accent_text'] if active else P['text'], anchor_x='center')
            self._add_hit(pr, aid, qv)
            lx += pw + sc(4)

        for br, txt, aid in ((dec_r, '<', 'inf_dec'), (inc_r, '>', 'inf_inc')):
            ui.brect(*br, P['btn_hover'] if self.hover_id == aid else P['btn'], P['hairline'], self.g_ctrl_top)
            ui.label(txt, br[0] + br[2] / 2, br[1] + br[3] / 2, size=9.2, bold=True, anchor_x='center')
            self._add_hit(br, aid)

        # Right card: Self-Paced + Variable N-Back toggles
        rx = x0 + lure_w + sc(12)
        th = (row_h - sc(6)) // 2
        for idx, (m_key, m_lbl, m_sub) in enumerate((
            ('selfpaced', 'Self-Paced', 'Manual advance'),
            ('variable', 'Variable N', 'Dynamic N/trial'),
        )):
            ty = y + row_h - th if idx == 0 else y
            r = (rx, ty, tog_w, th)
            on = bool(self.vals[m_key])
            aid = f'mod:{m_key}'
            hov = (self.hover_id == aid)
            ui.brect(*r, P['surface_active'] if on else (P['surface_hover'] if hov else P['bg']),
                     P['accent'] if on else P['hairline'], self.g_ctrl)
            ui.label(m_lbl, r[0] + sc(10), r[1] + th / 2, size=8.8, bold=on,
                     color=P['accent'] if on else P['text'])
            # Mini pill badge on right
            bw_p = sc(38)
            bh_p = sc(18)
            pr = (r[0] + r[2] - bw_p - sc(8), r[1] + (th - bh_p) // 2, bw_p, bh_p)
            ui.brect(*pr, P['accent'] if on else P['toggle_off'],
                     P['accent'] if on else P['toggle_off'], self.g_ctrl_top)
            ui.label('ON' if on else 'OFF', pr[0] + bw_p / 2, pr[1] + bh_p / 2,
                     size=7.6, bold=True, color=P['accent_text'], anchor_x='center')
            self._add_hit(r, aid, m_key)

        # 3. Collapsible Custom Modalities & Modifiers Drawer (all 220 modes intact)
        y -= sc(14)
        bar_h = sc(30)
        y -= bar_h
        bar_r = (x0, y, cw, bar_h)
        hov_bar = (self.hover_id == 'toggle_custom')
        ui.brect(*bar_r, P['surface_hover'] if hov_bar else P['surface_subtle'],
                 P['border'] if hov_bar else P['hairline'], self.g_ctrl)
        arrow = 'v' if self.custom_open else '>'
        bar_txt = f'{arrow}  Custom Modalities & Modifiers  (All 220 modes: Crab / Combination / 2x-4x)'
        ui.label(bar_txt, bar_r[0] + sc(12), bar_r[1] + bar_h / 2, size=8.8, bold=True, color=P['text'])
        ui.label('Hide' if self.custom_open else 'Expand', bar_r[0] + cw - sc(12), bar_r[1] + bar_h / 2,
                 size=8.3, color=P['accent'], anchor_x='right')
        self._add_hit(bar_r, 'toggle_custom')

        if not self.custom_open:
            y -= sc(18)
            ui.label('Tip: Click any preset above for instant setup, or expand Custom to combine any modalities.',
                     x0 + sc(4), y, size=8.5, color=P['text_muted'])
            return

        # Expanded custom grid: 3x2 modalities + bottom modifier strip
        y -= sc(8)
        cols = 3
        gap = sc(8)
        tw = (cw - (cols - 1) * gap) // cols
        th_m = sc(34)
        for idx, (m_key, m_name, m_desc) in enumerate(self.MODALITIES):
            r_i, c_i = divmod(idx, cols)
            tx = x0 + c_i * (tw + gap)
            ty = y - (r_i + 1) * th_m - r_i * sc(6)
            active = bool(self.vals[m_key])
            aid = f'mod:{m_key}'
            hov = (self.hover_id == aid)
            ui.brect(tx, ty, tw, th_m,
                     P['surface_active'] if active else (P['surface_hover'] if hov else P['bg']),
                     P['accent'] if active else (P['border'] if hov else P['hairline']),
                     self.g_ctrl, border=2 if active else 1)
            ui.label(m_name, tx + sc(10), ty + th_m / 2, size=9, bold=active,
                     color=P['accent'] if active else P['text'])
            ui.label(m_desc, tx + tw - sc(10), ty + th_m / 2, size=7.8,
                     color=P['text_muted'], anchor_x='right')
            self._add_hit((tx, ty, tw, th_m), aid, m_key)

        y -= (2 * th_m + sc(6) + sc(10))
        mod_h = sc(30)
        y -= mod_h
        if y >= y0:
            # Crab + Combination + Simultaneous 1x..4x + By Color/Image
            cx_m = x0
            for m_key, m_lbl, mw in (('crab', 'Crab Mode', sc(108)), ('combination', 'Combination', sc(116))):
                on = bool(self.vals[m_key])
                aid = f'mod:{m_key}'
                hov = (self.hover_id == aid)
                r = (cx_m, y, mw, mod_h)
                ui.brect(*r, P['accent'] if on else (P['btn_hover'] if hov else P['btn']),
                         P['accent'] if on else P['hairline'], self.g_ctrl)
                ui.label(m_lbl, r[0] + mw / 2, r[1] + mod_h / 2, size=8.5, bold=on,
                         color=P['accent_text'] if on else P['text'], anchor_x='center')
                self._add_hit(r, aid, m_key)
                cx_m += mw + sc(8)

            # Simultaneous 1x..4x
            ui.label('Stimuli:', cx_m + sc(4), y + mod_h / 2, size=8.5, color=P['text_secondary'])
            cx_m += sc(50)
            for mi in range(1, 5):
                r = (cx_m, y, sc(32), mod_h)
                active = (self.multi == mi)
                aid = f'multi:{mi}'
                ui.brect(*r, P['accent'] if active else (P['btn_hover'] if self.hover_id == aid else P['btn']),
                         P['accent'] if active else P['hairline'], self.g_ctrl)
                ui.label(f'{mi}x', r[0] + r[2] / 2, r[1] + mod_h / 2, size=8.5, bold=active,
                         color=P['accent_text'] if active else P['text'], anchor_x='center')
                self._add_hit(r, aid, mi)
                cx_m += sc(35)

            # By: Color / Image (right-aligned)
            img_r = (x0 + cw - sc(50), y, sc(50), mod_h)
            col_r = (img_r[0] - sc(54), y, sc(50), mod_h)
            ui.label('By:', col_r[0] - sc(22), y + mod_h / 2, size=8.5, color=P['text_secondary'])
            for r, mm, lbl in ((col_r, 'color', 'Color'), (img_r, 'image', 'Image')):
                active = (self.multimode == mm)
                aid = f'mm:{mm}'
                ui.brect(*r, P['accent'] if active else (P['btn_hover'] if self.hover_id == aid else P['btn']),
                         P['accent'] if active else P['hairline'], self.g_ctrl)
                ui.label(lbl, r[0] + r[2] / 2, r[1] + mod_h / 2, size=8.3, bold=active,
                         color=P['accent_text'] if active else P['text'], anchor_x='center')
                self._add_hit(r, aid, mm)

    def _build_visual_tab(self, ui, P, rect):
        sc = ui.sc
        x0, y0, cw, ch = rect
        y = y0 + ch

        grid_active = bool(self.vals['position1'] or self.vals['color'] or self.vals['image'] or self.multi > 1)
        img_active = bool(self.vals['image'] or (self.multi > 1 and self.multimode == 'image'))

        # 1. Top Section: Grid & Square Appearance + Live 3x3 Preview
        top_h = sc(106)
        y -= top_h
        prev_w = sc(150)
        ctrl_w = cw - prev_w - sc(12)

        # Left control box
        ui.brect(x0, y, ctrl_w, top_h, P['bg'], P['accent'] if grid_active else P['hairline'], self.g_ctrl)
        ui.circle(x0 + sc(14), y + top_h - sc(16), sc(4), P['ok'] if grid_active else P['border'], self.g_ctrl_top)
        hdr_lbl = 'GRID & SQUARE APPEARANCE  ·  ACTIVE' if grid_active else 'GRID & SQUARE APPEARANCE  ·  UNUSED IN THIS MODE'
        ui.label(hdr_lbl, x0 + sc(24), y + top_h - sc(16), size=8.2, bold=True,
                 color=P['text'] if grid_active else P['text_muted'])

        # Row 1: Square Style [Shaded | Flat Classic] + Animate [ON/OFF]
        r1_y = y + top_h - sc(58)
        bh = sc(28)
        ui.label('Squares:', x0 + sc(12), r1_y + bh / 2, size=8.8, color=P['text_secondary'])
        sx = x0 + sc(66)
        for is_flat, slbl, sw in ((False, 'Shaded', sc(74)), (True, 'Flat Classic', sc(88))):
            sr = (sx, r1_y, sw, bh)
            active = (self.old_style_squares == is_flat)
            aid = f'vis_flat:{int(is_flat)}'
            ui.brect(*sr, P['accent'] if active else (P['btn_hover'] if self.hover_id == aid else P['btn']),
                     P['accent'] if active else P['hairline'], self.g_ctrl_top)
            ui.label(slbl, sr[0] + sw / 2, sr[1] + bh / 2, size=8.5, bold=active,
                     color=P['accent_text'] if active else P['text'], anchor_x='center')
            self._add_hit(sr, aid, is_flat)
            sx += sw + sc(6)

        # Animate toggle on Row 1 right
        an_w = sc(124)
        an_r = (x0 + ctrl_w - an_w - sc(12), r1_y, an_w, bh)
        self._draw_mini_toggle(ui, P, an_r, 'Animate', self.animate_squares, 'vis_toggle:animate_squares', 'animate_squares')

        # Row 2: Gridlines, Crosshair, Feedback
        r2_y = y + sc(12)
        t_gap = sc(8)
        t_w = (ctrl_w - sc(24) - 2 * t_gap) // 3
        for idx, (lbl, attr) in enumerate((
            ('Gridlines', 'gridlines'),
            ('Crosshair', 'crosshairs'),
            ('Feedback', 'show_feedback'),
        )):
            tr = (x0 + sc(12) + idx * (t_w + t_gap), r2_y, t_w, bh)
            self._draw_mini_toggle(ui, P, tr, lbl, getattr(self, attr), f'vis_toggle:{attr}', attr)

        # Right live 3x3 mini-preview card
        px = x0 + ctrl_w + sc(12)
        ui.brect(px, y, prev_w, top_h, P['bg'], P['hairline'], self.g_ctrl)
        ui.label('LIVE PREVIEW', px + prev_w / 2, y + top_h - sc(13), size=7.5, bold=True,
                 color=P['text_muted'], anchor_x='center')
        g_sz = sc(72)
        gx = px + (prev_w - g_sz) // 2
        gy = y + sc(10)
        canvas_bg = (10, 12, 16, 255) if self.dark else (255, 255, 255, 255)
        grid_col = (72, 78, 94, 255) if self.dark else (188, 196, 210, 255)
        ui.brect(gx, gy, g_sz, g_sz, canvas_bg, P['hairline'], self.g_ctrl_top)
        cell = g_sz // 3
        if self.gridlines:
            ui.rect(gx + cell, gy + 2, 1, g_sz - 4, grid_col, self.g_text)
            ui.rect(gx + 2 * cell, gy + 2, 1, g_sz - 4, grid_col, self.g_text)
            ui.rect(gx + 2, gy + cell, g_sz - 4, 1, grid_col, self.g_text)
            ui.rect(gx + 2, gy + 2 * cell, g_sz - 4, 1, grid_col, self.g_text)
        if self.crosshairs:
            cx_g = gx + g_sz // 2
            cy_g = gy + g_sz // 2
            ui.rect(cx_g - sc(5), cy_g, sc(11), 1, grid_col, self.g_text)
            ui.rect(cx_g, cy_g - sc(5), 1, sc(11), grid_col, self.g_text)
        # Sample stimulus square in top-left cell
        sq_pad = sc(4)
        sq_x = gx + sq_pad
        sq_y = gy + 2 * cell + sq_pad
        sq_s = max(6, cell - 2 * sq_pad)
        if self.old_style_squares:
            ui.rect(sq_x, sq_y, sq_s, sq_s, (59, 130, 246, 255), self.g_text)
        else:
            ui.brect(sq_x, sq_y, sq_s, sq_s, (59, 130, 246, 255), (147, 197, 253, 255), self.g_text, border=2)

        # 2. Bottom Section: Image Sprite Packs (Real sprite thumbnails + context header + scroll)
        y -= sc(18)
        ui.circle(x0 + sc(5), y, sc(4), P['ok'] if img_active else P['border'], self.g_ctrl_top)
        img_hdr = (
            'IMAGE SPRITE PACKS   ·   ACTIVE IN CURRENT MODE'
            if img_active
            else 'IMAGE SPRITE PACKS   ·   NOT USED IN THIS MODE (PRE-CONFIGURE)'
        )
        ui.label(img_hdr, x0 + sc(16), y, size=8.2, bold=True,
                 color=P['text'] if img_active else P['text_muted'])

        cols = 2
        gap = sc(12)
        card_w = (cw - gap) // cols
        card_h = sc(96)
        row_pitch = card_h + sc(10)
        y_top = y - sc(12)
        avail_h = max(card_h, y_top - y0)

        total_rows = (len(self.img_packs) + cols - 1) // cols
        vis_rows = max(1, int((avail_h + sc(10)) // row_pitch))
        self._img_vis_rows = vis_rows
        max_scroll = max(0, total_rows - vis_rows)
        self.img_scroll_row = max(0, min(max_scroll, self.img_scroll_row))

        start_idx = self.img_scroll_row * cols
        visible_packs = self.img_packs[start_idx:start_idx + vis_rows * cols]

        if total_rows > vis_rows:
            lo = start_idx + 1
            hi = min(len(self.img_packs), start_idx + len(visible_packs))
            nx_r = (x0 + cw - sc(22), y - sc(10), sc(22), sc(20))
            pr_r = (nx_r[0] - sc(26), y - sc(10), sc(22), sc(20))
            ui.label(f'{lo}-{hi} of {len(self.img_packs)}', pr_r[0] - sc(8), y,
                     size=8, color=P['text_muted'], anchor_x='right')
            for br, txt, aid in ((pr_r, '<', 'img_scroll_up'), (nx_r, '>', 'img_scroll_dn')):
                ui.brect(*br, P['btn_hover'] if self.hover_id == aid else P['btn'], P['hairline'], self.g_ctrl)
                ui.label(txt, br[0] + br[2] / 2, br[1] + br[3] / 2, size=8.5, bold=True, anchor_x='center')
                self._add_hit(br, aid)

        tile_bg = (18, 22, 31, 255) if self.dark else (241, 245, 252, 255)
        for idx, pack in enumerate(visible_packs):
            r_i, c_i = divmod(idx, cols)
            cx = x0 + c_i * (card_w + gap)
            cy = y_top - (r_i + 1) * card_h - r_i * sc(10)
            if cy < y0 - 2:
                break
            checked = pack in self.img_selected
            aid = f'img:{pack}'
            hov = (self.hover_id == aid)
            bg = (P['surface_active'] if img_active else P['surface_subtle']) if checked else (
                P['surface_hover'] if hov else P['bg']
            )
            bd = (P['accent'] if img_active else P['border']) if checked else (
                P['border'] if hov else P['hairline']
            )
            ui.brect(cx, cy, card_w, card_h, bg, bd, self.g_ctrl, border=2 if (checked and img_active) else 1)

            n_imgs = len(self.sprite_paths.get(pack, []))
            t_col = (P['accent'] if img_active else P['text']) if checked else (
                P['text'] if img_active else P['text_secondary']
            )
            ui.label(truncate(_format_pack_name(pack), 22), cx + sc(12), cy + card_h - sc(17),
                     size=9.5, bold=checked, color=t_col)
            ui.label(f'{n_imgs} sprites', cx + card_w - sc(32), cy + card_h - sc(17),
                     size=8, color=P['text_muted'], anchor_x='right')

            bsz = sc(15)
            bx = cx + card_w - bsz - sc(10)
            by = cy + card_h - bsz - sc(10)
            ui.brect(bx, by, bsz, bsz, P['accent'] if checked else P['input_bg'],
                     P['accent'] if checked else P['border'], self.g_ctrl_top)
            if checked:
                ui.label('v', bx + bsz / 2, by + bsz / 2, size=8, bold=True,
                         color=P['accent_text'], anchor_x='center')

            # Real scaled sprite thumbnails (4 per pack!)
            thumb_sz = sc(42)
            tx = cx + sc(12)
            ty = cy + sc(10)
            if img_active:
                tint = (147, 197, 253) if (self.dark and checked) else (
                    (180, 190, 208) if self.dark else (
                        (37, 99, 235) if checked else (71, 85, 105)
                    )
                )
            else:
                tint = (130, 140, 160) if self.dark else (110, 122, 142)
            for img in self._thumb_images.get(pack, [])[:4]:
                ui.brect(tx, ty, thumb_sz, thumb_sz, tile_bg, P['hairline'], self.g_ctrl_top)
                spr = pyglet.sprite.Sprite(img, batch=self.batch, group=self.g_text)
                spr.color = tint
                max_dim = max(1, img.width, img.height)
                s = (thumb_sz - sc(10)) / float(max_dim)
                spr.scale = s
                spr.x = int(round(tx + (thumb_sz - img.width * s) / 2.0))
                spr.y = int(round(ty + (thumb_sz - img.height * s) / 2.0))
                self._objects.append(spr)
                tx += thumb_sz + sc(10)

            self._add_hit((cx, cy, card_w, card_h), aid, pack)

    def _build_audio_tab(self, ui, P, rect):
        sc = ui.sc
        x0, y0, cw, ch = rect
        y = y0 + ch

        # 1. Top Strip: Live Volume & Reward Audio Controls
        ui.label('VOLUME & REWARD AUDIO', x0, y - sc(6), size=8.2, bold=True, color=P['text_muted'])
        y -= sc(18)
        bar_h = sc(44)
        y -= bar_h
        ui.brect(x0, y, cw, bar_h, P['bg'], P['hairline'], self.g_ctrl)

        inner_y = y + sc(8)
        inner_h = bar_h - sc(16)
        # 4 compact controls across cw: [SFX Vol] [Music ON/OFF] [Music Vol] [Applause ON/OFF]
        gap = sc(10)
        vol_w = sc(176)
        tog_w = (cw - sc(24) - 2 * vol_w - 3 * gap) // 2
        cx = x0 + sc(12)

        # SFX Volume stepper
        self._draw_mini_stepper(ui, P, (cx, inner_y, vol_w, inner_h), 'SFX Vol',
                                f'{int(round(self.sfx_volume * 100))}%', 'sfx_dec', 'sfx_inc')
        cx += vol_w + gap

        # Reward Music toggle
        self._draw_mini_toggle(ui, P, (cx, inner_y, tog_w, inner_h), 'Music',
                               self.use_music, 'aud_toggle:use_music', 'use_music')
        cx += tog_w + gap

        # Music Volume stepper
        self._draw_mini_stepper(ui, P, (cx, inner_y, vol_w, inner_h), 'Music Vol',
                                f'{int(round(self.music_volume * 100))}%', 'mus_dec', 'mus_inc',
                                dimmed=(not self.use_music))
        cx += vol_w + gap

        # Applause toggle
        self._draw_mini_toggle(ui, P, (cx, inner_y, tog_w, inner_h), 'Applause',
                               self.use_applause, 'aud_toggle:use_applause', 'use_applause')

        # 2. Dual-Channel Sound Packs with Context-Aware Badges & Play Preview
        y -= sc(16)
        col_gap = sc(18)
        col_w = (cw - col_gap) // 2
        ch1_active = bool(self.vals['audio'])
        ch2_active = bool(self.vals['audio2'])

        for col_idx, (ch_num, title, active_ch, badge_txt, sel_set, cur_pan) in enumerate((
            (1, 'AUDIO CHANNEL 1', ch1_active, 'ACTIVE' if ch1_active else 'UNUSED', self.sel1, self.chan1),
            (2, 'AUDIO CHANNEL 2', ch2_active, 'ACTIVE' if ch2_active else 'DUAL AUDIO ONLY', self.sel2, self.chan2),
        )):
            ccx = x0 + col_idx * (col_w + col_gap)
            cy = y
            ui.circle(ccx + sc(5), cy, sc(4), P['ok'] if active_ch else P['border'], self.g_ctrl_top)
            ui.label(title, ccx + sc(15), cy, size=8.3, bold=True,
                     color=P['text'] if active_ch else P['text_muted'])
            ui.label(badge_txt, ccx + col_w, cy, size=7.8, bold=active_ch,
                     color=P['ok'] if active_ch else P['text_muted'], anchor_x='right')

            # Stereo Pan selector
            cy -= sc(32)
            ui.label('Pan:', ccx, cy + sc(12), size=8.3, color=P['text_secondary'])
            px = ccx + sc(32)
            pw = (col_w - sc(32) - sc(8)) // 3
            for pan_val, pan_lbl in (('left', 'Left'), ('center', 'Center'), ('right', 'Right')):
                pr = (px, cy, pw, sc(24))
                active = (cur_pan == pan_val)
                aid = f'pan:{ch_num}:{pan_val}'
                ui.brect(*pr, P['accent'] if active else (P['btn_hover'] if self.hover_id == aid else P['btn']),
                         P['accent'] if active else P['hairline'], self.g_ctrl)
                ui.label(pan_lbl, pr[0] + pw / 2, pr[1] + pr[3] / 2, size=8.2, bold=active,
                         color=P['accent_text'] if active else P['text'], anchor_x='center')
                self._add_hit(pr, aid, (ch_num, pan_val))
                px += pw + sc(4)

            cy -= sc(10)
            rh = sc(35)
            avail_h = max(rh, cy - y0)
            vis_rows = max(1, int(avail_h // rh))
            self._snd_vis_rows = vis_rows
            max_scroll = max(0, len(self.all_sound_sets) - vis_rows)
            self.snd_scroll_offset = max(0, min(max_scroll, self.snd_scroll_offset))

            for sname in self.all_sound_sets[self.snd_scroll_offset:self.snd_scroll_offset + vis_rows]:
                cy -= rh
                checked = sname in sel_set
                aid = f'snd:{ch_num}:{sname}'
                prev_id = f'play:{ch_num}:{sname}'
                row_r = (ccx, cy + sc(2), col_w, rh - sc(5))
                hov = (self.hover_id == aid)
                bg = (P['surface_active'] if active_ch else P['surface_subtle']) if checked else (
                    P['surface_hover'] if hov else P['bg']
                )
                bd = (P['accent'] if active_ch else P['border']) if checked else (
                    P['border'] if hov else P['hairline']
                )
                ui.brect(*row_r, bg, bd, self.g_ctrl)

                bsz = sc(14)
                bx = row_r[0] + sc(10)
                by = row_r[1] + (row_r[3] - bsz) // 2
                ui.brect(bx, by, bsz, bsz, P['accent'] if checked else P['input_bg'],
                         P['accent'] if checked else P['border'], self.g_ctrl_top)
                if checked:
                    ui.label('v', bx + bsz / 2, by + bsz / 2, size=8, bold=True,
                             color=P['accent_text'], anchor_x='center')

                lbl_col = P['text'] if active_ch else P['text_secondary']
                ui.label(truncate(_format_pack_name(sname), 16), row_r[0] + sc(31),
                         row_r[1] + row_r[3] / 2, size=9, bold=checked, color=lbl_col)

                play_w = sc(52)
                play_r = (row_r[0] + row_r[2] - play_w - sc(4), row_r[1] + sc(4), play_w, row_r[3] - sc(8))
                tog_r = (row_r[0], row_r[1], row_r[2] - play_w - sc(8), row_r[3])
                self._add_hit(tog_r, aid, (ch_num, sname))

                phov = (self.hover_id == prev_id)
                ui.brect(*play_r, P['btn_hover'] if phov else P['btn'], P['border'] if phov else P['hairline'],
                         self.g_ctrl_top)
                ui.label('Play', play_r[0] + play_w / 2, play_r[1] + play_r[3] / 2,
                         size=8.2, color=P['accent'] if phov else P['text_secondary'], anchor_x='center')
                self._add_hit(play_r, prev_id, sname)

    def _draw_mini_toggle(self, ui, P, rect, label_txt, on, aid, payload):
        sc = ui.sc
        hov = (self.hover_id == aid)
        ui.brect(*rect, P['surface_active'] if on else (P['surface_hover'] if hov else P['btn']),
                 P['accent'] if on else (P['border'] if hov else P['hairline']), self.g_ctrl_top)
        ui.label(label_txt, rect[0] + sc(9), rect[1] + rect[3] / 2, size=8.4, bold=on,
                 color=P['accent'] if on else P['text'])
        ui.label('ON' if on else 'OFF', rect[0] + rect[2] - sc(9), rect[1] + rect[3] / 2,
                 size=7.8, bold=True, color=P['accent'] if on else P['text_muted'], anchor_x='right')
        self._add_hit(rect, aid, payload)

    def _draw_mini_stepper(self, ui, P, rect, label_txt, val_txt, dec_id, inc_id, dimmed=False):
        sc = ui.sc
        x, y, w, h = rect
        ui.label(label_txt, x, y + h / 2, size=8.4, color=P['text_muted'] if dimmed else P['text_secondary'])
        bw = sc(22)
        vw = sc(44)
        inc_r = (x + w - bw, y, bw, h)
        val_r = (inc_r[0] - vw - 2, y, vw, h)
        dec_r = (val_r[0] - bw - 2, y, bw, h)
        for br, txt, aid in ((dec_r, '-', dec_id), (inc_r, '+', inc_id)):
            ui.brect(*br, P['btn_hover'] if self.hover_id == aid else P['btn'], P['hairline'], self.g_ctrl_top)
            ui.label(txt, br[0] + bw / 2, br[1] + h / 2, size=9.5, bold=True,
                     color=P['text_muted'] if dimmed else P['text'], anchor_x='center')
            self._add_hit(br, aid)
        ui.brect(*val_r, P['input_bg'], P['hairline'], self.g_ctrl_top)
        ui.label(val_txt, val_r[0] + vw / 2, val_r[1] + h / 2, size=8.3, bold=True,
                 color=P['text_muted'] if dimmed else P['text'], anchor_x='center')

    # --- Event & action handling ---

    def _handle_action(self, action_id, payload):
        if action_id.startswith('tab:'):
            self.active_tab = payload
            self._dirty = True
        elif action_id.startswith('preset:'):
            self._apply_preset(payload)
        elif action_id == 'toggle_custom':
            self.custom_open = not self.custom_open
            self._dirty = True
        elif action_id.startswith('mod:'):
            self._toggle_option(payload)
        elif action_id.startswith('multi:'):
            self._set_multi(payload)
        elif action_id.startswith('mm:'):
            self._set_multimode(payload)
        elif action_id.startswith('lure_set:'):
            if payload in self.inf_opts:
                self.inf_idx = self.inf_opts.index(payload)
                self._dirty = True
        elif action_id == 'inf_dec':
            self.inf_idx = (self.inf_idx - 1) % len(self.inf_opts)
            self._dirty = True
        elif action_id == 'inf_inc':
            self.inf_idx = (self.inf_idx + 1) % len(self.inf_opts)
            self._dirty = True
        elif action_id.startswith('vis_flat:'):
            self.old_style_squares = bool(payload)
            self._dirty = True
        elif action_id.startswith('vis_toggle:'):
            setattr(self, payload, not bool(getattr(self, payload)))
            self._dirty = True
        elif action_id == 'img_scroll_up':
            self.img_scroll_row = max(0, self.img_scroll_row - 1)
            self._dirty = True
        elif action_id == 'img_scroll_dn':
            total_rows = (len(self.img_packs) + 1) // 2
            self.img_scroll_row = min(max(0, total_rows - self._img_vis_rows), self.img_scroll_row + 1)
            self._dirty = True
        elif action_id.startswith('img:'):
            if payload in self.img_selected:
                if len(self.img_selected) > 1:
                    self.img_selected.remove(payload)
            else:
                self.img_selected.add(payload)
            self._dirty = True
        elif action_id == 'sfx_dec':
            self.sfx_volume = round(max(0.0, self.sfx_volume - 0.1), 2)
            self._dirty = True
        elif action_id == 'sfx_inc':
            self.sfx_volume = round(min(1.0, self.sfx_volume + 0.1), 2)
            self._dirty = True
        elif action_id == 'mus_dec':
            self.music_volume = round(max(0.0, self.music_volume - 0.1), 2)
            self._dirty = True
        elif action_id == 'mus_inc':
            self.music_volume = round(min(1.0, self.music_volume + 0.1), 2)
            self._dirty = True
        elif action_id.startswith('aud_toggle:'):
            setattr(self, payload, not bool(getattr(self, payload)))
            self._dirty = True
        elif action_id.startswith('pan:'):
            ch_num, val = payload
            if ch_num == 1:
                self.chan1 = val
            else:
                self.chan2 = val
            self._dirty = True
        elif action_id.startswith('snd:'):
            ch_num, sname = payload
            target = self.sel1 if ch_num == 1 else self.sel2
            if sname in target:
                if len(target) > 1:
                    target.remove(sname)
            else:
                target.add(sname)
            self._dirty = True
        elif action_id.startswith('play:'):
            self._play_preview(payload)

    def on_key_press(self, symbol, modifiers):
        if symbol == key.TAB:
            tab_ids = [t[0] for t in self.TABS]
            step = -1 if (modifiers & key.MOD_SHIFT) else 1
            self.active_tab = tab_ids[(tab_ids.index(self.active_tab) + step) % len(tab_ids)]
            self._dirty = True
            return pyglet.event.EVENT_HANDLED
        tab_keys = {key.C: 'mode', key.I: 'visual', key.S: 'audio'}
        if symbol in tab_keys and not (modifiers & (key.MOD_CTRL | key.MOD_COMMAND | key.MOD_ALT)):
            self.active_tab = tab_keys[symbol]
            self._dirty = True
            return pyglet.event.EVENT_HANDLED
        return super().on_key_press(symbol, modifiers)

    def on_mouse_scroll(self, x, y, scroll_x, scroll_y):
        delta = -1 if scroll_y > 0 else 1
        if self.active_tab == 'visual':
            total_rows = (len(self.img_packs) + 1) // 2
            max_scroll = max(0, total_rows - self._img_vis_rows)
            if max_scroll > 0:
                self.img_scroll_row = max(0, min(max_scroll, self.img_scroll_row + delta))
                self._dirty = True
        elif self.active_tab == 'audio':
            max_scroll = max(0, len(self.all_sound_sets) - self._snd_vis_rows)
            if max_scroll > 0:
                self.snd_scroll_offset = max(0, min(max_scroll, self.snd_scroll_offset + delta))
                self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def close(self):
        if self._preview_player:
            try:
                self._preview_player.pause()
            except Exception:
                pass
            self._preview_player = None
        super().close()

    def _on_apply(self):
        self._calc_mode()
        if not self.newmode:
            return
        # Mode & difficulty
        self.cfg.VARIABLE_NBACK = int(bool(self.vals['variable']))
        self.cfg.MULTI_MODE = self.multimode
        self.cfg.CHANCE_OF_INTERFERENCE = self.inf_opts[self.inf_idx]
        self.cfg.DEFAULT_CHANCE_OF_INTERFERENCE = float(self.inf_opts[self.inf_idx])
        self.mode.mode = self.newmode

        # Visual appearance & image packs
        self.cfg.OLD_STYLE_SQUARES = bool(self.old_style_squares)
        self.cfg.GRIDLINES = bool(self.gridlines)
        self.cfg.CROSSHAIRS = bool(self.crosshairs)
        self.cfg.ANIMATE_SQUARES = bool(self.animate_squares)
        self.cfg.SHOW_FEEDBACK = bool(self.show_feedback)
        chosen_imgs = [p for p in self.img_packs if p in self.img_selected] or self.img_packs[:1]
        self.cfg.IMAGE_SETS[:] = chosen_imgs

        # Audio volume & sound sets
        self.cfg.SFX_VOLUME = float(self.sfx_volume)
        self.cfg.MUSIC_VOLUME = float(self.music_volume)
        self.cfg.USE_MUSIC = bool(self.use_music)
        self.cfg.USE_APPLAUSE = bool(self.use_applause)
        self.cfg.AUDIO1_SETS = [k for k in self.all_sound_sets if k in self.sel1] or self.all_sound_sets[:1]
        self.cfg.AUDIO2_SETS = [k for k in self.all_sound_sets if k in self.sel2] or self.all_sound_sets[:1]
        self.cfg.CHANNEL_AUDIO1 = self.chan1
        self.cfg.CHANNEL_AUDIO2 = self.chan2

        self.close()
        if self.on_apply_callback:
            self.on_apply_callback()


# ---------------------------------------------------------------------------
# 2. User Profile Dialog (switch existing or create new inline)
# ---------------------------------------------------------------------------

_SAFE_USER_RE = re.compile(r'^[A-Za-z0-9_ ]+$')


class UserProfileDialog(OverlayDialog):
    """Profile switcher with per-profile session counts and inline New Profile creation."""

    def __init__(self, window, users, current_user, data_dir, on_select_user, dark=False):
        self.users = list(users)
        self.current_user = current_user
        self.selected_user = current_user if current_user in self.users else (self.users[0] if self.users else 'default')
        self.data_dir = data_dir
        self.on_select_user = on_select_user

        self.input_focused = False
        self.new_user_buf = ''
        self.scroll_offset = 0
        self._visible_rows = 7
        self.session_counts = {}
        for u in self.users:
            self.session_counts[u] = self._count_sessions(u)

        super().__init__(
            window, dark=dark,
            title='User Profiles',
            subtitle='Each profile stores its own settings (config.ini) and training history.',
        )

    def _count_sessions(self, username):
        fname = 'stats.txt' if username.lower() == 'default' else f'{username}-stats.txt'
        path = os.path.join(self.data_dir, fname)
        if not os.path.isfile(path):
            return 0
        try:
            with open(path, 'r', encoding='utf-8', errors='replace') as f:
                return sum(1 for line in f if line.strip())
        except Exception:
            return 0

    def _dialog_size(self, w, h, sc):
        rows = clamp(len(self.users), 2, 7)
        est_h = sc(245) + rows * sc(44)
        return min(sc(520), w - 48), min(est_h, h - 48)

    def _build_body(self, ui, P, content_rect, footer_rect):
        sc = ui.sc
        x0, y0, cw, ch = content_rect
        y = y0 + ch - sc(6)

        ui.label('PROFILES', x0, y, size=8.5, bold=True, color=P['text_muted'])
        rh = sc(42)
        list_bottom = y0 + sc(96)
        avail_h = max(rh, (y - sc(12)) - list_bottom)
        vis_rows = max(1, int(avail_h // rh))
        self._visible_rows = vis_rows
        max_scroll = max(0, len(self.users) - vis_rows)
        self.scroll_offset = max(0, min(max_scroll, self.scroll_offset))
        if len(self.users) > vis_rows:
            lo = self.scroll_offset + 1
            hi = min(len(self.users), self.scroll_offset + vis_rows)
            ui.label(f'Scroll ({lo}-{hi} of {len(self.users)})', x0 + cw, y,
                     size=8, color=P['text_muted'], anchor_x='right')
        y -= sc(12)

        for u in self.users[self.scroll_offset:self.scroll_offset + vis_rows]:
            y -= rh
            r = (x0, y + sc(3), cw, rh - sc(6))
            is_sel = (u == self.selected_user) and not self.input_focused
            is_cur = (u == self.current_user)
            aid = f'usr:{u}'
            hov = (self.hover_id == aid)
            bg = P['surface_active'] if is_sel else (P['surface_hover'] if hov else P['bg'])
            bd = P['accent'] if is_sel else (P['border'] if hov else P['hairline'])
            ui.brect(*r, bg, bd, self.g_ctrl, border=2 if is_sel else 1)

            ui.label(truncate(u, 24), r[0] + sc(14), r[1] + r[3] / 2, size=10.5,
                     bold=(is_sel or is_cur), color=P['accent'] if is_sel else P['text'])

            cnt = self.session_counts.get(u, 0)
            s_word = 'session' if cnt == 1 else 'sessions'
            meta = f'{cnt} {s_word}'
            if is_cur:
                meta = f'Active   ·   {meta}'
            ui.label(meta, r[0] + r[2] - sc(14), r[1] + r[3] / 2, size=8.5,
                     color=P['ok'] if is_cur else P['text_muted'], anchor_x='right')
            self._add_hit(r, aid, u)

        # Inline Create New Profile section at bottom of content
        ny = y0 + sc(54)
        ui.rect(x0, ny + sc(26), cw, 1, P['hairline'], self.g_ctrl)
        ui.label('CREATE NEW PROFILE', x0, ny + sc(12), size=8.5, bold=True, color=P['text_muted'])

        inp_h = sc(34)
        inp_y = y0 + sc(10)
        btn_w = sc(124)
        inp_w = cw - btn_w - sc(10)
        inp_r = (x0, inp_y, inp_w, inp_h)
        ibd = P['accent'] if self.input_focused else P['border']
        ui.brect(*inp_r, P['input_bg'], ibd, self.g_ctrl, border=2 if self.input_focused else 1)
        if self.new_user_buf or self.input_focused:
            cursor = '|' if self.input_focused else ''
            ui.label(truncate(self.new_user_buf + cursor, 26), inp_r[0] + sc(10),
                     inp_r[1] + inp_h / 2, size=10, color=P['text'])
        else:
            ui.label('Type new profile name...', inp_r[0] + sc(10),
                     inp_r[1] + inp_h / 2, size=9.5, color=P['text_muted'])
        self._add_hit(inp_r, 'focus_input')

        create_r = (x0 + inp_w + sc(10), inp_y, btn_w, inp_h)
        self._draw_button(ui, P, create_r, 'Create & Switch', 'create_user',
                          style='accent', enabled=bool(self.new_user_buf.strip()))

        # Footer
        fx, fy, fw, fh = footer_rect
        bh_f = sc(34)
        by_f = fy + (fh - bh_f) // 2
        if self.status_msg:
            ui.label(truncate(self.status_msg, 38), fx, fy + fh / 2, size=8.5,
                     color=P['danger'] if self.status_is_error else P['ok'])
        self._draw_button(ui, P, (fx + fw - sc(224), by_f, sc(102), bh_f), 'Cancel (Esc)', '_cancel')
        self._draw_button(ui, P, (fx + fw - sc(112), by_f, sc(112), bh_f), 'Switch Profile', '_apply', style='accent')

    def _try_create_user(self):
        name = self.new_user_buf.strip()
        if not name:
            self._set_status('Profile name cannot be empty.', is_error=True)
            return
        if name.lower() == 'readme':
            self._set_status('"Readme" is reserved.', is_error=True)
            return
        if '-' in name or not _SAFE_USER_RE.match(name):
            self._set_status('Use letters, digits, spaces, or _ (no hyphens).', is_error=True)
            return
        for existing in self.users:
            if existing.lower() == name.lower():
                name = existing
                break
        self.close()
        if self.on_select_user:
            self.on_select_user(name)

    def _handle_action(self, action_id, payload):
        if action_id.startswith('usr:'):
            self.input_focused = False
            self.selected_user = payload
            self._set_status('')
            self._dirty = True
        elif action_id == 'focus_input':
            self.input_focused = True
            self._set_status('')
            self._dirty = True
        elif action_id == 'create_user':
            self._try_create_user()

    def _on_apply(self):
        if self.input_focused and self.new_user_buf.strip():
            self._try_create_user()
            return
        target = self.selected_user
        self.close()
        if self.on_select_user and target != self.current_user:
            self.on_select_user(target)

    def on_key_press(self, symbol, modifiers):
        if self.input_focused:
            if symbol == key.ESCAPE:
                self.input_focused = False
                self._dirty = True
            elif symbol in (key.RETURN, key.ENTER):
                self._try_create_user()
            return pyglet.event.EVENT_HANDLED
        return super().on_key_press(symbol, modifiers)

    def on_text_motion(self, motion):
        if self.input_focused:
            if motion == key.MOTION_BACKSPACE:
                self.new_user_buf = self.new_user_buf[:-1]
                self._set_status('')
                self._dirty = True
            return pyglet.event.EVENT_HANDLED
        if motion == key.MOTION_UP and self.users:
            idx = self.users.index(self.selected_user) if self.selected_user in self.users else 0
            new_idx = (idx - 1) % len(self.users)
            self.selected_user = self.users[new_idx]
            if new_idx < self.scroll_offset:
                self.scroll_offset = new_idx
            elif new_idx >= self.scroll_offset + self._visible_rows:
                self.scroll_offset = max(0, new_idx - self._visible_rows + 1)
            self._dirty = True
            return pyglet.event.EVENT_HANDLED
        if motion == key.MOTION_DOWN and self.users:
            idx = self.users.index(self.selected_user) if self.selected_user in self.users else 0
            new_idx = (idx + 1) % len(self.users)
            self.selected_user = self.users[new_idx]
            if new_idx < self.scroll_offset:
                self.scroll_offset = new_idx
            elif new_idx >= self.scroll_offset + self._visible_rows:
                self.scroll_offset = max(0, new_idx - self._visible_rows + 1)
            self._dirty = True
            return pyglet.event.EVENT_HANDLED
        return pyglet.event.EVENT_HANDLED

    def on_mouse_scroll(self, x, y, scroll_x, scroll_y):
        max_scroll = max(0, len(self.users) - self._visible_rows)
        if max_scroll > 0:
            delta = -1 if scroll_y > 0 else 1
            self.scroll_offset = max(0, min(max_scroll, self.scroll_offset + delta))
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_text(self, text):
        if self.input_focused and text:
            clean = ''.join(ch for ch in text if ord(ch) >= 32)
            if clean and len(self.new_user_buf) < 24:
                self.new_user_buf = (self.new_user_buf + clean)[:24]
                self._set_status('')
                self._dirty = True
        return pyglet.event.EVENT_HANDLED
