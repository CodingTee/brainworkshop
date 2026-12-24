"""
Shared Minimalist Focus theme palette, typography, scaling, and lightweight
Pyglet 2.x UI primitives used across Dashboard and Settings screens.
"""

from pyglet import shapes
import pyglet


FONT_SANS = ['Segoe UI', 'Inter', 'Helvetica Neue', 'Arial', 'Sans']
FONT_MONO = ['Consolas', 'Cascadia Mono', 'Courier New', 'Monospace']


def clamp(v, lo, hi):
    if lo is not None and v < lo:
        v = lo
    if hi is not None and v > hi:
        v = hi
    return v


def pt_in(x, y, rect):
    rx, ry, rw, rh = rect
    return rx <= x <= rx + rw and ry <= y <= ry + rh


def truncate(text, max_chars):
    if len(text) <= max_chars:
        return text
    return text[:max(1, max_chars - 3)] + '...'


def ui_scale_for(width, height, lo=1.0, hi=1.35):
    return clamp(min(width / 912.0, height / 684.0), lo, hi)


def get_palette(dark=False):
    """
    Minimalist Focus palette: generous breathing room, crisp typography,
    whisper-thin hairlines, single refined blue accent, semantic status tones.
    """
    if dark:
        return {
            'bg': (15, 17, 22, 255),
            'surface': (21, 24, 31, 255),
            'surface_subtle': (26, 30, 39, 255),
            'surface_hover': (34, 40, 52, 255),
            'surface_active': (31, 47, 78, 255),
            'hairline': (42, 47, 60, 255),
            'border': (56, 63, 80, 255),
            'text': (241, 244, 249, 255),
            'text_secondary': (176, 185, 204, 255),
            'text_muted': (118, 128, 150, 255),
            'accent': (59, 130, 246, 255),
            'accent_hover': (96, 165, 250, 255),
            'accent_soft': (28, 45, 76, 255),
            'accent_text': (255, 255, 255, 255),
            'ok': (52, 211, 153, 255),
            'ok_soft': (20, 48, 38, 255),
            'warn': (251, 191, 36, 255),
            'warn_soft': (52, 41, 18, 255),
            'danger': (248, 113, 113, 255),
            'danger_soft': (56, 24, 28, 255),
            'btn': (30, 35, 46, 255),
            'btn_hover': (42, 49, 64, 255),
            'input_bg': (13, 15, 20, 255),
            'toggle_off': (60, 67, 84, 255),
            'modal_dim': (0, 0, 0, 185),
            'modal_bg': (24, 28, 37, 255),
            'strike_off': (54, 60, 74, 255),
            'strike_on': (96, 165, 250, 255),
        }
    return {
        'bg': (251, 252, 254, 255),
        'surface': (255, 255, 255, 255),
        'surface_subtle': (244, 246, 250, 255),
        'surface_hover': (236, 241, 249, 255),
        'surface_active': (224, 236, 254, 255),
        'hairline': (228, 233, 242, 255),
        'border': (208, 215, 227, 255),
        'text': (17, 24, 39, 255),
        'text_secondary': (71, 85, 105, 255),
        'text_muted': (122, 134, 154, 255),
        'accent': (37, 99, 235, 255),
        'accent_hover': (29, 78, 216, 255),
        'accent_soft': (235, 243, 255, 255),
        'accent_text': (255, 255, 255, 255),
        'ok': (22, 163, 74, 255),
        'ok_soft': (236, 253, 245, 255),
        'warn': (217, 119, 6, 255),
        'warn_soft': (255, 251, 235, 255),
        'danger': (220, 38, 38, 255),
        'danger_soft': (254, 242, 242, 255),
        'btn': (243, 246, 251, 255),
        'btn_hover': (231, 237, 247, 255),
        'input_bg': (255, 255, 255, 255),
        'toggle_off': (184, 194, 210, 255),
        'modal_dim': (15, 23, 42, 135),
        'modal_bg': (255, 255, 255, 255),
        'strike_off': (212, 219, 230, 255),
        'strike_on': (37, 99, 235, 255),
    }


class UIBuilder:
    """Tiny helper that collects Pyglet shapes & labels into a Batch."""

    def __init__(self, batch, objects, palette, scale=1.0, default_text_group=None):
        self.batch = batch
        self.objects = objects
        self.pal = palette
        self.scale = scale
        self.default_text_group = default_text_group

    def sc(self, v):
        return int(round(v * self.scale))

    def rect(self, x, y, w, h, color, group):
        r = shapes.Rectangle(
            int(round(x)), int(round(y)), max(1, int(round(w))), max(1, int(round(h))),
            color=color, batch=self.batch, group=group,
        )
        self.objects.append(r)
        return r

    def brect(self, x, y, w, h, color, border_color, group, border=1):
        r = shapes.BorderedRectangle(
            int(round(x)), int(round(y)), max(1, int(round(w))), max(1, int(round(h))),
            border=border,
            color=color, border_color=border_color,
            batch=self.batch, group=group,
        )
        self.objects.append(r)
        return r

    def circle(self, x, y, radius, color, group):
        c = shapes.Circle(
            int(round(x)), int(round(y)), max(1, int(round(radius))),
            color=color, batch=self.batch, group=group,
        )
        self.objects.append(c)
        return c

    def label(
        self,
        text,
        x,
        y,
        size=11,
        color=None,
        bold=False,
        anchor_x='left',
        anchor_y='center',
        group=None,
        width=None,
        multiline=False,
        align='left',
        mono=False,
    ):
        lbl = pyglet.text.Label(
            text,
            font_name=FONT_MONO if mono else FONT_SANS,
            font_size=round(size * self.scale, 1),
            weight='bold' if bold else 'normal',
            color=color or self.pal['text'],
            x=int(round(x)),
            y=int(round(y)),
            width=int(round(width)) if width is not None else None,
            multiline=multiline,
            align=align,
            anchor_x=anchor_x,
            anchor_y=anchor_y,
            batch=self.batch,
            group=group or self.default_text_group,
        )
        self.objects.append(lbl)
        return lbl
