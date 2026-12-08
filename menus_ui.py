"""
Minimalist Focus Phase 2 dialogs for Brain Workshop:
- GameModeDialog: Visual modality matrix, modifiers, simultaneous/interference selectors,
  live mode title + active keybinding preview, preserving all original compatibility rules.
- SoundSelectDialog: Dual-channel sound set toggles, Left/Center/Right pan selector,
  and one-click audio sample preview.
- ImageSelectDialog: Visual card grid with real scaled sprite thumbnails for every pack.
- UserProfileDialog: Profile switcher with session counts + inline New Profile creation.
"""

import os
import random
import re

import pyglet
from pyglet.graphics import Group
from pyglet.window import key, mouse

from ui_theme import UIBuilder, clamp, get_palette, pt_in, truncate, ui_scale_for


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
    backdrop click-to-close, hover state, and strong reference retention.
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
        ui.label(self.title, cx + sc(24), hdr_y + hdr_h * 0.62, size=14, bold=True, color=P['text'])
        if self.subtitle:
            ui.label(self.subtitle, cx + sc(24), hdr_y + hdr_h * 0.24, size=9, color=P['text_muted'])

        # Close 'x' top-right
        x_sz = sc(28)
        x_r = (cx + cw - x_sz - sc(14), hdr_y + (hdr_h - x_sz) // 2, x_sz, x_sz)
        hov_x = (self.hover_id == '_cancel')
        if hov_x:
            ui.rect(*x_r, P['surface_hover'], self.g_ctrl)
        ui.label('x', x_r[0] + x_sz / 2, x_r[1] + x_sz / 2, size=11,
                 color=P['text'] if hov_x else P['text_muted'], anchor_x='center')
        self._add_hit(x_r, '_cancel')

        # Footer divider
        ftr_h = sc(56)
        ui.rect(cx + 1, cy + ftr_h, cw - 2, 1, P['hairline'], self.g_ctrl)

        content_rect = (cx + sc(24), cy + ftr_h + sc(12), cw - sc(48), ch - hdr_h - ftr_h - sc(24))
        footer_rect = (cx + sc(24), cy, cw - sc(48), ftr_h)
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
# 1. Game Mode Dialog
# ---------------------------------------------------------------------------

class GameModeDialog(OverlayDialog):
    """Visual replacement for GameSelect preserving 100% of Brain Workshop mode rules."""

    MODALITIES = [
        ('position1', 'Position', '3x3 grid location'),
        ('color', 'Color', 'Square color'),
        ('image', 'Image', 'Sprite shape/icon'),
        ('audio', 'Audio 1', 'Spoken sound cue'),
        ('audio2', 'Audio 2', 'Second stereo stream'),
        ('arithmetic', 'Arithmetic', 'Mental math N-Back'),
    ]

    MODIFIERS = [
        ('combination', 'Combination', 'Cross-modal matching'),
        ('variable', 'Variable N-Back', 'N varies per trial'),
        ('crab', 'Crab Mode', 'Reverse order of N'),
        ('selfpaced', 'Self-Paced', 'Manual trial advance'),
    ]

    def __init__(self, window, mode_obj, cfg_obj, on_apply_callback, dark=False):
        self.mode = mode_obj
        self.cfg = cfg_obj
        self.on_apply_callback = on_apply_callback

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

        # Interference options matching original GameSelect
        inf_opts = [i / 8.0 for i in range(0, 9)]
        if cfg_obj.DEFAULT_CHANCE_OF_INTERFERENCE not in inf_opts:
            inf_opts.append(cfg_obj.DEFAULT_CHANCE_OF_INTERFERENCE)
        inf_opts.sort()
        self.inf_opts = inf_opts
        if cfg_obj.CHANCE_OF_INTERFERENCE in inf_opts:
            self.inf_idx = inf_opts.index(cfg_obj.CHANCE_OF_INTERFERENCE)
        else:
            self.inf_idx = min(3, len(inf_opts) - 1)

        self.newmode = mode_obj.mode
        self._calc_mode()

        super().__init__(
            window, dark=dark,
            title='Game Mode',
            subtitle='Combine modalities and modifiers to configure your N-Back task.',
        )

    def _dialog_size(self, w, h, sc):
        return min(sc(660), w - 48), min(sc(570), h - 40)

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
        # Exact compatibility rules from original GameSelect.select()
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
                parts.append('0-9 Arithmetic')
            else:
                kc = self.cfg.get(f'KEY_{m.upper()}')
                if kc is not None:
                    parts.append(f'{_format_key_short(kc)} {pretty.get(m, m)}')
        if self.vals['selfpaced']:
            parts.append(f'{_format_key_short(self.cfg.KEY_ADVANCE)} Advance')
        return 'Keys:  ' + '  ·  '.join(parts)

    def _build_body(self, ui, P, content_rect, footer_rect):
        sc = ui.sc
        x0, y0, cw, ch = content_rect
        y = y0 + ch

        # Live Preview Banner
        bh = sc(58)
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
        ui.label(truncate(title, 48), x0 + sc(16), y + bh * 0.67, size=12, bold=True,
                 color=P['text'] if valid else P['danger'])
        ui.label(truncate(self._active_keys_preview(), 74), x0 + sc(16), y + bh * 0.27,
                 size=8.5, color=P['text_secondary'])

        # Section 1: Modalities (3x2 grid)
        y -= sc(22)
        ui.label('MODALITIES', x0, y, size=8.5, bold=True, color=P['text_muted'])
        y -= sc(10)
        cols = 3
        gap = sc(10)
        tile_w = (cw - (cols - 1) * gap) // cols
        tile_h = sc(50)
        for idx, (m_key, m_name, m_desc) in enumerate(self.MODALITIES):
            r_i, c_i = divmod(idx, cols)
            tx = x0 + c_i * (tile_w + gap)
            ty = y - (r_i + 1) * tile_h - r_i * sc(8)
            active = bool(self.vals[m_key])
            act_id = f'mod:{m_key}'
            hov = (self.hover_id == act_id)
            t_bg = P['surface_active'] if active else (P['surface_hover'] if hov else P['bg'])
            t_bd = P['accent'] if active else (P['border'] if hov else P['hairline'])
            ui.brect(tx, ty, tile_w, tile_h, t_bg, t_bd, self.g_ctrl, border=2 if active else 1)
            ui.label(m_name, tx + sc(12), ty + tile_h * 0.65, size=10, bold=active,
                     color=P['accent'] if active else P['text'])
            ui.label(m_desc, tx + sc(12), ty + tile_h * 0.28, size=8, color=P['text_muted'])
            if active:
                ui.circle(tx + tile_w - sc(14), ty + tile_h * 0.65, sc(4), P['accent'], self.g_ctrl_top)
            self._add_hit((tx, ty, tile_w, tile_h), act_id, m_key)

        y -= (2 * tile_h + sc(8) + sc(22))

        # Section 2: Modifiers (2x2 grid)
        ui.label('MODIFIERS', x0, y, size=8.5, bold=True, color=P['text_muted'])
        y -= sc(10)
        mcols = 2
        mw = (cw - gap) // mcols
        mh = sc(40)
        for idx, (m_key, m_name, m_desc) in enumerate(self.MODIFIERS):
            r_i, c_i = divmod(idx, mcols)
            tx = x0 + c_i * (mw + gap)
            ty = y - (r_i + 1) * mh - r_i * sc(8)
            active = bool(self.vals[m_key])
            act_id = f'mod:{m_key}'
            hov = (self.hover_id == act_id)
            t_bg = P['surface_active'] if active else (P['surface_hover'] if hov else P['bg'])
            t_bd = P['accent'] if active else (P['border'] if hov else P['hairline'])
            ui.brect(tx, ty, mw, mh, t_bg, t_bd, self.g_ctrl, border=2 if active else 1)
            ui.label(m_name, tx + sc(12), ty + mh * 0.64, size=9.5, bold=active,
                     color=P['accent'] if active else P['text'])
            ui.label(m_desc, tx + sc(12), ty + mh * 0.26, size=8, color=P['text_muted'])
            if active:
                ui.circle(tx + mw - sc(14), ty + mh / 2, sc(4), P['accent'], self.g_ctrl_top)
            self._add_hit((tx, ty, mw, mh), act_id, m_key)

        y -= (2 * mh + sc(8) + sc(22))

        # Section 3: Simultaneous & Interference
        ui.label('SIMULTANEOUS & INTERFERENCE', x0, y, size=8.5, bold=True, color=P['text_muted'])
        y -= sc(36)

        # Simultaneous 1x..4x
        ui.label('Stimuli:', x0, y + sc(14), size=9, color=P['text_secondary'])
        sx = x0 + sc(56)
        for mi in range(1, 5):
            r = (sx, y, sc(38), sc(28))
            active = (self.multi == mi)
            aid = f'multi:{mi}'
            ui.brect(*r, P['accent'] if active else (P['btn_hover'] if self.hover_id == aid else P['btn']),
                     P['accent'] if active else P['hairline'], self.g_ctrl)
            ui.label(f'{mi}x', r[0] + r[2] / 2, r[1] + r[3] / 2, size=9, bold=active,
                     color=P['accent_text'] if active else P['text'], anchor_x='center')
            self._add_hit(r, aid, mi)
            sx += sc(42)

        # Differentiated by: Color / Image
        dx = sx + sc(14)
        ui.label('By:', dx, y + sc(14), size=9, color=P['text_secondary'])
        dx += sc(26)
        for mm, lbl in (('color', 'Color'), ('image', 'Image')):
            r = (dx, y, sc(58), sc(28))
            active = (self.multimode == mm)
            aid = f'mm:{mm}'
            ui.brect(*r, P['accent'] if active else (P['btn_hover'] if self.hover_id == aid else P['btn']),
                     P['accent'] if active else P['hairline'], self.g_ctrl)
            ui.label(lbl, r[0] + r[2] / 2, r[1] + r[3] / 2, size=9, bold=active,
                     color=P['accent_text'] if active else P['text'], anchor_x='center')
            self._add_hit(r, aid, mm)
            dx += sc(62)

        # Interference cycler (right-aligned)
        inf_v = self.inf_opts[self.inf_idx]
        inf_str = f'{inf_v * 100:.1f}%'
        ix = x0 + cw
        inc_r = (ix - sc(26), y, sc(26), sc(28))
        val_r = (ix - sc(26) - sc(62) - 2, y, sc(62), sc(28))
        dec_r = (val_r[0] - sc(26) - 2, y, sc(26), sc(28))
        ui.label('Lures:', dec_r[0] - sc(42), y + sc(14), size=9, color=P['text_secondary'])
        ui.brect(*dec_r, P['btn_hover'] if self.hover_id == 'inf_dec' else P['btn'], P['hairline'], self.g_ctrl)
        ui.label('<', dec_r[0] + dec_r[2] / 2, dec_r[1] + dec_r[3] / 2, size=9.5, bold=True, anchor_x='center')
        self._add_hit(dec_r, 'inf_dec')

        ui.brect(*val_r, P['bg'], P['hairline'], self.g_ctrl)
        ui.label(inf_str, val_r[0] + val_r[2] / 2, val_r[1] + val_r[3] / 2, size=9, bold=True, anchor_x='center')

        ui.brect(*inc_r, P['btn_hover'] if self.hover_id == 'inf_inc' else P['btn'], P['hairline'], self.g_ctrl)
        ui.label('>', inc_r[0] + inc_r[2] / 2, inc_r[1] + inc_r[3] / 2, size=9.5, bold=True, anchor_x='center')
        self._add_hit(inc_r, 'inf_inc')

        # Footer
        fx, fy, fw, fh = footer_rect
        bh_f = sc(34)
        by_f = fy + (fh - bh_f) // 2
        self._draw_button(ui, P, (fx + fw - sc(224), by_f, sc(102), bh_f), 'Cancel (Esc)', '_cancel')
        self._draw_button(ui, P, (fx + fw - sc(112), by_f, sc(112), bh_f), 'Apply (Enter)', '_apply',
                          style='accent', enabled=valid)

    def _handle_action(self, action_id, payload):
        if action_id.startswith('mod:'):
            self._toggle_option(payload)
        elif action_id.startswith('multi:'):
            self._set_multi(payload)
        elif action_id.startswith('mm:'):
            self._set_multimode(payload)
        elif action_id == 'inf_dec':
            self.inf_idx = (self.inf_idx - 1) % len(self.inf_opts)
            self._dirty = True
        elif action_id == 'inf_inc':
            self.inf_idx = (self.inf_idx + 1) % len(self.inf_opts)
            self._dirty = True

    def _on_apply(self):
        self._calc_mode()
        if not self.newmode:
            return
        self.cfg.VARIABLE_NBACK = int(bool(self.vals['variable']))
        self.cfg.MULTI_MODE = self.multimode
        self.cfg.CHANCE_OF_INTERFERENCE = self.inf_opts[self.inf_idx]
        self.mode.mode = self.newmode
        self.close()
        if self.on_apply_callback:
            self.on_apply_callback()


# ---------------------------------------------------------------------------
# 2. Sound Select Dialog (with live audio sample preview)
# ---------------------------------------------------------------------------

class SoundSelectDialog(OverlayDialog):
    """Dual-channel sound set selector with stereo channel pan and click-to-preview."""

    def __init__(self, window, resourcepaths, sounds_dict, cfg_obj, on_apply_callback, dark=False):
        self.cfg = cfg_obj
        self.sounds = sounds_dict or {}
        self.on_apply_callback = on_apply_callback

        all_sets = sorted(k for k in resourcepaths.get('sounds', {}).keys() if k != 'operations')
        self.all_sets = all_sets
        self.sel1 = {k for k in all_sets if k in cfg_obj.AUDIO1_SETS} or ({all_sets[0]} if all_sets else set())
        self.sel2 = {k for k in all_sets if k in cfg_obj.AUDIO2_SETS} or ({all_sets[0]} if all_sets else set())
        self.chan1 = cfg_obj.CHANNEL_AUDIO1 if cfg_obj.CHANNEL_AUDIO1 in ('left', 'center', 'right') else 'left'
        self.chan2 = cfg_obj.CHANNEL_AUDIO2 if cfg_obj.CHANNEL_AUDIO2 in ('left', 'center', 'right') else 'right'
        self._preview_player = None
        self._last_preview = ''
        self.scroll_offset = 0
        self._visible_rows = 6

        super().__init__(
            window, dark=dark,
            title='Sound Sets',
            subtitle='Choose audio sets for Channel 1 & Dual Audio (Channel 2). Click Play to audition.',
        )

    def _dialog_size(self, w, h, sc):
        rows = max(4, len(self.all_sets))
        est_h = sc(215) + rows * sc(40)
        return min(sc(660), w - 48), min(est_h, h - 48)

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
            player.volume = float(getattr(self.cfg, 'SFX_VOLUME', 1.0))
            self._preview_player = player
            self._last_preview = f'Previewing: {_format_pack_name(set_name)} ({clip_key})'
            self._dirty = True
        except Exception as e:
            self._set_status(f'Could not play sample: {e}', is_error=True)

    def _build_body(self, ui, P, content_rect, footer_rect):
        sc = ui.sc
        x0, y0, cw, ch = content_rect
        gap = sc(20)
        col_w = (cw - gap) // 2

        for col_idx, (ch_num, title, sel_set, cur_pan) in enumerate((
            (1, 'AUDIO CHANNEL 1', self.sel1, self.chan1),
            (2, 'AUDIO CHANNEL 2 (DUAL AUDIO)', self.sel2, self.chan2),
        )):
            cx = x0 + col_idx * (col_w + gap)
            y = y0 + ch - sc(8)
            ui.label(title, cx, y, size=8.5, bold=True, color=P['text_muted'])

            # Stereo pan selector
            y -= sc(34)
            ui.label('Pan:', cx, y + sc(13), size=8.5, color=P['text_secondary'])
            px = cx + sc(34)
            pw = (col_w - sc(34) - sc(8)) // 3
            for pan_val, pan_lbl in (('left', 'Left'), ('center', 'Center'), ('right', 'Right')):
                pr = (px, y, pw, sc(26))
                active = (cur_pan == pan_val)
                aid = f'pan:{ch_num}:{pan_val}'
                ui.brect(*pr, P['accent'] if active else (P['btn_hover'] if self.hover_id == aid else P['btn']),
                         P['accent'] if active else P['hairline'], self.g_ctrl)
                ui.label(pan_lbl, pr[0] + pw / 2, pr[1] + pr[3] / 2, size=8.5, bold=active,
                         color=P['accent_text'] if active else P['text'], anchor_x='center')
                self._add_hit(pr, aid, (ch_num, pan_val))
                px += pw + sc(4)

            y -= sc(14)
            rh = sc(38)
            avail_h = max(rh, y - (y0 + sc(4)))
            vis_rows = max(1, int(avail_h // rh))
            self._visible_rows = vis_rows
            max_scroll = max(0, len(self.all_sets) - vis_rows)
            self.scroll_offset = max(0, min(max_scroll, self.scroll_offset))
            for sname in self.all_sets[self.scroll_offset:self.scroll_offset + vis_rows]:
                y -= rh
                checked = sname in sel_set
                aid = f'snd:{ch_num}:{sname}'
                prev_id = f'play:{ch_num}:{sname}'
                row_r = (cx, y + sc(3), col_w, rh - sc(6))
                hov = (self.hover_id == aid)
                bg = P['surface_active'] if checked else (P['surface_hover'] if hov else P['bg'])
                bd = P['accent'] if checked else (P['border'] if hov else P['hairline'])
                ui.brect(*row_r, bg, bd, self.g_ctrl)

                # Checkbox
                bsz = sc(15)
                bx = row_r[0] + sc(10)
                by = row_r[1] + (row_r[3] - bsz) // 2
                ui.brect(bx, by, bsz, bsz, P['accent'] if checked else P['input_bg'],
                         P['accent'] if checked else P['border'], self.g_ctrl_top)
                if checked:
                    ui.label('v', bx + bsz / 2, by + bsz / 2, size=8.5, bold=True,
                             color=P['accent_text'], anchor_x='center')

                ui.label(truncate(_format_pack_name(sname), 16), row_r[0] + sc(33),
                         row_r[1] + row_r[3] / 2, size=9.5, bold=checked)

                # Toggle area (excludes Play button on right)
                play_w = sc(54)
                play_r = (row_r[0] + row_r[2] - play_w - sc(4), row_r[1] + sc(4), play_w, row_r[3] - sc(8))
                tog_r = (row_r[0], row_r[1], row_r[2] - play_w - sc(8), row_r[3])
                self._add_hit(tog_r, aid, (ch_num, sname))

                # Play preview button
                phov = (self.hover_id == prev_id)
                ui.brect(*play_r, P['btn_hover'] if phov else P['btn'], P['border'] if phov else P['hairline'],
                         self.g_ctrl_top)
                ui.label('Play', play_r[0] + play_w / 2, play_r[1] + play_r[3] / 2,
                         size=8.5, color=P['accent'] if phov else P['text_secondary'], anchor_x='center')
                self._add_hit(play_r, prev_id, sname)

        # Footer
        fx, fy, fw, fh = footer_rect
        bh_f = sc(34)
        by_f = fy + (fh - bh_f) // 2
        if self._last_preview:
            ui.label(truncate(self._last_preview, 40), fx, fy + fh / 2, size=9, color=P['accent'])
        elif len(self.all_sets) > self._visible_rows:
            lo = self.scroll_offset + 1
            hi = min(len(self.all_sets), self.scroll_offset + self._visible_rows)
            ui.label(f'Scroll to browse ({lo}-{hi} of {len(self.all_sets)})',
                     fx, fy + fh / 2, size=8.5, color=P['text_muted'])
        else:
            ui.label('At least one sound set per channel.', fx, fy + fh / 2, size=8.5, color=P['text_muted'])
        self._draw_button(ui, P, (fx + fw - sc(224), by_f, sc(102), bh_f), 'Cancel (Esc)', '_cancel')
        self._draw_button(ui, P, (fx + fw - sc(112), by_f, sc(112), bh_f), 'Apply (Enter)', '_apply', style='accent')

    def _handle_action(self, action_id, payload):
        if action_id.startswith('pan:'):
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

    def close(self):
        if self._preview_player:
            try:
                self._preview_player.pause()
            except Exception:
                pass
            self._preview_player = None
        super().close()

    def on_mouse_scroll(self, x, y, scroll_x, scroll_y):
        max_scroll = max(0, len(self.all_sets) - self._visible_rows)
        if max_scroll > 0:
            delta = -1 if scroll_y > 0 else 1
            self.scroll_offset = max(0, min(max_scroll, self.scroll_offset + delta))
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def _on_apply(self):
        self.cfg.AUDIO1_SETS = [k for k in self.all_sets if k in self.sel1] or self.all_sets[:1]
        self.cfg.AUDIO2_SETS = [k for k in self.all_sets if k in self.sel2] or self.all_sets[:1]
        self.cfg.CHANNEL_AUDIO1 = self.chan1
        self.cfg.CHANNEL_AUDIO2 = self.chan2
        self.close()
        if self.on_apply_callback:
            self.on_apply_callback()


# ---------------------------------------------------------------------------
# 3. Image Select Dialog (with real sprite thumbnail previews)
# ---------------------------------------------------------------------------

class ImageSelectDialog(OverlayDialog):
    """Visual image-pack selector displaying actual scaled sprite thumbnails."""

    def __init__(self, window, resourcepaths, cfg_obj, on_apply_callback, dark=False):
        self.cfg = cfg_obj
        self.on_apply_callback = on_apply_callback
        self.sprite_paths = resourcepaths.get('sprites', {})
        self.packs = sorted(self.sprite_paths.keys())
        self.selected = {k for k in self.packs if k in cfg_obj.IMAGE_SETS} or (
            {self.packs[0]} if self.packs else set()
        )
        self.scroll_row = 0
        self._visible_rows = 3
        # Preload up to 4 sample images per pack for crisp thumbnails
        self._thumb_images = {}
        for pack in self.packs:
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

        super().__init__(
            window, dark=dark,
            title='Image Sets',
            subtitle='Select sprite packs used in Image N-Back modes.',
        )

    def _dialog_size(self, w, h, sc):
        rows = max(2, (len(self.packs) + 1) // 2)
        est_h = sc(160) + rows * sc(116)
        return min(sc(660), w - 48), min(est_h, h - 48)

    def _build_body(self, ui, P, content_rect, footer_rect):
        sc = ui.sc
        x0, y0, cw, ch = content_rect
        cols = 2
        gap = sc(14)
        card_w = (cw - gap) // cols
        card_h = sc(102)
        row_pitch = card_h + sc(12)
        y_top = y0 + ch

        total_rows = (len(self.packs) + cols - 1) // cols
        vis_rows = max(1, int((ch + sc(12)) // row_pitch))
        self._visible_rows = vis_rows
        max_scroll = max(0, total_rows - vis_rows)
        self.scroll_row = max(0, min(max_scroll, self.scroll_row))

        start_idx = self.scroll_row * cols
        visible_packs = self.packs[start_idx:start_idx + vis_rows * cols]
        for idx, pack in enumerate(visible_packs):
            r_i, c_i = divmod(idx, cols)
            cx = x0 + c_i * (card_w + gap)
            cy = y_top - (r_i + 1) * card_h - r_i * sc(12)
            if cy < y0:
                break
            checked = pack in self.selected
            aid = f'img:{pack}'
            hov = (self.hover_id == aid)
            bg = P['surface_active'] if checked else (P['surface_hover'] if hov else P['bg'])
            bd = P['accent'] if checked else (P['border'] if hov else P['hairline'])
            ui.brect(cx, cy, card_w, card_h, bg, bd, self.g_ctrl, border=2 if checked else 1)

            # Pack title + count + check badge
            n_imgs = len(self.sprite_paths.get(pack, []))
            ui.label(truncate(_format_pack_name(pack), 22), cx + sc(12), cy + card_h - sc(18),
                     size=10, bold=checked, color=P['accent'] if checked else P['text'])
            ui.label(f'{n_imgs} sprites', cx + card_w - sc(32), cy + card_h - sc(18),
                     size=8.5, color=P['text_muted'], anchor_x='right')

            bsz = sc(16)
            bx = cx + card_w - bsz - sc(10)
            by = cy + card_h - bsz - sc(10)
            ui.brect(bx, by, bsz, bsz, P['accent'] if checked else P['input_bg'],
                     P['accent'] if checked else P['border'], self.g_ctrl_top)
            if checked:
                ui.label('v', bx + bsz / 2, by + bsz / 2, size=8.5, bold=True,
                         color=P['accent_text'], anchor_x='center')

            # Thumbnail strip (4 crisp scaled sprites; BW sprites are white alpha masks so tint them!)
            thumb_sz = sc(44)
            tx = cx + sc(12)
            ty = cy + sc(12)
            tile_bg = (18, 22, 31, 255) if self.dark else (241, 245, 252, 255)
            tint = (147, 197, 253) if (self.dark and checked) else (
                (180, 190, 208) if self.dark else (
                    (37, 99, 235) if checked else (71, 85, 105)
                )
            )
            for img in self._thumb_images.get(pack, [])[:4]:
                ui.brect(tx, ty, thumb_sz, thumb_sz, tile_bg, P['hairline'], self.g_ctrl_top)
                spr = pyglet.sprite.Sprite(img, batch=self.batch, group=self.g_text)
                spr.color = tint
                max_dim = max(1, img.width, img.height)
                s = (thumb_sz - sc(10)) / float(max_dim)
                spr.scale = s
                spr.x = tx + (thumb_sz - img.width * s) / 2.0
                spr.y = ty + (thumb_sz - img.height * s) / 2.0
                self._objects.append(spr)
                tx += thumb_sz + sc(10)

            self._add_hit((cx, cy, card_w, card_h), aid, pack)

        # Footer
        fx, fy, fw, fh = footer_rect
        bh_f = sc(34)
        by_f = fy + (fh - bh_f) // 2
        if total_rows > vis_rows:
            lo = start_idx + 1
            hi = min(len(self.packs), start_idx + len(visible_packs))
            ftr_txt = f'{len(self.selected)}/{len(self.packs)} selected  ·  Scroll ({lo}-{hi} of {len(self.packs)})'
        else:
            ftr_txt = f'{len(self.selected)} of {len(self.packs)} packs selected.'
        ui.label(ftr_txt, fx, fy + fh / 2, size=8.5, color=P['text_muted'])
        self._draw_button(ui, P, (fx + fw - sc(224), by_f, sc(102), bh_f), 'Cancel (Esc)', '_cancel')
        self._draw_button(ui, P, (fx + fw - sc(112), by_f, sc(112), bh_f), 'Apply (Enter)', '_apply', style='accent')

    def on_mouse_scroll(self, x, y, scroll_x, scroll_y):
        total_rows = (len(self.packs) + 1) // 2
        max_scroll = max(0, total_rows - self._visible_rows)
        if max_scroll > 0:
            delta = -1 if scroll_y > 0 else 1
            self.scroll_row = max(0, min(max_scroll, self.scroll_row + delta))
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def _handle_action(self, action_id, payload):
        if action_id.startswith('img:'):
            if payload in self.selected:
                if len(self.selected) > 1:
                    self.selected.remove(payload)
            else:
                self.selected.add(payload)
            self._dirty = True

    def _on_apply(self):
        chosen = [p for p in self.packs if p in self.selected] or self.packs[:1]
        self.cfg.IMAGE_SETS[:] = chosen
        self.close()
        if self.on_apply_callback:
            self.on_apply_callback()


# ---------------------------------------------------------------------------
# 4. User Profile Dialog (switch existing or create new inline)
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
        # Match existing profile case-insensitively on Windows to avoid duplicate profiles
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
