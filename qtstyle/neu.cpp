#include "neu.h"
#include "spec.h"

#include <QImage>
#include <QPainter>
#include <QPainterPath>
#include <QPalette>
#include <QPixmap>
#include <QPixmapCache>

#include <algorithm>
#include <cmath>

namespace custard {

// ---------------------------------------------------------------------------
// Colors
// ---------------------------------------------------------------------------

qreal luma(const QColor& c)
{
    return 0.299 * c.redF() + 0.587 * c.greenF() + 0.114 * c.blueF();
}

QColor mix(const QColor& a, const QColor& b, qreal amount)
{
    return QColor::fromRgbF(float(a.redF() * amount + b.redF() * (1 - amount)),
                            float(a.greenF() * amount + b.greenF() * (1 - amount)),
                            float(a.blueF() * amount + b.blueF() * (1 - amount)), 1.0f);
}

QColor shade(const QColor& c, qreal amount)
{
    return amount >= 0 ? mix(Qt::white, c, amount) : mix(Qt::black, c, -amount);
}

QColor wash(const QColor& c, qreal alpha)
{
    QColor out = c;
    out.setAlphaF(float(alpha));
    return out;
}

qreal cardFrost(qreal tint, bool dark)
{
    return tint + (1 - tint) * spec::acrylicCardCoat(dark);
}

Colors Colors::from(const QPalette& pal)
{
    Colors c;
    c.bg = pal.color(QPalette::Window);
    c.bg.setAlpha(255);
    c.fg = pal.color(QPalette::WindowText);
    c.base = pal.color(QPalette::Base);
    c.dark = luma(c.bg) < 0.5;
    c.muted = mix(c.fg, c.bg, 0.5);
#if QT_VERSION >= QT_VERSION_CHECK(6, 6, 0)
    c.accent = pal.color(QPalette::Accent);
#else
    c.accent = pal.color(QPalette::Highlight);
#endif
    c.accent.setAlpha(255);
    c.onAccent = luma(c.accent) > 0.55 ? QColor(0x10, 0x10, 0x10) : QColor(Qt::white);
    c.well = shade(c.bg, spec::neuWellShade(c.dark));
    // Theme.qml's depth colors, stronger: on a dark scheme a shadow has
    // little room to be darker than the window, so the lit edge carries
    // most of the depth.
    const bool d = c.dark;
    c.shadowDark = wash(shade(c.bg, spec::neuShadowDarkShade(d)), spec::neuShadowDarkAlpha(d));
    c.shadowLight = wash(shade(c.bg, spec::neuShadowLightShade(d)), spec::neuShadowLightAlpha(d));
    c.innerDark = wash(shade(c.bg, spec::neuInnerDarkShade(d)), spec::neuInnerDarkAlpha(d));
    c.innerLight = wash(shade(c.bg, spec::neuInnerLightShade(d)), spec::neuInnerLightAlpha(d));
    c.face = c.bg;

    // Frosted acrylic, as the app's Theme.qml has it (style/spec.toml). The
    // window's tint is the opacity the user set; a card is coated over it.
    const qreal tint = pal.color(QPalette::Window).alphaF();
    if (tint < 1) {
        c.frosted = true;
        c.frost = cardFrost(tint, c.dark);
        // The alpha that takes a coat over the window's tint to `a` in all.
        const auto coat = [tint](qreal a) { return std::max<qreal>(0, (a - tint) / (1 - tint)); };
        const qreal sunk = coat(std::min(0.98, c.frost + spec::acrylicWellExtra));
        c.face = wash(shade(c.bg, spec::acrylicFaceShade(c.dark)), coat(c.frost));
        c.well = wash(shade(c.bg, spec::acrylicWellShade(c.dark)), sunk);
        QColor base = c.base;
        base.setAlpha(255);
        c.base = wash(base, sunk);
        c.drop = QColor::fromRgbF(0, 0, 0, float(spec::acrylicDropAlpha(c.dark)));
        c.rim = QColor::fromRgbF(1, 1, 1, float(spec::acrylicRimAlpha(c.dark)));
        c.inner = QColor::fromRgbF(0, 0, 0, float(spec::acrylicInnerAlpha(c.dark)));
    }
    c.pop = c.accent;
    if (!c.frosted && brutalLook()) {
        c.brutal = true;
        c.ink = shade(c.bg, spec::brutalInkShade);
        c.face = shade(c.bg, spec::brutalFaceShade(c.dark));
        c.pop = popAt(c.accent, spec::brutalPopFillLuminance);
        c.accent = popAt(c.accent, spec::brutalPopTextLuminance(c.dark));
    }
    return c;
}

namespace {
qreal linear(qreal v)
{
    return v <= 0.04045 ? v / 12.92 : std::pow((v + 0.055) / 1.055, 2.4);
}
} // namespace

qreal luminance(const QColor& c)
{
    return 0.2126 * linear(c.redF()) + 0.7152 * linear(c.greenF()) + 0.0722 * linear(c.blueF());
}

QColor popAt(const QColor& c, qreal target)
{
    const qreal h = std::max<qreal>(0, c.hslHueF());
    const qreal s0 = c.hslSaturationF();
    const qreal s = s0 < 0.08 ? s0 : std::max<qreal>(s0, spec::brutalPopSaturation);
    qreal lo = 0, hi = 1;
    for (int i = 0; i < 18; ++i) {
        const qreal mid = (lo + hi) / 2;
        if (luminance(QColor::fromHslF(float(h), float(s), float(mid))) < target)
            lo = mid;
        else
            hi = mid;
    }
    return QColor::fromHslF(float(h), float(s), float((lo + hi) / 2));
}

namespace {
// Neubrutalism's hard shadow for a shape of depth `depth`: the app's
// cards' and buttons' offset, and the small one under shallower shapes.
// Never past reach(depth), the room the layout leaves for it.
qreal brutalOffset(qreal depth)
{
    const qreal want = depth >= spec::depthNormal ? spec::brutalShadow : spec::brutalShadowSmall;
    return std::min<qreal>(want, reach(depth));
}
} // namespace

Neu Neu::raised(const Colors& c, qreal depth)
{
    Neu n;
    n.depth = depth;
    n.fill = c.face;
    n.dark = c.frosted ? c.drop : c.shadowDark;
    n.light = c.frosted ? c.rim : c.shadowLight;
    n.ground = c.bg;
    n.convex = c.frosted ? 0 : spec::neuConvex(c.dark);
    n.glass = c.frosted;
    n.brutal = c.brutal;
    n.ink = c.ink;
    n.offset = c.brutal && depth > 0 ? brutalOffset(depth) : 0;
    return n;
}

Neu Neu::pressed(const Colors& c, qreal depth, const QColor& fill)
{
    Neu n;
    n.sunk = true;
    n.depth = depth;
    n.fill = fill;
    n.dark = c.frosted ? c.inner : c.innerDark;
    n.light = c.frosted ? c.rim : c.innerLight;
    n.ground = c.bg;
    n.glass = c.frosted;
    n.brutal = c.brutal;
    n.ink = c.ink;
    return n;
}

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

namespace {

// A raised shape's blur, as a share of its depth (Theme.raisedBlur); a
// pressed one's, as Raised.qml has it.
constexpr qreal kRaisedBlur = spec::neuRaisedBlur;
constexpr qreal kSunkBlur = spec::neuSunkBlur;
// A floating card's, which reaches no further: 0.8 + 2 x 1.0 = 1 + 2 x 0.9
// (style/spec.toml's [acrylic.qt]).
constexpr qreal kFloatBlur = spec::acrylicDropBlur;

} // namespace

int reach(qreal depth)
{
    if (depth <= 0)
        return 0;
    return int(std::ceil(depth + std::ceil(depth * kRaisedBlur * 2)));
}

qreal depthFor(int room, qreal wanted)
{
    for (qreal d = wanted; d >= 0.75; d -= 0.25)
        if (reach(d) <= room)
            return d;
    return 0;
}

// ---------------------------------------------------------------------------
// Rendering: neu.frag, one pixel at a time
// ---------------------------------------------------------------------------

namespace {

struct Px {
    float r, g, b, a; // premultiplied
};

Px premul(const QColor& c, float k = 1)
{
    const float a = std::min(1.0f, c.alphaF() * k);
    return { c.redF() * a, c.greenF() * a, c.blueF() * a, a };
}

Px scale(Px c, float k)
{
    return { c.r * k, c.g * k, c.b * k, c.a * k };
}

// `top` over `under`, both premultiplied.
Px over(Px top, Px under)
{
    const float k = 1 - top.a;
    return { top.r + under.r * k, top.g + under.g * k, top.b + under.b * k, top.a + under.a * k };
}

// Signed distance from a rounded box centered on the origin.
float box(float px, float py, float hx, float hy, float r)
{
    const float qx = std::abs(px) - hx + r;
    const float qy = std::abs(py) - hy + r;
    const float ox = std::max(qx, 0.0f), oy = std::max(qy, 0.0f);
    return std::sqrt(ox * ox + oy * oy) + std::min(std::max(qx, qy), 0.0f) - r;
}

// Abramowitz and Stegun 7.1.26, as in the shader.
float erf_(float x)
{
    const float a = std::abs(x);
    const float t = 1.0f / (1.0f + 0.3275911f * a);
    const float y = 1.0f
                    - ((((1.061405429f * t - 1.453152027f) * t + 1.421413741f) * t - 0.284496736f) * t
                       + 0.254829592f)
                          * t * std::exp(-a * a);
    return x < 0 ? -y : y;
}

QImage render(const QRect& face, int room, const Neu& n, qreal dpr)
{
    const float w = float(face.width()), h = float(face.height());
    const int W = int(std::ceil((w + 2 * room) * dpr));
    const int H = int(std::ceil((h + 2 * room) * dpr));
    QImage img(W, H, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);

    const float hx = w / 2, hy = h / 2;
    const float r = std::min(float(n.radius), std::min(hx, hy));
    // A pressed-in shape never shades more than a quarter of its own height,
    // so a thin track does not go entirely dark.
    const float depth = n.sunk ? std::min(float(n.depth), std::min(w, h) / 4) : float(n.depth);
    // A floating card's shadow falls straight down, softer and a little
    // shorter, so it reaches no further than the neumorphic pair: the room
    // left for shadows is the same in both looks.
    const bool floating = n.glass && !n.sunk;
    const float o = n.sunk ? depth * float(spec::neuSunkOffset)
                           : depth * (floating ? float(spec::acrylicDropOffset) : 1.0f);
    const float blur = std::max(1.0f, depth * float(n.sunk ? kSunkBlur : (floating ? kFloatBlur : kRaisedBlur)));
    // Pressed in, frosted: lit from straight above.
    const float ox = n.glass ? 0.0f : o;
    const float k = 1.0f / (blur * 1.41421356f);
    const auto soft = [k](float d) { return 0.5f - 0.5f * erf_(d * k); };

    const float s = float(n.strength);
    const Px fill = premul(n.fill);
    // Only a small face is curved: the curve spans the whole face, so on a
    // frame or group box it would read as a gradient across a flat surface.
    // It fades out between 48 and 96 pixels on the short side.
    const float bend = std::clamp((48.0f - std::min(hx, hy)) / 24.0f, 0.0f, 1.0f);
    const float convex = n.sunk ? 0.0f : float(n.convex) * bend;
    const Px dark = premul(n.dark, s);
    const Px light = premul(n.light, s);
    const Px ground = premul(n.ground);
    // Past this far inside the face, nothing but the fill shows.
    const float flat = -(o + blur * 4);
    const float fdpr = float(dpr);

    for (int y = 0; y < H; ++y) {
        auto* line = reinterpret_cast<QRgb*>(img.scanLine(y));
        const float py = (y + 0.5f) / fdpr - room - hy;
        for (int x = 0; x < W; ++x) {
            const float px = (x + 0.5f) / fdpr - room - hx;
            const float d = box(px, py, hx, hy, r);
            Px c;
            // The face, curved: lit toward the top left, shaded toward the
            // bottom right.
            Px face = fill;
            if (convex > 0) {
                const float t = std::clamp(-(px / std::max(hx, 1.0f) + py / std::max(hy, 1.0f)) / 2, -1.0f, 1.0f);
                const float to = t > 0 ? 1.0f : 0.0f;
                const float m = convex * std::abs(t);
                face = { fill.r + (to * fill.a - fill.r) * m, fill.g + (to * fill.a - fill.g) * m,
                         fill.b + (to * fill.a - fill.b) * m, fill.a };
            }
            if (d < flat && fill.a >= 1 && convex <= 0) {
                c = fill;
            } else {
                const float cover = std::clamp(0.5f - d * fdpr, 0.0f, 1.0f);
                if (floating) {
                    // One shadow, cast straight down, outside the face
                    // only; and a rim of light a pixel and a half wide
                    // just inside the edge, brightest along the top.
                    const float dhx = std::max(1.0f, hx - float(n.dropInset));
                    const Px drop = scale(dark, soft(box(px, py - o, dhx, hy, std::min(r, std::min(dhx, hy)))));
                    const float band = std::clamp(d * fdpr + 1.5f, 0.0f, 1.0f) * cover;
                    const float top = 0.3f + 0.7f * std::clamp(0.5f - 0.5f * py / std::max(hy, 1.0f), 0.0f, 1.0f);
                    c = over(scale(light, band * top), over(scale(face, cover), scale(drop, 1 - cover)));
                } else if (!n.sunk) {
                    // Lit at the top left: the dark shadow falls to the
                    // bottom right, the light one to the top left.
                    const Px shadows = over(scale(light, soft(box(px + o, py + o, hx, hy, r))),
                                            scale(dark, soft(box(px - o, py - o, hx, hy, r))));
                    // A see-through face does not show its own shadow
                    // through it.
                    c = over(scale(face, cover), fill.a < 1 ? scale(shadows, 1 - cover) : shadows);
                } else {
                    // The rim stands over the floor: its top and left edges
                    // shade it, and light comes back off its bottom and right.
                    const float shadeAmt = 1 - soft(box(px - ox, py - o, hx, hy, r));
                    const float glint = 1 - soft(box(px + ox, py + o, hx, hy, r));
                    c = scale(over(scale(light, glint), over(scale(dark, shadeAmt), fill)), cover);
                }
                if (c.a <= 0) {
                    line[x] = 0;
                    continue;
                }
                // Dither what moves the ground by a level or more: half a
                // level either way, interleaved gradient noise, so a faint
                // shadow does not show its 8-bit steps.
                const float mr = std::abs(c.r - ground.r * c.a) * 255;
                const float mg = std::abs(c.g - ground.g * c.a) * 255;
                const float mb = std::abs(c.b - ground.b * c.a) * 255;
                const float wgt = std::clamp(std::max(mr, std::max(mg, mb)), 0.0f, 1.0f);
                const float f = (x + 0.5f) * 0.06711056f + (y + 0.5f) * 0.00583715f;
                float noise = 52.9829189f * (f - std::floor(f));
                noise = noise - std::floor(noise);
                const float dn = (noise - 0.5f) / 255 * wgt;
                c.r = std::clamp(c.r + dn, 0.0f, c.a);
                c.g = std::clamp(c.g + dn, 0.0f, c.a);
                c.b = std::clamp(c.b + dn, 0.0f, c.a);
            }
            const auto q = [](float v) { return int(std::lround(std::clamp(v, 0.0f, 1.0f) * 255)); };
            line[x] = qRgba(q(c.r), q(c.g), q(c.b), q(c.a));
        }
    }
    img.setDevicePixelRatio(dpr);
    return img;
}

} // namespace

namespace {

// Neubrutalism: the hard shadow where the face was, then the face, wherever
// it has moved to, outlined. Thinner outlines and a smaller shadow on a
// small face, so a check box is not all outline.
void drawBrutal(QPainter* p, const QRect& face, const Neu& n)
{
    const int side = std::min(face.width(), face.height());
    const int outline = std::clamp(side / 8, 1, int(spec::brutalInkWidth));
    const qreal offset = side < 22 ? std::min<qreal>(n.offset, spec::brutalShadowSmall) : n.offset;
    // A round shape (a dial) stays round; the rest are square.
    const qreal radius = n.radius >= side / 2.0 - 0.5 ? side / 2.0 : std::min<qreal>(spec::brutalRadius, side / 2.0);
    p->save();
    p->setRenderHint(QPainter::Antialiasing, radius > 0);
    p->setPen(Qt::NoPen);
    const int o = int(std::lround(offset));
    if (!n.sunk && o > 0 && n.shift < offset) {
        p->setBrush(n.ink);
        p->drawRoundedRect(QRectF(face.translated(o, o)), radius, radius);
    }
    const int s = int(std::lround(n.shift));
    const QRectF r = QRectF(face.translated(s, s));
    p->setBrush(n.ink);
    p->drawRoundedRect(r, radius, radius);
    p->setBrush(n.fill);
    const qreal inner = std::max<qreal>(0, radius - outline);
    p->drawRoundedRect(r.adjusted(outline, outline, -outline, -outline), inner, inner);
    p->restore();
}

} // namespace

void draw(QPainter* p, const QRect& face, const Neu& n)
{
    if (face.width() <= 0 || face.height() <= 0)
        return;
    if (n.brutal) {
        drawBrutal(p, face, n);
        return;
    }
    const int room = n.sunk ? 0 : reach(n.depth);
    const qreal dpr = p->device() ? p->device()->devicePixelRatio() : 1.0;
    const QString key = QString::asprintf("custard-neu:%dx%d:%.2f:%.2f:%d:%d:%08x:%08x:%08x:%08x:%.3f:%.2f:%.3f:%.2f",
                                          face.width(), face.height(), n.radius, n.depth, int(n.sunk), int(n.glass),
                                          n.fill.rgba(), n.dark.rgba(), n.light.rgba(), n.ground.rgba(),
                                          dpr, n.strength, n.convex, n.dropInset);
    QPixmap pix;
    if (!QPixmapCache::find(key, &pix)) {
        pix = QPixmap::fromImage(render(face, room, n, dpr));
        QPixmapCache::insert(key, pix);
    }
    p->drawPixmap(QPointF(face.x() - room, face.y() - room), pix);
}

void ring(QPainter* p, const QRect& face, qreal radius, const QColor& color)
{
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->setPen(QPen(color, 1));
    p->setBrush(Qt::NoBrush);
    const QRectF r = QRectF(face).adjusted(0.5, 0.5, -0.5, -0.5);
    const qreal rad = std::min(radius, std::min(r.width(), r.height()) / 2);
    p->drawRoundedRect(r, rad, rad);
    p->restore();
}

} // namespace custard
