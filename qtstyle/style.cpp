#include "style.h"

#include "neu.h"

#include <QAbstractItemView>
#include <QAbstractSpinBox>
#include <QComboBox>
#include <QDir>
#include <QLineEdit>
#include <QPainter>
#include <QPainterPath>
#include <QPushButton>
#include <QSettings>
#include <QSlider>
#include <QStyleFactory>
#include <QStyleOption>
#include <QTabBar>
#include <QTreeView>

#include <algorithm>
#include <cmath>

namespace custard {

namespace {

// --- metrics ---------------------------------------------------------------

// Raised controls: buttons and closed combo boxes. Their shadows need
// reach(kDepth) pixels around the face, inside the widget.
constexpr qreal kDepth = 2;
// A held button sinks this deep.
constexpr qreal kHeld = 3;
// Text fields.
constexpr qreal kField = 3;
// The well around a list or text area. Shallow: the area's viewport covers
// all but the frame's width of it, and must not cut a shadow off.
constexpr qreal kFrame = 1;
// Hover deepens a raised control's shadows instead of moving anything.
constexpr qreal kHover = 1.3;

constexpr int kRadius = 8; // Theme.radiusSmall
constexpr int kFrameWidth = 3;
constexpr int kIndicator = 18;
constexpr int kArrowWidth = 22;
constexpr int kSpinButton = 20;
// The slider's handle face, and the room its shadows take around it.
constexpr int kHandle = 16;
constexpr qreal kHandleDepth = 2;

constexpr qreal kDisabled = 0.45;

int room()
{
    return reach(kDepth);
}

bool on(const QStyleOption* o, QStyle::StateFlag f)
{
    return o->state & f;
}

bool keyboardFocus(const QStyleOption* o)
{
    return on(o, QStyle::State_HasFocus) && on(o, QStyle::State_KeyboardFocusChange);
}

// The face of a raised control filling `r`, with the depth whose shadows
// fit around it. A control squeezed smaller than its size hint keeps its
// shadows whole by being shallower.
struct Face {
    QRect rect;
    qreal depth;
};

// The least a face keeps of its height when squeezed: shadows give way
// first, so the label still fits.
constexpr int kMinFace = 18;

Face raisedFace(const QRect& r, qreal wanted = kDepth)
{
    const int space = std::max(0, (std::min(r.width(), r.height()) - kMinFace) / 2);
    const int room = std::min(reach(wanted), space);
    const qreal depth = depthFor(room, wanted);
    return { r.adjusted(room, room, -room, -room), depth };
}

qreal radiusFor(const QRect& face, qreal wanted = kRadius)
{
    return std::min<qreal>(wanted, std::min(face.width(), face.height()) / 2.0);
}

// A raised control's face: pressed in while held or checked, otherwise
// raised, its shadows deeper under the pointer.
void button(QPainter* p, const QStyleOption* o, const QRect& r, bool sunk, bool hoverable = true)
{
    const Colors c = Colors::from(o->palette);
    const Face f = raisedFace(r);
    p->save();
    if (!on(o, QStyle::State_Enabled))
        p->setOpacity(kDisabled);
    Neu n;
    if (sunk) {
        n = Neu::pressed(c, kHeld, c.well);
    } else if (f.depth > 0) {
        n = Neu::raised(c, f.depth);
        if (hoverable && on(o, QStyle::State_MouseOver) && on(o, QStyle::State_Enabled))
            n.strength = kHover;
    } else {
        // No room for a shadow at all: a flat face with a hairline, as the
        // app draws without its shader.
        p->setRenderHint(QPainter::Antialiasing);
        p->setPen(wash(c.fg, 0.10));
        p->setBrush(c.bg);
        const qreal rad = radiusFor(f.rect);
        p->drawRoundedRect(QRectF(f.rect).adjusted(0.5, 0.5, -0.5, -0.5), rad, rad);
        p->restore();
        return;
    }
    n.radius = radiusFor(f.rect);
    draw(p, f.rect, n);
    p->restore();
    if (keyboardFocus(o))
        ring(p, f.rect, n.radius, wash(c.accent, 0.7));
}

// A text field's well, floored with the Base color.
void field(QPainter* p, const QStyleOption* o, const QRect& r, qreal depth = kField)
{
    const Colors c = Colors::from(o->palette);
    p->save();
    if (!on(o, QStyle::State_Enabled))
        p->setOpacity(kDisabled);
    Neu n = Neu::pressed(c, depth, c.base);
    n.radius = radiusFor(r);
    draw(p, r, n);
    p->restore();
    if (on(o, QStyle::State_HasFocus) && on(o, QStyle::State_Enabled))
        ring(p, r, n.radius, wash(c.accent, 0.7));
}

// A chevron pointing `dir`, centered in `r`.
void chevron(QPainter* p, const QRect& r, Qt::ArrowType dir, const QColor& color)
{
    const qreal s = std::clamp<qreal>(std::min(r.width(), r.height()) / 4.0, 2.5, 4.5);
    const QPointF m = QRectF(r).center();
    QPolygonF line;
    switch (dir) {
    case Qt::UpArrow:
        line << QPointF(m.x() - s, m.y() + s / 2) << QPointF(m.x(), m.y() - s / 2)
             << QPointF(m.x() + s, m.y() + s / 2);
        break;
    case Qt::DownArrow:
        line << QPointF(m.x() - s, m.y() - s / 2) << QPointF(m.x(), m.y() + s / 2)
             << QPointF(m.x() + s, m.y() - s / 2);
        break;
    case Qt::LeftArrow:
        line << QPointF(m.x() + s / 2, m.y() - s) << QPointF(m.x() - s / 2, m.y())
             << QPointF(m.x() + s / 2, m.y() + s);
        break;
    default:
        line << QPointF(m.x() - s / 2, m.y() - s) << QPointF(m.x() + s / 2, m.y())
             << QPointF(m.x() - s / 2, m.y() + s);
        break;
    }
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->setPen(QPen(color, 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p->setBrush(Qt::NoBrush);
    p->drawPolyline(line);
    p->restore();
}

// A rounded rectangle with only some corners rounded: the ends of a row
// that spans several cells.
void roundedSpan(QPainter* p, const QRect& r, qreal radius, bool roundLeft, bool roundRight,
                 const QBrush& brush)
{
    QRectF shape = r;
    if (!roundLeft)
        shape.adjust(-radius, 0, 0, 0);
    if (!roundRight)
        shape.adjust(0, 0, radius, 0);
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->setClipRect(r);
    p->setPen(Qt::NoPen);
    p->setBrush(brush);
    p->drawRoundedRect(shape, radius, radius);
    p->restore();
}

// --- the palette file ------------------------------------------------------

// ~/.config/qt6ct/colors/hyprcustard.conf, or what CUSTARD_QT_PALETTE names.
QString paletteFile()
{
    const QString named = qEnvironmentVariable("CUSTARD_QT_PALETTE");
    if (!named.isEmpty())
        return named;
    QString config = qEnvironmentVariable("XDG_CONFIG_HOME");
    if (config.isEmpty())
        config = QDir::homePath() + QStringLiteral("/.config");
    return config + QStringLiteral("/qt6ct/colors/hyprcustard.conf");
}

// The palette in qt6ct's color-scheme format: one color per role, in
// QPalette::ColorRole order, for each color group.
bool readPalette(QPalette* out)
{
    const QString path = paletteFile();
    if (!QFileInfo::exists(path))
        return false;
    QSettings s(path, QSettings::IniFormat);
    const struct {
        const char* key;
        QPalette::ColorGroup group;
    } groups[] = {
        { "ColorScheme/active_colors", QPalette::Active },
        { "ColorScheme/inactive_colors", QPalette::Inactive },
        { "ColorScheme/disabled_colors", QPalette::Disabled },
    };
    QPalette pal;
    for (const auto& g : groups) {
        const QStringList list = s.value(QLatin1String(g.key)).toStringList();
        // Qt 5's 21 roles at least; Qt 6.6 added the accent.
        if (list.size() < 21)
            return false;
        for (int i = 0; i < std::min<int>(list.size(), QPalette::NColorRoles); ++i) {
            const QColor color(list.at(i).trimmed());
            if (!color.isValid())
                return false;
            pal.setColor(g.group, QPalette::ColorRole(i), color);
        }
    }
    *out = pal;
    return true;
}

// Whether qt6ct (or qt5ct) is the platform theme: then the palette is
// qt6ct's to give, and it gives it from the same file.
bool underCt()
{
    const QString theme = qEnvironmentVariable("QT_QPA_PLATFORMTHEME").section(QLatin1Char(':'), 0, 0);
    return theme == QLatin1String("qt6ct") || theme == QLatin1String("qt5ct");
}

} // namespace

Style::Style()
    : QProxyStyle(QStyleFactory::create(QStringLiteral("Fusion")))
{
}

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

QPalette Style::standardPalette() const
{
    QPalette pal;
    if (readPalette(&pal))
        return pal;
    return QProxyStyle::standardPalette();
}

void Style::polish(QPalette& palette)
{
    QPalette pal;
    if (!underCt() && readPalette(&pal)) {
        palette = pal;
        return;
    }
    QProxyStyle::polish(palette);
}

void Style::polish(QWidget* w)
{
    QProxyStyle::polish(w);
    // Hover shading needs hover events.
    if (qobject_cast<QAbstractButton*>(w) || qobject_cast<QComboBox*>(w)
        || qobject_cast<QAbstractSpinBox*>(w) || qobject_cast<QAbstractSlider*>(w)
        || qobject_cast<QTabBar*>(w))
        w->setAttribute(Qt::WA_Hover);
}

// ---------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------

void Style::drawPrimitive(PrimitiveElement pe, const QStyleOption* opt, QPainter* p,
                          const QWidget* w) const
{
    switch (pe) {
    case PE_PanelButtonCommand:
        button(p, opt, opt->rect, on(opt, State_Sunken) || on(opt, State_On));
        return;

    case PE_FrameDefaultButton:
        return;

    case PE_PanelButtonTool: {
        // Tool buttons sit in tight rows, with no room for shadows: pressed
        // in when held or checked, a wash under the pointer, otherwise flat.
        const Colors c = Colors::from(opt->palette);
        const QRect r = opt->rect.adjusted(1, 1, -1, -1);
        if (on(opt, State_Sunken) || on(opt, State_On)) {
            Neu n = Neu::pressed(c, 2, c.well);
            n.radius = radiusFor(r, 6);
            draw(p, r, n);
        } else if (on(opt, State_MouseOver) && on(opt, State_Enabled)) {
            roundedSpan(p, r, radiusFor(r, 6), true, true, wash(c.fg, 0.08));
        } else if (on(opt, State_Raised)) {
            p->save();
            p->setRenderHint(QPainter::Antialiasing);
            p->setPen(wash(c.fg, 0.10));
            p->setBrush(Qt::NoBrush);
            const qreal rad = radiusFor(r, 6);
            p->drawRoundedRect(QRectF(r).adjusted(0.5, 0.5, -0.5, -0.5), rad, rad);
            p->restore();
        }
        return;
    }

    case PE_PanelLineEdit:
        if (const auto* f = qstyleoption_cast<const QStyleOptionFrame*>(opt)) {
            if (f->lineWidth > 0) {
                field(p, opt, opt->rect);
                return;
            }
            // A spin box's or combo box's own field: the well is theirs.
            if (w && w->parentWidget()
                && (qobject_cast<const QAbstractSpinBox*>(w->parentWidget())
                    || qobject_cast<const QComboBox*>(w->parentWidget())))
                return;
        }
        break;

    case PE_FrameLineEdit:
        return;

    case PE_Frame:
        if (const auto* f = qstyleoption_cast<const QStyleOptionFrame*>(opt)) {
            if (f->lineWidth > 0 && !(f->state & State_Raised)) {
                field(p, opt, opt->rect, kFrame);
                return;
            }
        }
        break;

    case PE_FrameFocusRect: {
        // Buttons, combo boxes and sliders draw their own ring; item views
        // show the current item by its selection.
        if (qobject_cast<const QAbstractButton*>(w) || qobject_cast<const QAbstractItemView*>(w)
            || (w && qobject_cast<const QAbstractItemView*>(w->parentWidget())))
            return;
        const Colors c = Colors::from(opt->palette);
        ring(p, opt->rect, 4, wash(c.accent, 0.7));
        return;
    }

    case PE_IndicatorCheckBox: {
        const Colors c = Colors::from(opt->palette);
        const QRect r = opt->rect;
        p->save();
        if (!on(opt, State_Enabled))
            p->setOpacity(kDisabled);
        Neu n = Neu::pressed(c, 2, c.base);
        n.radius = radiusFor(r, 5);
        draw(p, r, n);
        p->setRenderHint(QPainter::Antialiasing);
        p->setPen(QPen(c.accent, 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        const QRectF m = QRectF(r).adjusted(4.5, 4.5, -4.5, -4.5);
        if (on(opt, State_On)) {
            const QPointF pts[] = { { m.left(), m.center().y() },
                                    { m.left() + m.width() * 0.38, m.bottom() - 0.5 },
                                    { m.right(), m.top() + 1 } };
            p->drawPolyline(pts, 3);
        } else if (on(opt, State_NoChange)) {
            p->drawLine(QPointF(m.left(), m.center().y()), QPointF(m.right(), m.center().y()));
        }
        p->restore();
        if (keyboardFocus(opt))
            ring(p, r, n.radius, wash(c.accent, 0.7));
        else if (on(opt, State_MouseOver) && on(opt, State_Enabled))
            ring(p, r, n.radius, wash(c.accent, 0.35));
        return;
    }

    case PE_IndicatorRadioButton: {
        const Colors c = Colors::from(opt->palette);
        const int s = std::min(opt->rect.width(), opt->rect.height());
        const QRect r(opt->rect.x() + (opt->rect.width() - s) / 2,
                      opt->rect.y() + (opt->rect.height() - s) / 2, s, s);
        p->save();
        if (!on(opt, State_Enabled))
            p->setOpacity(kDisabled);
        Neu n = Neu::pressed(c, 2, c.base);
        n.radius = s / 2.0;
        draw(p, r, n);
        if (on(opt, State_On)) {
            p->setRenderHint(QPainter::Antialiasing);
            p->setPen(Qt::NoPen);
            p->setBrush(c.accent);
            p->drawEllipse(QRectF(r).center(), s * 0.2, s * 0.2);
        }
        p->restore();
        if (keyboardFocus(opt))
            ring(p, r, n.radius, wash(c.accent, 0.7));
        else if (on(opt, State_MouseOver) && on(opt, State_Enabled))
            ring(p, r, n.radius, wash(c.accent, 0.35));
        return;
    }

    case PE_IndicatorArrowUp:
    case PE_IndicatorArrowDown:
    case PE_IndicatorArrowLeft:
    case PE_IndicatorArrowRight: {
        const Colors c = Colors::from(opt->palette);
        const Qt::ArrowType dir = pe == PE_IndicatorArrowUp     ? Qt::UpArrow
                                  : pe == PE_IndicatorArrowDown ? Qt::DownArrow
                                  : pe == PE_IndicatorArrowLeft ? Qt::LeftArrow
                                                                : Qt::RightArrow;
        chevron(p, opt->rect, dir, on(opt, State_Enabled) ? c.fg : c.muted);
        return;
    }

    case PE_PanelItemViewRow:
        // A tree's branch area, left of the first cell: when the row is
        // selected it is where the selection's rounded left end goes.
        if (const auto* v = qstyleoption_cast<const QStyleOptionViewItem*>(opt)) {
            if (on(opt, State_Selected) && styleHint(SH_ItemView_ShowDecorationSelected, opt, w)) {
                const bool ltr = v->direction != Qt::RightToLeft;
                roundedSpan(p, v->rect, radiusFor(v->rect, 6), ltr, !ltr,
                            opt->palette.brush(QPalette::Highlight));
                return;
            }
        }
        break;

    case PE_PanelItemViewItem:
        if (const auto* v = qstyleoption_cast<const QStyleOptionViewItem*>(opt)) {
            if (v->backgroundBrush.style() != Qt::NoBrush)
                p->fillRect(v->rect, v->backgroundBrush);
            const bool selected = on(opt, State_Selected);
            const bool hover = on(opt, State_MouseOver) && on(opt, State_Enabled);
            if (!selected && !hover)
                return;
            const Colors c = Colors::from(opt->palette);
            const auto pos = v->viewItemPosition;
            // In a tree whose rows start with a branch area, a selected
            // row's left end is drawn there instead (PE_PanelItemViewRow).
            const auto* tree = qobject_cast<const QTreeView*>(w);
            const bool branchFirst = selected && tree && tree->rootIsDecorated()
                                     && styleHint(SH_ItemView_ShowDecorationSelected, opt, w);
            const bool left = !branchFirst
                              && (pos == QStyleOptionViewItem::Beginning
                                  || pos == QStyleOptionViewItem::OnlyOne
                                  || pos == QStyleOptionViewItem::Invalid);
            const bool right = pos == QStyleOptionViewItem::End
                               || pos == QStyleOptionViewItem::OnlyOne
                               || pos == QStyleOptionViewItem::Invalid;
            const bool ltr = v->direction != Qt::RightToLeft;
            const QBrush brush = selected ? opt->palette.brush(QPalette::Highlight)
                                          : QBrush(wash(c.fg, 0.07));
            roundedSpan(p, v->rect, radiusFor(v->rect, 6), ltr ? left : right, ltr ? right : left,
                        brush);
            return;
        }
        break;

    case PE_FrameTabWidget:
    case PE_FrameTabBarBase:
        return;

    default:
        break;
    }
    QProxyStyle::drawPrimitive(pe, opt, p, w);
}

// ---------------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------------

void Style::drawControl(ControlElement ce, const QStyleOption* opt, QPainter* p,
                        const QWidget* w) const
{
    switch (ce) {
    case CE_PushButtonBevel:
        if (const auto* b = qstyleoption_cast<const QStyleOptionButton*>(opt)) {
            const bool sunk = on(opt, State_Sunken) || on(opt, State_On);
            if ((b->features & QStyleOptionButton::Flat) && !sunk) {
                if (on(opt, State_MouseOver) && on(opt, State_Enabled)) {
                    const Colors c = Colors::from(opt->palette);
                    const QRect r = raisedFace(opt->rect).rect;
                    roundedSpan(p, r, radiusFor(r), true, true, wash(c.fg, 0.07));
                }
            } else {
                drawPrimitive(PE_PanelButtonCommand, opt, p, w);
            }
            if (b->features & QStyleOptionButton::HasMenu) {
                const QRect face = raisedFace(opt->rect).rect;
                const int mbi = pixelMetric(PM_MenuButtonIndicator, opt, w);
                QRect arrow(face.right() - mbi - 4, face.top(), mbi, face.height());
                arrow = visualRect(opt->direction, opt->rect, arrow);
                const Colors c = Colors::from(opt->palette);
                chevron(p, arrow, Qt::DownArrow, on(opt, State_Enabled) ? c.fg : c.muted);
            }
            return;
        }
        break;

    case CE_PushButtonLabel:
        if (const auto* b = qstyleoption_cast<const QStyleOptionButton*>(opt)) {
            // The default button's text is in the accent, as the app's
            // primary buttons are.
            if ((b->features & QStyleOptionButton::DefaultButton) && on(opt, State_Enabled)) {
                QStyleOptionButton copy = *b;
                copy.palette.setColor(QPalette::ButtonText, Colors::from(opt->palette).accent);
                QProxyStyle::drawControl(ce, &copy, p, w);
                return;
            }
        }
        break;

    case CE_TabBarTabShape:
        if (const auto* t = qstyleoption_cast<const QStyleOptionTab*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            const QRect r = t->rect.adjusted(2, 2, -2, -2);
            if (on(opt, State_Selected)) {
                Neu n = Neu::pressed(c, kHeld, c.well);
                n.radius = radiusFor(r);
                draw(p, r, n);
            } else if (on(opt, State_MouseOver) && on(opt, State_Enabled)) {
                roundedSpan(p, r, radiusFor(r), true, true, wash(c.fg, 0.06));
            }
            return;
        }
        break;

    case CE_TabBarTabLabel:
        if (const auto* t = qstyleoption_cast<const QStyleOptionTab*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            QStyleOptionTab copy = *t;
            // The chosen tab's text is in the accent; the rest are muted
            // until the pointer is on them.
            const QColor text = on(opt, State_Selected)    ? c.accent
                                : on(opt, State_MouseOver) ? c.fg
                                                           : c.muted;
            copy.palette.setColor(QPalette::WindowText, text);
            copy.palette.setColor(QPalette::ButtonText, text);
            // Its focus is shown by its own ring, not a box around the text.
            copy.state &= ~State_HasFocus;
            QProxyStyle::drawControl(ce, &copy, p, w);
            if (keyboardFocus(opt))
                ring(p, t->rect.adjusted(2, 2, -2, -2), kRadius, wash(c.accent, 0.7));
            return;
        }
        break;

    case CE_ProgressBarGroove: {
        const Colors c = Colors::from(opt->palette);
        Neu n = Neu::pressed(c, 2, c.base);
        n.radius = radiusFor(opt->rect);
        p->save();
        if (!on(opt, State_Enabled))
            p->setOpacity(kDisabled);
        draw(p, opt->rect, n);
        p->restore();
        return;
    }

    case CE_ProgressBarContents:
        if (const auto* b = qstyleoption_cast<const QStyleOptionProgressBar*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            const QRect track = b->rect.adjusted(3, 3, -3, -3);
            const bool horizontal = b->state & State_Horizontal;
            const qreal rad = radiusFor(track, 6);
            const QColor color = on(opt, State_Enabled) ? c.accent : c.muted;
            if (b->minimum == b->maximum) {
                // Busy, with no measure of how far: a still wash. Nothing
                // slides back and forth.
                roundedSpan(p, track, rad, true, true, wash(color, 0.35));
                return;
            }
            const qreal span = qreal(b->maximum) - b->minimum;
            const qreal done = std::clamp((qreal(b->progress) - b->minimum) / span, 0.0, 1.0);
            if (done <= 0)
                return;
            QRect bar = track;
            if (horizontal) {
                const int len = std::max(track.height(), int(std::lround(track.width() * done)));
                const bool fromRight = b->invertedAppearance != (b->direction == Qt::RightToLeft);
                bar.setWidth(std::min(len, track.width()));
                if (fromRight)
                    bar.moveRight(track.right());
            } else {
                const int len = std::max(track.width(), int(std::lround(track.height() * done)));
                bar.setHeight(std::min(len, track.height()));
                // Upward unless inverted, as Qt fills a vertical bar.
                if (!b->invertedAppearance)
                    bar.moveBottom(track.bottom());
            }
            roundedSpan(p, bar, radiusFor(bar, 6), true, true, color);
            return;
        }
        break;

    default:
        break;
    }
    QProxyStyle::drawControl(ce, opt, p, w);
}

// ---------------------------------------------------------------------------
// Complex controls
// ---------------------------------------------------------------------------

void Style::drawComplexControl(ComplexControl cc, const QStyleOptionComplex* opt, QPainter* p,
                               const QWidget* w) const
{
    switch (cc) {
    case CC_ComboBox:
        if (const auto* cb = qstyleoption_cast<const QStyleOptionComboBox*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            if (cb->editable) {
                if (cb->frame)
                    field(p, opt, opt->rect);
            } else {
                // Pressed in while its list is open.
                const bool sunk = on(opt, State_On) || on(opt, State_Sunken);
                button(p, opt, opt->rect, sunk);
            }
            if (cb->subControls & SC_ComboBoxArrow) {
                const QRect arrow = subControlRect(cc, opt, SC_ComboBoxArrow, w);
                chevron(p, arrow, Qt::DownArrow, on(opt, State_Enabled) ? c.fg : c.muted);
            }
            return;
        }
        break;

    case CC_SpinBox:
        if (const auto* sb = qstyleoption_cast<const QStyleOptionSpinBox*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            if (sb->frame)
                field(p, opt, opt->rect);
            if (sb->buttonSymbols == QAbstractSpinBox::NoButtons)
                return;
            const auto one = [&](SubControl sc, QAbstractSpinBox::StepEnabledFlag step, Qt::ArrowType dir) {
                const QRect r = subControlRect(cc, opt, sc, w);
                const bool enabled = on(opt, State_Enabled) && (sb->stepEnabled & step);
                const bool active = enabled && (sb->activeSubControls & sc)
                                    && (on(opt, State_MouseOver) || on(opt, State_Sunken));
                const QColor color = !enabled ? c.muted : active ? c.accent : c.fg;
                if (sb->buttonSymbols == QAbstractSpinBox::PlusMinus) {
                    p->save();
                    p->setRenderHint(QPainter::Antialiasing);
                    p->setPen(QPen(color, 1.6, Qt::SolidLine, Qt::RoundCap));
                    const QPointF m = QRectF(r).center();
                    const qreal s = 3.5;
                    p->drawLine(QPointF(m.x() - s, m.y()), QPointF(m.x() + s, m.y()));
                    if (dir == Qt::UpArrow)
                        p->drawLine(QPointF(m.x(), m.y() - s), QPointF(m.x(), m.y() + s));
                    p->restore();
                } else {
                    chevron(p, r, dir, color);
                }
            };
            one(SC_SpinBoxUp, QAbstractSpinBox::StepUpEnabled, Qt::UpArrow);
            one(SC_SpinBoxDown, QAbstractSpinBox::StepDownEnabled, Qt::DownArrow);
            return;
        }
        break;

    case CC_Slider:
        if (const auto* s = qstyleoption_cast<const QStyleOptionSlider*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            const bool horizontal = s->orientation == Qt::Horizontal;
            const QRect groove = subControlRect(cc, opt, SC_SliderGroove, w);
            const QRect handle = subControlRect(cc, opt, SC_SliderHandle, w);
            const int pad = (pixelMetric(PM_SliderLength, opt, w) - kHandle) / 2;
            const QPoint mid = handle.center();
            const int thick = 8;
            p->save();
            if (!on(opt, State_Enabled))
                p->setOpacity(kDisabled);

            if (s->subControls & SC_SliderGroove) {
                QRect track = horizontal
                    ? QRect(groove.left() + pad, groove.center().y() - thick / 2 + 1,
                            groove.width() - 2 * pad, thick)
                    : QRect(groove.center().x() - thick / 2 + 1, groove.top() + pad, thick,
                            groove.height() - 2 * pad);
                Neu n = Neu::pressed(c, 2, c.base);
                n.radius = thick / 2.0;
                draw(p, track, n);
                // The filled part, from the minimum's end to the handle.
                QRect fill = track;
                if (horizontal) {
                    if (s->upsideDown)
                        fill.setLeft(mid.x());
                    else
                        fill.setRight(mid.x());
                } else {
                    if (s->upsideDown)
                        fill.setTop(mid.y());
                    else
                        fill.setBottom(mid.y());
                }
                if (fill.isValid())
                    roundedSpan(p, fill, thick / 2.0, true, true,
                                wash(on(opt, State_Enabled) ? c.accent : c.muted, 0.7));
            }

            if ((s->subControls & SC_SliderTickmarks) && s->tickPosition != QSlider::NoTicks) {
                const int len = pixelMetric(PM_SliderLength, opt, w);
                const int available = (horizontal ? groove.width() : groove.height()) - len;
                int interval = s->tickInterval > 0 ? s->tickInterval : s->pageStep;
                if (interval <= 0)
                    interval = 1;
                p->setPen(QPen(wash(c.fg, 0.35), 1));
                // A tick every interval, but never closer than 3 pixels.
                const qreal range = std::max(1, s->maximum - s->minimum);
                const qreal gap = available * interval / range;
                if (gap >= 3) {
                    for (int v = s->minimum; v <= s->maximum; v += interval) {
                        const int at = sliderPositionFromValue(s->minimum, s->maximum, v, available,
                                                               s->upsideDown)
                                       + len / 2;
                        const auto tick = [&](bool before) {
                            if (horizontal) {
                                const int x = groove.left() + at;
                                const int y = before ? groove.top() + 1 : groove.bottom() - 4;
                                p->drawLine(x, y, x, y + 3);
                            } else {
                                const int y = groove.top() + at;
                                const int x = before ? groove.left() + 1 : groove.right() - 4;
                                p->drawLine(x, y, x + 3, y);
                            }
                        };
                        if (s->tickPosition & QSlider::TicksAbove)
                            tick(true);
                        if (s->tickPosition & QSlider::TicksBelow)
                            tick(false);
                        if (v > s->maximum - interval)
                            break;
                    }
                }
            }

            if (s->subControls & SC_SliderHandle) {
                const QRect face(mid.x() - kHandle / 2 + 1, mid.y() - kHandle / 2 + 1, kHandle, kHandle);
                const bool held = (s->activeSubControls & SC_SliderHandle) && on(opt, State_Sunken);
                Neu n = Neu::raised(c, held ? 1 : kHandleDepth);
                n.radius = kHandle / 2.0;
                if (!held && (s->activeSubControls & SC_SliderHandle) && on(opt, State_MouseOver))
                    n.strength = kHover;
                draw(p, face, n);
                p->setRenderHint(QPainter::Antialiasing);
                p->setPen(Qt::NoPen);
                p->setBrush(on(opt, State_Enabled) ? c.accent : c.muted);
                p->drawEllipse(QRectF(face).center(), 3, 3);
                if (keyboardFocus(opt))
                    ring(p, face, n.radius, wash(c.accent, 0.7));
            }
            p->restore();
            return;
        }
        break;

    default:
        break;
    }
    QProxyStyle::drawComplexControl(cc, opt, p, w);
}

QRect Style::subControlRect(ComplexControl cc, const QStyleOptionComplex* opt, SubControl sc,
                            const QWidget* w) const
{
    switch (cc) {
    case CC_ComboBox:
        if (const auto* cb = qstyleoption_cast<const QStyleOptionComboBox*>(opt)) {
            const QRect r = cb->rect;
            const QRect face = cb->editable ? r : raisedFace(r).rect;
            QRect out;
            switch (sc) {
            case SC_ComboBoxFrame:
                out = r;
                break;
            case SC_ComboBoxArrow:
                out = QRect(face.right() - kArrowWidth + 1, face.top(), kArrowWidth, face.height());
                break;
            case SC_ComboBoxEditField:
                out = cb->editable
                    ? face.adjusted(kFrameWidth + 4, kFrameWidth, -kArrowWidth, -kFrameWidth)
                    : face.adjusted(10, 1, -kArrowWidth, -1);
                break;
            case SC_ComboBoxListBoxPopup:
                // The list opens under the face, as wide as it.
                out = face;
                break;
            default:
                return QProxyStyle::subControlRect(cc, opt, sc, w);
            }
            return visualRect(cb->direction, r, out);
        }
        break;

    case CC_SpinBox:
        if (const auto* sb = qstyleoption_cast<const QStyleOptionSpinBox*>(opt)) {
            const QRect r = sb->rect;
            const int fw = sb->frame ? kFrameWidth : 0;
            const bool buttons = sb->buttonSymbols != QAbstractSpinBox::NoButtons;
            const int bw = buttons ? kSpinButton : 0;
            const int inner = r.height() - 2 * fw;
            QRect out;
            switch (sc) {
            case SC_SpinBoxFrame:
                out = r;
                break;
            case SC_SpinBoxUp:
                if (!buttons)
                    return {};
                out = QRect(r.right() - fw - bw + 1, r.top() + fw, bw, inner / 2);
                break;
            case SC_SpinBoxDown:
                if (!buttons)
                    return {};
                out = QRect(r.right() - fw - bw + 1, r.top() + fw + inner / 2, bw, inner - inner / 2);
                break;
            case SC_SpinBoxEditField:
                out = r.adjusted(fw + 4, fw, -(fw + bw + (buttons ? 0 : 4)), -fw);
                break;
            default:
                return QProxyStyle::subControlRect(cc, opt, sc, w);
            }
            return visualRect(sb->direction, r, out);
        }
        break;

    case CC_Slider:
        if (const auto* s = qstyleoption_cast<const QStyleOptionSlider*>(opt)) {
            const QRect r = s->rect;
            const bool horizontal = s->orientation == Qt::Horizontal;
            const int len = pixelMetric(PM_SliderLength, opt, w);
            const int thick = pixelMetric(PM_SliderThickness, opt, w);
            const QRect groove = horizontal
                ? QRect(r.x(), r.y() + (r.height() - thick) / 2, r.width(), thick)
                : QRect(r.x() + (r.width() - thick) / 2, r.y(), thick, r.height());
            switch (sc) {
            case SC_SliderGroove:
                return groove;
            case SC_SliderHandle: {
                const int span = (horizontal ? r.width() : r.height()) - len;
                const int pos = sliderPositionFromValue(s->minimum, s->maximum, s->sliderPosition,
                                                        span, s->upsideDown);
                return horizontal ? QRect(r.x() + pos, groove.y(), len, thick)
                                  : QRect(groove.x(), r.y() + pos, thick, len);
            }
            case SC_SliderTickmarks:
                return r;
            default:
                break;
            }
        }
        break;

    default:
        break;
    }
    return QProxyStyle::subControlRect(cc, opt, sc, w);
}

QRect Style::subElementRect(SubElement se, const QStyleOption* opt, const QWidget* w) const
{
    switch (se) {
    case SE_PushButtonContents: {
        const QRect face = raisedFace(opt->rect).rect;
        return face.adjusted(8, 2, -8, -2);
    }
    case SE_PushButtonFocusRect:
        return raisedFace(opt->rect).rect;
    default:
        break;
    }
    return QProxyStyle::subElementRect(se, opt, w);
}

QSize Style::sizeFromContents(ContentsType ct, const QStyleOption* opt, const QSize& contents,
                              const QWidget* w) const
{
    const int R = room();
    switch (ct) {
    case CT_PushButton:
        if (const auto* b = qstyleoption_cast<const QStyleOptionButton*>(opt)) {
            int width = contents.width() + 2 * 14 + 2 * R;
            const int height = std::max(contents.height(), 16) + 2 * 5 + 2 * R;
            if (!b->text.isEmpty())
                width = std::max(width, 72 + 2 * R);
            return { width, height };
        }
        break;

    case CT_ComboBox:
        if (const auto* cb = qstyleoption_cast<const QStyleOptionComboBox*>(opt)) {
            const int room = cb->editable ? 0 : R;
            const int pad = cb->editable ? kFrameWidth + 4 : 10;
            return { contents.width() + pad + kArrowWidth + 2 * room + 4,
                     std::max(contents.height(), 16) + 2 * 5 + 2 * room };
        }
        break;

    case CT_SpinBox:
        if (const auto* sb = qstyleoption_cast<const QStyleOptionSpinBox*>(opt)) {
            const int fw = sb->frame ? kFrameWidth : 0;
            const int bw = sb->buttonSymbols != QAbstractSpinBox::NoButtons ? kSpinButton : 4;
            return { contents.width() + 2 * fw + 4 + bw, std::max(contents.height() + 2 * fw, 26) };
        }
        break;

    case CT_LineEdit:
        if (const auto* f = qstyleoption_cast<const QStyleOptionFrame*>(opt)) {
            if (f->lineWidth > 0)
                return { contents.width() + 2 * kFrameWidth + 8,
                         std::max(contents.height() + 2 * kFrameWidth + 2, 26) };
        }
        break;

    case CT_TabBarTab: {
        const QSize s = QProxyStyle::sizeFromContents(ct, opt, contents, w);
        return { s.width(), std::max(s.height(), 30) };
    }

    default:
        break;
    }
    return QProxyStyle::sizeFromContents(ct, opt, contents, w);
}

int Style::pixelMetric(PixelMetric pm, const QStyleOption* opt, const QWidget* w) const
{
    switch (pm) {
    case PM_DefaultFrameWidth:
        return kFrameWidth;
    case PM_ButtonDefaultIndicator:
    case PM_ButtonShiftHorizontal:
    case PM_ButtonShiftVertical:
    case PM_TabBarTabShiftHorizontal:
    case PM_TabBarTabShiftVertical:
    case PM_TabBarBaseOverlap:
        // Nothing shifts when pressed or chosen.
        return 0;
    case PM_IndicatorWidth:
    case PM_IndicatorHeight:
    case PM_ExclusiveIndicatorWidth:
    case PM_ExclusiveIndicatorHeight:
        return kIndicator;
    case PM_SliderThickness:
    case PM_SliderLength:
    case PM_SliderControlThickness:
        return kHandle + 2 * reach(kHandleDepth);
    case PM_TabBarTabHSpace:
        return 28;
    case PM_TabBarTabVSpace:
        return 14;
    default:
        break;
    }
    return QProxyStyle::pixelMetric(pm, opt, w);
}

int Style::styleHint(StyleHint sh, const QStyleOption* opt, const QWidget* w,
                     QStyleHintReturn* ret) const
{
    switch (sh) {
    // A plain list under the combo box, scrolled to the current item, not
    // a popup over it with arrows that scroll while the pointer is on them.
    case SH_ComboBox_Popup:
    // Scrollbars stay as they are: none that appear, grow or hide as the
    // pointer passes.
    case SH_ScrollBar_Transient:
    case SH_EtchDisabledText:
        return 0;
    default:
        break;
    }
    return QProxyStyle::styleHint(sh, opt, w, ret);
}

} // namespace custard
