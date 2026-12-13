"""The pieces of the documentation's picture tooling that work on pixels and on windows.

Nothing here captures anything by itself. `capture_window` is the only function that takes a
picture, it takes one window by its id (`screencapture -l <id> -o -x`), and the caller says which
window: the one of the process this tooling started (`find_window`). `redact_status_path`,
`assemble_animation` and `optimise_png` work on image files and on `PIL.Image` objects only.

Needs Pillow; `find_window` needs `pyobjc-framework-Quartz` (macOS). Both are imported when
they are used, so the geometry functions and their tests run without either of them.
Python 3.9 or later.
"""
import io
import math
import os
import subprocess
import time

# The status bar of the application (crates/gitmedussa/src/shell/status_bar.rs): 26 points
# high at the bottom of the window, text 11.5 points, 12 points of padding at the left.
STATUS_BAR_HEIGHT_PT = 26.0
STATUS_TEXT_LEFT_PT = 12.0
# How far past the end of the part of the path before the folder name the box reaches, in points.
# The application measures where the folder name starts (the text system, the same one that draws
# it), and the first calibration capture showed that this is exact: with a margin of 1 point the
# box cut about 1.5 points off the first letter of the folder name. The box therefore ends at the
# measured start, rounded UP to a whole pixel (so it never ends short of it); the separator before
# the folder name lies wholly inside the part before it. The box starts 6 points left of the text.
REDACTION_MARGIN_PT = 0.0
BOX_COLOUR = (0, 0, 0)


class RedactionError(Exception):
    """The start of the path could not be covered with certainty; the picture must not be used."""


# --------------------------------------------------------------------------------------------
# Redaction of the start of the status-bar path.
# --------------------------------------------------------------------------------------------


def scale_of(image_width_px, window_width_pt):
    """Pixels per point of a captured window: the image is the whole window, so its width over
    the window's width in points (2.0 on a Retina display)."""
    if window_width_pt <= 0 or image_width_px <= 0:
        raise RedactionError("no window width to work out the scale from")
    return float(image_width_px) / float(window_width_pt)


def status_path_rect(image_size, scale, prefix_end_pt, margin_pt=REDACTION_MARGIN_PT):
    """The rectangle, in pixels, that covers the start of the status-bar path: from just left of
    where the text starts to `margin_pt` past the end of the part of the path before the
    repository's folder (`prefix_end_pt`, measured by the application itself, the `measure`
    command of the screenshot example). It spans the whole height of the bar, anchored to the
    bottom-left corner of the image. Returns (left, top, right, bottom), right and bottom
    exclusive. This is the function that says what is covered: the test pins it."""
    width, height = image_size
    left = max(0, int(round((STATUS_TEXT_LEFT_PT - 6.0) * scale)))
    right = min(width, int(math.ceil((prefix_end_pt + margin_pt) * scale)))
    top = max(0, height - int(round(STATUS_BAR_HEIGHT_PT * scale)) + max(1, int(round(scale))))
    if right <= left:
        raise RedactionError("the box is empty: prefix_end_pt=%r" % (prefix_end_pt,))
    return (left, top, right, height)


def ink_extent_of_status_text(image, scale, gap_pt=12.0, threshold=40):
    """Fallback when the application could not measure the path: the right edge, in pixels, of
    the first run of text in the status bar (the path), found from the picture. The path is one
    run, followed by a gap of 16 points before the branch name; a gap of `gap_pt` points ends it.
    Raises RedactionError when there is no text at all."""
    pixels = image.convert("RGB").load()
    width, height = image.size
    top = height - int(round(STATUS_BAR_HEIGHT_PT * scale)) + max(1, int(round(scale))) + 1
    background = pixels[width // 2, height - 2]
    first = None
    last = None
    quiet = 0
    for x in range(int(STATUS_TEXT_LEFT_PT * scale) - int(2 * scale), width):
        inked = False
        for y in range(top, height - 1):
            p = pixels[x, y]
            if sum(abs(p[i] - background[i]) for i in range(3)) > threshold:
                inked = True
                break
        if inked:
            if first is None:
                first = x
            last = x
            quiet = 0
        elif first is not None:
            quiet += 1
            if quiet >= gap_pt * scale:
                break
    if first is None:
        raise RedactionError("no text found in the status bar")
    return last + 1


def check_measurement(image, scale, status_text_end_pt, tolerance_pt=2.0):
    """Compares the application's measured end of the status-bar path with the end of the text in
    the captured picture. A mismatch means the measurement used another font or size than the
    window drew with, and a box computed from it cannot be trusted: RedactionError."""
    seen = ink_extent_of_status_text(image, scale) / scale
    if abs(seen - status_text_end_pt) > tolerance_pt:
        raise RedactionError("the path text ends at %.1f points in the picture but was measured at %.1f"
                             % (seen, status_text_end_pt))
    return seen


def redact(image, rect, colour=BOX_COLOUR):
    """Fills `rect` with a solid box, in place. Returns the rectangle."""
    from PIL import ImageDraw  # imported here: see the module header

    left, top, right, bottom = rect
    ImageDraw.Draw(image).rectangle([left, top, right - 1, bottom - 1], fill=colour)
    return rect


def rect_is_solid(image, rect, colour=BOX_COLOUR):
    """True when every pixel of `rect` is exactly `colour` (the check a reviewer's eye makes)."""
    left, top, right, bottom = rect
    pixels = image.convert("RGB").load()
    want = tuple(colour)
    for y in range(top, bottom):
        for x in range(left, right):
            if pixels[x, y] != want:
                return False
    return True


def redact_status_path(image, scale, prefix_end_pt=None):
    """Covers the start of the status-bar path in `image` and returns the covered rectangle.

    With `prefix_end_pt` (measured by the application) the box ends just after the part of the
    path that comes before the repository's folder name. Without it the whole path text is
    covered, folder name included: nothing leaks, and the picture is not fit to publish unless
    the caller accepts that. A picture whose status bar has no text raises RedactionError."""
    if prefix_end_pt is not None:
        rect = status_path_rect(image.size, scale, prefix_end_pt)
    else:
        end_px = ink_extent_of_status_text(image, scale)
        rect = status_path_rect(image.size, scale, end_px / scale - REDACTION_MARGIN_PT)
    redact(image, rect)
    if not rect_is_solid(image, rect):
        raise RedactionError("the box is not solid after drawing it")
    return rect


def redact_rects(image, rects_pt, scale):
    """Covers extra regions (given in points from the top-left of the image: the finder's path
    text, a welcome screen's recent list) and returns the rectangles in pixels."""
    out = []
    for left, top, right, bottom in rects_pt:
        rect = (int(round(left * scale)), int(round(top * scale)), int(round(right * scale)), int(round(bottom * scale)))
        redact(image, rect)
        out.append(rect)
    return out


# --------------------------------------------------------------------------------------------
# Files: stills and animations.
# --------------------------------------------------------------------------------------------


CALLOUT_RADIUS_PT = 11.0
CALLOUT_FILL = (232, 90, 60)
CALLOUT_INK = (255, 255, 255)


def annotate(image, marks_pt, scale, radius_pt=CALLOUT_RADIUS_PT, avoid=()):
    """Draws numbered circles on `image`, in place: `marks_pt` is a list of (number, x, y) with the
    centre in points from the top-left of the window. Call it AFTER the redactions: a callout that
    would touch one of the `avoid` rectangles (pixels: the redaction boxes) or leave the picture is
    refused with ValueError, so a callout can never hide or replace a redaction. Returns the
    pixel rectangles of the circles."""
    from PIL import ImageDraw, ImageFont

    draw = ImageDraw.Draw(image)
    radius = radius_pt * scale
    try:
        font = ImageFont.load_default(size=int(round(radius * 1.25)))
    except TypeError:  # an old Pillow without sized default fonts
        font = ImageFont.load_default()
    boxes = []
    for number, x, y in marks_pt:
        box = (int(round(x * scale - radius)), int(round(y * scale - radius)),
               int(round(x * scale + radius)), int(round(y * scale + radius)))
        if box[0] < 0 or box[1] < 0 or box[2] > image.width or box[3] > image.height:
            raise ValueError("callout %s at (%s, %s) leaves the picture" % (number, x, y))
        for left, top, right, bottom in avoid:
            if box[0] < right and box[2] > left and box[1] < bottom and box[3] > top:
                raise ValueError("callout %s at (%s, %s) touches a redaction box" % (number, x, y))
        boxes.append(box)
    for (number, _, _), box in zip(marks_pt, boxes):
        draw.ellipse(box, fill=CALLOUT_FILL, outline=CALLOUT_INK, width=max(1, int(round(scale))))
        draw.text(((box[0] + box[2]) / 2.0, (box[1] + box[3]) / 2.0), str(number), fill=CALLOUT_INK, font=font, anchor="mm")
    return boxes


def to_srgb(image):
    """`image` converted, colour-managed, from the profile the capture embeds (the display's) to sRGB,
    with no profile left in the result: an untagged picture is read as sRGB, and the display's profile
    (which carries a value that identifies the display) goes nowhere. The alpha channel is kept as it
    is. Without an embedded profile the pixels are taken as sRGB already. Do not strip the profile
    without converting: the pixel values are in the display's space and the colours would shift."""
    from PIL import ImageCms

    alpha = image.getchannel("A") if "A" in image.getbands() else None
    rgb = image.convert("RGB")
    icc = image.info.get("icc_profile")
    if icc:
        source = ImageCms.ImageCmsProfile(io.BytesIO(icc))
        target = ImageCms.createProfile("sRGB")
        rgb = ImageCms.profileToProfile(rgb, source, target, renderingIntent=ImageCms.Intent.RELATIVE_COLORIMETRIC,
                                        outputMode="RGB")
    out = rgb.copy()
    out.info.pop("icc_profile", None)
    if alpha is not None:
        out.putalpha(alpha)
    return out


def window_alpha(image):
    """The alpha channel of a window capture (its rounded corners are transparent), or None."""
    return image.getchannel("A") if "A" in image.getbands() else None


def restore_window_alpha(image, alpha):
    """Puts the window's own alpha back after the boxes and callouts were drawn, so that the rounded
    corners stay round and transparent: a box over a corner would otherwise square it off. It only
    changes the alpha channel; every pixel inside the window shape keeps the colour the box gave it."""
    if alpha is not None:
        if alpha.size != image.size:
            raise ValueError("the window's alpha is %r but the picture is %r" % (alpha.size, image.size))
        image.putalpha(alpha)
    return image


PALETTE_TOLERANCE = 6  # the largest error per colour channel (of 255) that still counts as visually lossless


def palette_error(image, colours=256):
    """(quantised copy, largest error per channel) of reducing `image` to `colours` colours."""
    from PIL import ImageChops

    rgba = image if image.mode == "RGBA" else image.convert("RGBA")
    quantised = rgba.quantize(colors=colours, method=2, dither=0)
    diff = ImageChops.difference(quantised.convert("RGBA"), rgba)
    return quantised, max(high for _, high in diff.getextrema()[:3])


def optimise_png(image, path, palette_tolerance=PALETTE_TOLERANCE):
    """Writes `image` as a PNG and returns the size in bytes. It is true-colour and lossless
    (`optimize=True`, alpha kept: the window's rounded corners are transparent) unless a 256-colour
    palette reproduces every pixel to within `palette_tolerance` per channel, which is checked
    here for each picture. Real interface pictures (antialiased text on gradients and shadows) miss
    that by a wide margin (measured: up to 52 on 12% of the pixels), so they stay true-colour;
    flat ones (the About card on a plain background) may take the palette. `None` forbids it."""
    to_save = image if image.mode in ("RGB", "RGBA") else image.convert("RGBA")
    best = io.BytesIO()
    to_save.save(best, format="PNG", optimize=True)
    if palette_tolerance is not None:
        quantised, error = palette_error(to_save)
        if error <= palette_tolerance:
            candidate = io.BytesIO()
            quantised.save(candidate, format="PNG", optimize=True)
            if len(candidate.getvalue()) < len(best.getvalue()):  # the palette only when it is smaller
                best = candidate
    with open(path, "wb") as f:
        f.write(best.getvalue())
    return os.path.getsize(path)


def crop_points(image, rect_pt, scale):
    """The part of `image` inside `rect_pt` = (left, top, right, bottom) in points from the
    top-left corner of the window, as a new image. Do the redactions on the full image first and
    crop afterwards, so that no redaction depends on the crop. The rectangle must lie inside the
    image and have an area."""
    left, top, right, bottom = rect_pt
    box = (int(round(left * scale)), int(round(top * scale)), int(round(right * scale)), int(round(bottom * scale)))
    if not (0 <= box[0] < box[2] <= image.width and 0 <= box[1] < box[3] <= image.height):
        raise ValueError("the crop %r lies outside the %dx%d picture" % (rect_pt, image.width, image.height))
    return image.crop(box)


def resized(image, width):
    """`image` scaled to `width` pixels wide, keeping its proportions."""
    from PIL import Image

    if image.width <= width:
        return image
    height = int(round(image.height * float(width) / image.width))
    return image.resize((width, height), Image.LANCZOS)


GIF_TRANSPARENT = 255  # the palette entry that stands for "transparent" in a GIF (1-bit transparency)


def gif_frame(frame):
    """`frame` as a palette image of 255 colours plus one transparent entry: the pixels that are mostly
    transparent (the window's rounded corners) take the transparent entry, all others are opaque."""
    rgba = frame.convert("RGBA")
    alpha = rgba.getchannel("A")
    paletted = rgba.convert("RGB").quantize(colors=GIF_TRANSPARENT, method=2, dither=0)
    palette = list(paletted.getpalette() or [])
    palette += [0] * (768 - len(palette))
    paletted.putpalette(palette)
    paletted.paste(GIF_TRANSPARENT, mask=alpha.point(lambda a: 255 if a < 128 else 0))
    paletted.info["transparency"] = GIF_TRANSPARENT
    return paletted


def assemble_animation(frames, durations_ms, out_path, kind="webp", width=None, quality=80):
    """Writes an animation. `frames` are PIL images, `durations_ms` the time each is shown (one
    number for all, or a list). `kind` is "webp" (animated WebP, lossy at `quality`) or "gif"
    (256 colours, the fallback). `width` shrinks every frame first. Returns the size in bytes."""
    if not frames:
        raise ValueError("no frames")
    if isinstance(durations_ms, int):
        durations_ms = [durations_ms] * len(frames)
    if len(durations_ms) != len(frames):
        raise ValueError("one duration per frame")
    frames = [resized(f.convert("RGBA"), width) if width else f.convert("RGBA") for f in frames]
    if kind == "webp":
        frames[0].save(out_path, format="WEBP", save_all=True, append_images=frames[1:],
                       duration=list(durations_ms), loop=0, quality=quality, method=4)
    elif kind == "gif":
        paletted = [gif_frame(f) for f in frames]
        paletted[0].save(out_path, format="GIF", save_all=True, append_images=paletted[1:],
                         duration=list(durations_ms), loop=0, optimize=False, disposal=2, transparency=GIF_TRANSPARENT)
    else:
        raise ValueError("kind is webp or gif")
    return os.path.getsize(out_path)


def fit_animation(frames, durations_ms, out_path, max_bytes, kind="webp", widths=(1200, 1000, 900, 800, 720, 640), qualities=(80, 70, 60, 50)):
    """Tries smaller widths and lower qualities until the file is under `max_bytes`. Returns
    (size, width, quality) of the file written. Raises if even the smallest is too big."""
    last = None
    for width in widths:
        for quality in (qualities if kind == "webp" else (None,)):
            size = assemble_animation(frames, durations_ms, out_path, kind=kind, width=width, quality=quality or 80)
            last = (size, width, quality)
            if size <= max_bytes:
                return last
    raise RuntimeError("the animation stays above %d bytes: last try %r" % (max_bytes, last))


def drop_repeats(frames, durations_ms):
    """Merges neighbouring identical frames into one that lasts as long as both: a hold costs
    one frame, not many."""
    from PIL import ImageChops

    out_frames = [frames[0]]
    out_durations = [durations_ms[0]]
    for frame, duration in zip(frames[1:], durations_ms[1:]):
        if ImageChops.difference(frame.convert("RGB"), out_frames[-1].convert("RGB")).getbbox() is None:
            out_durations[-1] += duration
        else:
            out_frames.append(frame)
            out_durations.append(duration)
    return out_frames, out_durations


# --------------------------------------------------------------------------------------------
# Windows: only the one this tooling started.
# --------------------------------------------------------------------------------------------


def screen_capture_allowed():
    """Whether this process may read other processes' window pictures (`screencapture -l` needs
    the same permission, under System Settings, Privacy and Security, Screen & System Audio
    Recording, for the terminal program that runs this). Does not capture and does not prompt."""
    import Quartz

    return bool(Quartz.CGPreflightScreenCaptureAccess())


def window_bounds(pid):
    """(window id, (x, y, width, height) in points on the screen) of the biggest normal on-screen
    window owned by process `pid`, or None. Only the keys owner pid, layer, number and bounds are
    read; the titles and names of other programs' windows are never looked at."""
    import Quartz

    listing = Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionOnScreenOnly, Quartz.kCGNullWindowID)
    best = None
    for entry in listing or []:
        if entry.get(Quartz.kCGWindowOwnerPID) != pid or entry.get(Quartz.kCGWindowLayer) != 0:
            continue
        bounds = entry.get(Quartz.kCGWindowBounds) or {}
        rect = (float(bounds.get("X", 0)), float(bounds.get("Y", 0)), float(bounds.get("Width", 0)), float(bounds.get("Height", 0)))
        if rect[2] <= 0 or rect[3] <= 0:
            continue
        if best is None or rect[2] * rect[3] > best[1][2] * best[1][3]:
            best = (int(entry[Quartz.kCGWindowNumber]), rect)
    return best


def find_window(pid):
    """(window id, (width, height) in points) of the window `window_bounds` finds, or None."""
    found = window_bounds(pid)
    if not found:
        return None
    return found[0], (found[1][2], found[1][3])


def pointer_position():
    """Where the pointer is, in screen points (top-left origin, like window bounds). Reads only:
    it does not move or click anything."""
    import Quartz

    point = Quartz.CGEventGetLocation(Quartz.CGEventCreate(None))
    return float(point.x), float(point.y)


class PointerError(Exception):
    """The pointer stayed over the window, or the window is not the one expected."""


def pointer_over(rect, point, margin=4.0):
    """True when `point` lies inside `rect` = (x, y, width, height), widened by `margin` points."""
    x, y, width, height = rect
    return x - margin <= point[0] <= x + width + margin and y - margin <= point[1] <= y + height + margin


def wait_for_clear_pointer(expected_id, locate, pointer, wait=0.1, timeout=30.0, sleep=None, clock=None,
                           settle=0.0, clear_seconds=0.0):
    """Returns once the window `locate()` finds is the one with id `expected_id`, at least `settle`
    seconds have passed, and the pointer has been outside the window for `clear_seconds` in a row,
    counted up to this moment. The pointer is polled the whole time, settle included: a pointer seen
    inside restarts the clear time. A pointer over the window makes hover texts appear (a tab's
    tooltip shows its full path, outside the redacted box), so a picture must not be taken then.
    Gives up with PointerError `timeout` seconds after the settle. `locate` returns
    (id, (x, y, width, height)) or None; `pointer` returns (x, y). Returns the window's bounds."""
    sleep = sleep or time.sleep
    clock = clock or time.time
    start = clock()
    end = start + settle + timeout
    clear_since = None
    while True:
        found = locate()
        if not found or found[0] != expected_id:
            raise PointerError("the window %r is gone or changed (now %r)" % (expected_id, found and found[0]))
        now = clock()
        if pointer_over(found[1], pointer()):
            clear_since = None
        elif clear_since is None:
            clear_since = now
        if clear_since is not None and now - clear_since >= clear_seconds and now - start >= settle:
            return found[1]
        if now >= end:
            raise PointerError("the pointer stayed over the window (or came back) for %d seconds" % timeout)
        sleep(wait)


def capture_command(window_id, out_path):
    """The command that captures one window: by id, no shadow (-o), no sound (-x). Never the screen."""
    return ["/usr/sbin/screencapture", "-l", str(int(window_id)), "-o", "-x", out_path]


def capture_window(window_id, out_path):
    """Captures the window with this id into `out_path` (a PNG) and returns the image."""
    from PIL import Image

    subprocess.run(capture_command(window_id, out_path), check=True, timeout=20)
    with open(out_path, "rb") as f:
        data = f.read()
    image = Image.open(io.BytesIO(data))
    image.load()
    return image
