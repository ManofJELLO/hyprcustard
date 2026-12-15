// The Custard Qt style's shading: the same raised and pressed-in shapes as
// the hyprcustard app, whose shaders/neu.frag this is a port of, drawn with
// QPainter into cached images.
#pragma once

#include <QColor>
#include <QRect>

class QPainter;
class QPalette;

namespace custard {

// The colors the style draws with, worked out from a palette the way the
// app's Theme.qml works its own out, so the two look alike.
struct Colors {
    bool dark = true;
    // Frosted acrylic: the window is see-through and its palette's Window
    // color carries the tint as its alpha (Style::polish). Then shapes are
    // frosted panels that float, as the app draws them in that style.
    bool frosted = false;
    // A frosted card's opacity in all, window tint included.
    qreal frost = 0.65;
    // A raised face: the window color, or a frosted panel.
    QColor face;
    QColor bg; // QPalette::Window
    QColor fg; // QPalette::WindowText
    QColor base; // QPalette::Base: what text is entered on
    QColor muted;
    QColor accent;
    QColor onAccent;
    QColor well; // the floor of a pressed-in shape
    QColor shadowDark;
    QColor shadowLight;
    QColor innerDark;
    QColor innerLight;
    // Frosted only: a floating card's shadow, cast straight down, its lit
    // rim, and the shadow inside a pressed-in panel's top edge.
    QColor drop;
    QColor rim;
    QColor inner;
    // Neubrutalism ([Style] look=neubrutalism): square faces lighter than a
    // dark background, a black outline and hard black shadow, and the
    // accent at full strength: `accent` as text, `pop` as a fill with
    // `ink` text on it.
    bool brutal = false;
    QColor ink;
    QColor pop;

    static Colors from(const QPalette& palette);
};

// Whether custard.conf asks for neubrutalism (style.cpp). Read once.
bool brutalLook();
// WCAG's relative luminance, 0 (black) to 1 (white).
qreal luminance(const QColor& c);
// `c`'s hue, saturated to at least the spec's share, at luminance `target`.
QColor popAt(const QColor& c, qreal target);

qreal luma(const QColor& c);
// `amount` of `a` against `b`: 0 is all `b`, 1 is all `a`. Opaque.
QColor mix(const QColor& a, const QColor& b, qreal amount);
// Toward white (positive) or black (negative).
QColor shade(const QColor& c, qreal amount);
// `c` with alpha `alpha`.
QColor wash(const QColor& c, qreal alpha);
// Frosted acrylic: a card's opacity in all, coated over a window's `tint`.
qreal cardFrost(qreal tint, bool dark);

// One shape.
struct Neu {
    qreal radius = 8;
    // How far a raised shape stands out, or a pressed one goes in.
    qreal depth = 2;
    bool sunk = false;
    QColor fill;
    QColor dark;
    QColor light;
    // What the shadows fall on.
    QColor ground;
    // Shadows' strength; above 1 reads as lifted, for hover.
    qreal strength = 1;
    // A raised face's curve: how far toward white its top left corner and
    // toward black its bottom right one go. 0 is a flat face.
    qreal convex = 0;
    // Frosted acrylic: lit from straight above. Raised, one shadow falls
    // down, outside the face only, with a lit rim just inside its edge;
    // pressed in, the shade is along the top only.
    bool glass = false;
    // Frosted and raised: how much narrower than the face its shadow is at
    // each side, for a card whose window ends at its left edge, so the
    // shadow fades out before the edge would cut it.
    qreal dropInset = 0;
    // Neubrutalism: a square face outlined in `ink` over a hard shadow
    // `offset` pixels to the bottom right; `shift` moves the face (and not
    // the shadow), up and left under the pointer, down and right when held.
    bool brutal = false;
    QColor ink;
    qreal offset = 0;
    qreal shift = 0;

    // Raised, in the window's colors.
    static Neu raised(const Colors& c, qreal depth);
    // Pressed in, floored with `fill`.
    static Neu pressed(const Colors& c, qreal depth, const QColor& fill);
};

// How far a raised shape's shadows reach past its face before they are
// under half an 8-bit level: the app's Theme.shadowReach.
int reach(qreal depth);

// The deepest raised shape whose shadows fit in `room` pixels, at most
// `wanted`. 0 when none does.
qreal depthFor(int room, qreal wanted);

// Draw a shape whose face is `face`. A raised shape's shadows fall up to
// reach(depth) outside it, so the face must be inset by that much from
// anything that clips.
void draw(QPainter* p, const QRect& face, const Neu& n);

// A one-pixel hairline just inside `face`, for keyboard focus.
void ring(QPainter* p, const QRect& face, qreal radius, const QColor& color);

} // namespace custard
