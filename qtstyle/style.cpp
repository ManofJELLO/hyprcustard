#include "style.h"

#include "neu.h"
#include "spec.h"

#include <QAbstractItemView>
#include <QAbstractSpinBox>
#include <QApplication>
#include <QCalendarWidget>
#include <QComboBox>
#include <QDir>
#include <QFileInfo>
#include <QLineEdit>
#include <QMdiArea>
#include <QPaintEvent>
#include <QMenu>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QPlainTextEdit>
#include <QPushButton>
#include <QScrollArea>
#include <QSettings>
#include <QSlider>
#include <QStyleFactory>
#include <QStyleOption>
#include <QTabBar>
#include <QTextEdit>
#include <QTextCharFormat>
#include <QToolBox>
#include <QToolButton>
#include <QTreeView>

#include <algorithm>
#include <cmath>

namespace custard {

namespace {

// --- metrics ---------------------------------------------------------------

// Raised controls: buttons and closed combo boxes. Their shadows need
// reach(kDepth) pixels around the face, inside the widget.
constexpr qreal kDepth = spec::depthNormal;
// Group boxes: cards, as deep as the app's.
constexpr qreal kCardDepth = spec::depthCard;
// A held button sinks this deep.
constexpr qreal kHeld = 4;
// Text fields; deeper while typed in.
constexpr qreal kField = 3;
constexpr qreal kFieldFocus = 5;
// Small pressed-in shapes: check boxes, radio buttons, tracks.
constexpr qreal kSmallWell = 2.5;
// The well around a list or text area. Shallow: the area's viewport covers
// all but the frame's width of it, and must not cut a shadow off.
constexpr qreal kFrame = 1;
// Hover deepens a raised control's shadows instead of moving anything.
constexpr qreal kHover = 1.4;
// Keyboard focus: lifted further still. There are no outlines: state shows
// as depth, and as the accent on text and dots.
constexpr qreal kFocus = 1.8;

constexpr int kRadius = 8; // Theme.radiusSmall
constexpr int kFrameWidth = 3;
constexpr int kIndicator = 18;
constexpr int kArrowWidth = 22;
constexpr int kSpinButton = 20;
// The slider's handle face, and the room its shadows take around it.
constexpr int kHandle = 16;
constexpr qreal kHandleDepth = 3;

constexpr qreal kDisabled = 0.45;

// Scrollbars: a pressed-in track, the handle a bar inside it. The same
// width whether or not the pointer is near.
constexpr int kScrollBar = 14;
constexpr int kScrollBarMin = 32;

// Menus: the space at a row's ends, the check column, the arrow column,
// and the gap between a row's text and its shortcut.
constexpr int kMenuPad = 8;
constexpr int kMenuCheck = 16;
constexpr int kMenuArrow = 16;
constexpr int kMenuKeysGap = 24;
constexpr int kMenuRow = 28;

constexpr int kCardRadius = 12; // Theme.radius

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

// Frosted acrylic's chosen tab: a sheet lifted above the rest, its face
// inset by its shadow's reach, less at the top, since the shadow falls down.
constexpr qreal kLiftedTab = 1.5;
QRect liftedTab(const QRect& r)
{
    const int room = std::max(0, reach(kLiftedTab) - 2);
    return r.adjusted(room, room / 2, -room, -room);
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
    if (brutalLook())
        wanted = spec::brutalRadius;
    return std::min<qreal>(wanted, std::min(face.width(), face.height()) / 2.0);
}

// Neubrutalism: how far a push button's face has moved, right and down:
// up and left under the pointer, down into its shadow while held.
qreal brutalShift(const QStyleOption* o, qreal depth)
{
    if (!on(o, QStyle::State_Enabled))
        return 0;
    if (on(o, QStyle::State_Sunken))
        return Neu::raised(Colors::from(o->palette), depth).offset;
    if (on(o, QStyle::State_MouseOver))
        return -spec::brutalLift;
    return 0;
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
    if (c.brutal && f.depth > 0) {
        // Raised, checked or not: a checked one is filled with the accent.
        // A faded one lies flat, its shadow would show through.
        n = Neu::raised(c, f.depth);
        if (on(o, QStyle::State_On) && on(o, QStyle::State_Enabled))
            n.fill = c.pop;
        if (!on(o, QStyle::State_Enabled))
            n.offset = 0;
        n.shift = hoverable || on(o, QStyle::State_Sunken) ? brutalShift(o, f.depth) : 0;
    } else if (sunk) {
        n = Neu::pressed(c, kHeld, c.well);
    } else if (f.depth > 0) {
        n = Neu::raised(c, f.depth);
        if (keyboardFocus(o))
            n.strength = kFocus;
        else if (hoverable && on(o, QStyle::State_MouseOver) && on(o, QStyle::State_Enabled))
            n.strength = kHover;
    } else {
        // No room for a shadow at all: a flat face with a hairline, as the
        // app draws without its shader.
        p->setRenderHint(QPainter::Antialiasing);
        p->setPen(wash(c.fg, 0.10));
        p->setBrush(c.face);
        const qreal rad = radiusFor(f.rect);
        p->drawRoundedRect(QRectF(f.rect).adjusted(0.5, 0.5, -0.5, -0.5), rad, rad);
        p->restore();
        return;
    }
    n.radius = radiusFor(f.rect);
    draw(p, f.rect, n);
    p->restore();
}

// A check box's or radio button's well: deeper under the pointer, and
// deeper still with keyboard focus.
qreal indicatorDepth(const QStyleOption* o)
{
    if (keyboardFocus(o))
        return kSmallWell + 1.5;
    if (on(o, QStyle::State_MouseOver) && on(o, QStyle::State_Enabled))
        return kSmallWell + 0.75;
    return kSmallWell;
}

// A text field's well, floored with the Base color.
void field(QPainter* p, const QStyleOption* o, const QRect& r, qreal depth = kField)
{
    const Colors c = Colors::from(o->palette);
    p->save();
    if (!on(o, QStyle::State_Enabled))
        p->setOpacity(kDisabled);
    const bool focus = on(o, QStyle::State_HasFocus) && on(o, QStyle::State_Enabled);
    Neu n = Neu::pressed(c, focus ? depth + (kFieldFocus - kField) : depth, c.base);
    n.radius = radiusFor(r);
    draw(p, r, n);
    p->restore();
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

// The list a combo box opens: an item view in Qt's popup for it.
bool comboList(const QWidget* w)
{
    return w && w->parentWidget() && w->parentWidget()->inherits("QComboBoxPrivateContainer");
}

// The edge of an opaque popup, where no shadow can set it apart.
QColor popupEdge(const Colors& c)
{
    return wash(c.fg, 0.14);
}

// --- popups ----------------------------------------------------------------
//
// Menus, tooltips and a combo box's list are windows of their own. Where
// windows are composited they are see-through: a rounded card with a shadow
// falling right and down, into room left for it at the window's right and
// bottom edges, so the card's top left still meets what opened it. At under
// full opacity, Hyprland's blur (Blur > Popups) shows through. Elsewhere an
// X server with no compositor would show the clear parts black, so they
// stay square and opaque.

// As the app's dropdown stands out.
constexpr qreal kPopupDepth = spec::depthPopup;
const char* const kSeeThrough = "custard-see-through";

int popupShadow()
{
    return reach(kPopupDepth);
}

// Wayland composites every window. Offscreen, for the gallery and the app's
// previews, draws them as they would look there.
bool translucentPopups()
{
    static const bool yes = [] {
        const QString platform = QGuiApplication::platformName();
        return platform.startsWith(QLatin1String("wayland")) || platform == QLatin1String("offscreen");
    }();
    return yes;
}

bool popupKind(const QWidget* w)
{
    return qobject_cast<const QMenu*>(w)
           || (w && (w->inherits("QTipLabel") || w->inherits("QComboBoxPrivateContainer")));
}

// Whether this style made `w` a see-through popup.
bool seeThrough(const QWidget* w)
{
    return w && w->property(kSeeThrough).toBool();
}

// ~/.config/hyprcustard/custard.conf, which the app's GTK and Qt page
// writes, or what CUSTARD_STYLE_CONF names.
QString styleConf()
{
    const QString named = qEnvironmentVariable("CUSTARD_STYLE_CONF");
    if (!named.isEmpty())
        return named;
    QString config = qEnvironmentVariable("XDG_CONFIG_HOME");
    if (config.isEmpty())
        config = QDir::homePath() + QStringLiteral("/.config");
    return config + QStringLiteral("/hyprcustard/custard.conf");
}

// How opaque a see-through popup's card is: [Popups] opacity, in percent,
// 30 to 100. Read again whenever the file changes, so open apps follow it
// from their next popup.
qreal popupOpacity()
{
    static QString path;
    static QDateTime stamp;
    static qreal value = 1;
    const QString now = styleConf();
    const QFileInfo info(now);
    const QDateTime changed = info.exists() ? info.lastModified() : QDateTime();
    if (now != path || changed != stamp) {
        path = now;
        stamp = changed;
        value = 1;
        if (info.exists()) {
            bool ok = false;
            const int percent = QSettings(now, QSettings::IniFormat).value(QStringLiteral("Popups/opacity")).toInt(&ok);
            if (ok)
                value = std::clamp(percent, 30, 100) / 100.0;
        }
    }
    return value;
}

// The card in a popup window `r`.
QRect popupCard(const QWidget* w, const QRect& r)
{
    const int s = popupShadow();
    return seeThrough(w) ? r.adjusted(0, 0, -s, -s) : r;
}

// In the Frosted acrylic look, a see-through popup's opacity in all, the
// same as a card's on a `dark` or light window; 0 in the neumorphic look.
// Below, with the look.
qreal popupFrost(bool dark);
// In that look, a see-through window's tint, as custard.conf sets it.
qreal windowTint();

// A popup's card, filled with `fill`, and its edge. In the Frosted acrylic
// look it is a frosted card, as a window's are: as see-through as they
// are, whatever [Popups] opacity says, lit along its rim, and its shadow
// cast straight down.
void popupPanel(QPainter* p, const QWidget* w, const QRect& r, const QColor& fill)
{
    if (!seeThrough(w)) {
        p->fillRect(r, fill);
        return;
    }
    const qreal frost = popupFrost(luma(fill) < 0.5);
    Neu n;
    n.depth = kPopupDepth;
    n.radius = kRadius;
    if (brutalLook()) {
        // Opaque, outlined, over the large hard shadow.
        n.brutal = true;
        n.ink = shade(fill, spec::brutalInkShade);
        n.offset = std::min<qreal>(spec::brutalShadowLarge, popupShadow());
        n.fill = fill;
        draw(p, popupCard(w, r), n);
        return;
    }
    n.fill = wash(fill, frost > 0 ? frost : popupOpacity());
    // Under the 0.2 alpha below which Hyprland's popup blur leaves a pixel
    // alone (popups_ignorealpha), so the shadow is not blurred.
    n.dark = QColor::fromRgbF(0, 0, 0, 0.22f);
    n.light = Qt::transparent;
    n.ground = Qt::transparent;
    if (frost > 0) {
        n.glass = true;
        n.light = QColor::fromRgbF(1, 1, 1, float(spec::acrylicRimAlpha(luma(fill) < 0.5)));
        // The window ends at the card's left edge, where the popup meets
        // what opened it: the shadow is drawn in from the sides far enough
        // to fade out before it.
        n.dropInset = 2 * kPopupDepth;
    }
    draw(p, popupCard(w, r), n);
}

// An opaque popup's edge. A see-through card has none: its shadow and its
// lighter face set it apart.
void popupRing(QPainter* p, const QWidget* w, const QRect& r, const QColor& edge)
{
    if (!seeThrough(w))
        ring(p, popupCard(w, r), 0, edge);
}

// A popup's face: in a dark scheme a shade lighter than the window, as a
// surface nearer the light is, since a shadow hardly shows on a dark one.
// In the Frosted acrylic look, the color a card has on a frosted window:
// its own coat over the window's tint, at full strength (popupPanel gives
// it the card's opacity).
QColor popupFace(const Colors& c)
{
    if (c.brutal)
        return c.face;
    const qreal frost = popupFrost(c.dark);
    if (frost <= 0)
        return c.dark ? shade(c.bg, spec::neuPopupShade) : c.bg;
    const qreal tint = windowTint();
    const qreal coat = (frost - tint) / (1 - tint);
    const QColor face = shade(c.bg, spec::acrylicFaceShade(c.dark));
    // The window's share of what shows, the card's being the rest.
    return mix(c.bg, face, tint * (1 - coat) / frost);
}

// --- frosted acrylic -------------------------------------------------------
//
// [Style] look=acrylic in custard.conf: where windows are composited, an
// app's windows are see-through, Hyprland blurs the desktop behind them, and
// their cards float over it, as in the app's own Frosted acrylic. The
// window's tint is its palette's Window color at an alpha under 1, which
// Colors::from reads the look back from. Read once, as the app starts: a
// window's alpha channel is fixed when it is made, so an open app keeps its
// look until it restarts.

// A window made see-through here; and the alpha flag's previous partner,
// for a window that turns out to be a child after all.
const char* const kAcrylic = "custard-acrylic";
const char* const kHadNoBackground = "custard-had-no-background";
// A child whose own fill was turned off, so the window's tint shows.
const char* const kFillOff = "custard-fill-off";
// A see-through popup given a frosted palette, so what is drawn on its
// card (a menu's check boxes, a list's scroll bar) is frosted too.
const char* const kFrostedPopup = "custard-frosted-popup";

// Apps that draw video or a canvas edge to edge, where a see-through window
// would show the desktop through what they draw. [Acrylic] skip adds more,
// by app or program name.
const QStringList kKeepSolid = { QStringLiteral("vlc"), QStringLiteral("smplayer"), QStringLiteral("mpc-qt"),
                                 QStringLiteral("obs"), QStringLiteral("krita"), QStringLiteral("kdenlive"),
                                 QStringLiteral("shotcut") };

struct Acrylic {
    bool on = false;
    // A window's tint, as the app's slider sets it; a card is coated over
    // it (cardFrost).
    qreal tint = 0.65;
};

const Acrylic& acrylic()
{
    static const Acrylic a = [] {
        Acrylic a;
        if (!translucentPopups())
            return a;
        const QSettings s(styleConf(), QSettings::IniFormat);
        if (s.value(QStringLiteral("Style/look")).toString().compare(QLatin1String("acrylic"), Qt::CaseInsensitive) != 0)
            return a;
        bool ok = false;
        const int percent = s.value(QStringLiteral("Acrylic/opacity")).toInt(&ok);
        if (ok)
            a.tint = std::clamp(percent, 30, 95) / 100.0;
        // "a, b" reads as a list.
        const QStringList skip = kKeepSolid + s.value(QStringLiteral("Acrylic/skip")).toStringList();
        const QString app = QCoreApplication::applicationName().toLower();
        const QString exe = QFileInfo(QCoreApplication::applicationFilePath()).fileName().toLower();
        for (const QString& name : skip) {
            const QString n = name.trimmed().toLower();
            if (!n.isEmpty() && (n == app || n == exe))
                return a;
        }
        a.on = true;
        return a;
    }();
    return a;
}

} // namespace

bool brutalLook()
{
    static const bool yes = [] {
        const QSettings s(styleConf(), QSettings::IniFormat);
        return s.value(QStringLiteral("Style/look")).toString().compare(QLatin1String("neubrutalism"),
                                                                         Qt::CaseInsensitive) == 0;
    }();
    return yes;
}

namespace {

qreal popupFrost(bool dark)
{
    return acrylic().on ? cardFrost(acrylic().tint, dark) : 0;
}

qreal windowTint()
{
    return acrylic().tint;
}

// A window of the kind that turns see-through: a main window, a dialog or
// a tool window, not yet made. Popups have their own way (popupKind).
bool frostable(const QWidget* w)
{
    if (!w->isWindow() || popupKind(w) || w->testAttribute(Qt::WA_WState_Created)
        || w->testAttribute(Qt::WA_TranslucentBackground) || w->property(kAcrylic).isValid())
        return false;
    switch (w->windowType()) {
    case Qt::Window:
    case Qt::Dialog:
    case Qt::Sheet:
    case Qt::Drawer:
    case Qt::Tool:
        return true;
    default:
        return false;
    }
}

// Qt makes a window's native surface before the style polishes it, and its
// alpha channel cannot be added after. So this watches the whole app for
// what happens to nearly every window before it is shown, a child being
// added or its title being set, and flags it see-through then.
class Early : public QObject {
public:
    using QObject::QObject;

    bool eventFilter(QObject* o, QEvent* e) override
    {
        const QEvent::Type t = e->type();
        if ((t != QEvent::ChildAdded && t != QEvent::WindowTitleChange && t != QEvent::ParentChange)
            || !o->isWidgetType())
            return false;
        auto* w = static_cast<QWidget*>(o);
        if (t == QEvent::ParentChange) {
            // Flagged while it had no parent, and made a child after all.
            if (!w->isWindow() && w->property(kAcrylic).toBool()) {
                w->setAttribute(Qt::WA_TranslucentBackground, false);
                w->setAttribute(Qt::WA_NoSystemBackground, w->property(kHadNoBackground).toBool());
                w->setProperty(kAcrylic, QVariant());
                w->setProperty(kHadNoBackground, QVariant());
            }
            return false;
        }
        if (frostable(w)) {
            w->setProperty(kHadNoBackground, w->testAttribute(Qt::WA_NoSystemBackground));
            w->setProperty(kAcrylic, true);
            w->setAttribute(Qt::WA_TranslucentBackground);
        }
        return false;
    }
};

Early* early()
{
    static Early* e = new Early;
    return e;
}

// Whether `w` is a window made see-through here, and made so in time.
bool frosted(const QWidget* w)
{
    return w && w->isWindow() && w->property(kAcrylic).toBool() && w->testAttribute(Qt::WA_TranslucentBackground);
}

// `pal` with its Window color at the tint's alpha, taken from `from`.
QPalette frostedPalette(QPalette pal, const QPalette& from)
{
    for (const auto g : { QPalette::Active, QPalette::Inactive, QPalette::Disabled }) {
        QColor c = from.color(g, QPalette::Window);
        c.setAlpha(255);
        c.setAlphaF(float(acrylic().tint));
        pal.setColor(g, QPalette::Window, c);
    }
    return pal;
}

// A see-through window's palette. From the app's palette when that
// changes; at first from the window's own, which keeps a color the app
// gave it.
void frostPalette(QWidget* w, bool fromApp)
{
    const QPalette pal = w->palette();
    w->setPalette(frostedPalette(pal, fromApp ? QApplication::palette(w) : pal));
}

// A see-through popup's palette, frosted again when Qt or the app has given
// it an opaque one: a combo box copies its own palette to its list. Its
// card is drawn by popupPanel, not filled with the tint.
void frostPopup(QWidget* w)
{
    if (w->palette().color(QPalette::Window).alpha() == 255)
        frostPalette(w, false);
}

// `w`'s palette with its Window color opaque again.
void unfrostPalette(QWidget* w)
{
    QPalette pal = w->palette();
    for (const auto g : { QPalette::Active, QPalette::Inactive, QPalette::Disabled }) {
        QColor c = pal.color(g, QPalette::Window);
        c.setAlpha(255);
        pal.setColor(g, QPalette::Window, c);
    }
    w->setPalette(pal);
}

// Inside a see-through window, a widget that fills itself with the window's
// color would lay a second coat of tint, and a list or text area with the
// Base color an opaque slab: their fills go, so the tint and the well their
// frame draws show. Not where the app gave the widget a color of its own.
void clearFill(QWidget* w)
{
    if (!w->autoFillBackground() || w->property(kFillOff).isValid() || w->isWindow())
        return;
    const QPalette::ColorRole role = w->backgroundRole();
    const QWidget* top = w->window();
    QColor mine = w->palette().color(role), theirs = top->palette().color(role);
    mine.setAlpha(255);
    theirs.setAlpha(255);
    if (mine != theirs)
        return;
    const auto* area = w->parentWidget() ? qobject_cast<QAbstractScrollArea*>(w->parentWidget()) : nullptr;
    const bool view = area && area->viewport() == w;
    if (role != QPalette::Window && !(view && role == QPalette::Base))
        return;
    w->setProperty(kFillOff, true);
    w->setAutoFillBackground(false);
}

// Group box titles are in the weight of the app's card titles.
QFont titleFont(const QWidget* w)
{
    QFont f = w ? w->font() : QApplication::font();
    f.setWeight(QFont::DemiBold);
    return f;
}

// An icon drawn at 16 and 32 pixels by `paint`, on a 16-unit square.
template <typename Paint>
QIcon drawnIcon(Paint paint)
{
    QIcon icon;
    for (const int size : { 16, 32 }) {
        QPixmap pm(size, size);
        pm.fill(Qt::transparent);
        QPainter p(&pm);
        p.setRenderHint(QPainter::Antialiasing);
        p.scale(size / 16.0, size / 16.0);
        paint(p);
        p.end();
        icon.addPixmap(pm);
    }
    return icon;
}

QPen iconPen(const QColor& color)
{
    return QPen(color, 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
}

// Two chevrons: the button for a toolbar's buttons that do not fit.
QIcon moreIcon(const QColor& color, Qt::ArrowType dir)
{
    return drawnIcon([&](QPainter& p) {
        p.setPen(iconPen(color));
        for (const qreal at : { 5.5, 10.0 }) {
            QPolygonF line;
            switch (dir) {
            case Qt::LeftArrow:
                line << QPointF(16 - at + 2, 4) << QPointF(16 - at - 2, 8) << QPointF(16 - at + 2, 12);
                break;
            case Qt::DownArrow:
                line << QPointF(4, at - 2) << QPointF(8, at + 2) << QPointF(12, at - 2);
                break;
            default:
                line << QPointF(at - 2, 4) << QPointF(at + 2, 8) << QPointF(at - 2, 12);
                break;
            }
            p.drawPolyline(line);
        }
    });
}

// One chevron, for the arrows Qt asks the style for (a calendar's month
// buttons, among others).
QIcon arrowIcon(const QColor& color, Qt::ArrowType dir)
{
    return drawnIcon([&](QPainter& p) { chevron(&p, QRect(0, 0, 16, 16), dir, color); });
}

// A window's title bar buttons: minimize, maximize, and the window itself
// where an app has no icon.
QIcon minIcon(const QColor& color)
{
    return drawnIcon([&](QPainter& p) {
        p.setPen(iconPen(color));
        p.drawLine(QPointF(4.5, 11.5), QPointF(11.5, 11.5));
    });
}

QIcon maxIcon(const QColor& color)
{
    return drawnIcon([&](QPainter& p) {
        p.setPen(QPen(color, 1.3, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.drawRoundedRect(QRectF(4, 4, 8, 8), 1.5, 1.5);
    });
}

QIcon windowIcon(const QColor& color)
{
    return drawnIcon([&](QPainter& p) {
        p.setPen(QPen(color, 1.3, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.drawRoundedRect(QRectF(2.5, 3.5, 11, 9), 2, 2);
        p.drawLine(QPointF(2.5, 6.5), QPointF(13.5, 6.5));
    });
}

// A dock's title bar buttons: close, and float (two windows).
QIcon closeIcon(const QColor& color)
{
    return drawnIcon([&](QPainter& p) {
        p.setPen(iconPen(color));
        p.drawLine(QPointF(4.5, 4.5), QPointF(11.5, 11.5));
        p.drawLine(QPointF(11.5, 4.5), QPointF(4.5, 11.5));
    });
}

QIcon floatIcon(const QColor& color)
{
    return drawnIcon([&](QPainter& p) {
        p.setPen(QPen(color, 1.3, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.drawRoundedRect(QRectF(3.5, 6.5, 6, 6), 1.5, 1.5);
        p.drawPolyline(QPolygonF() << QPointF(6.5, 4.5) << QPointF(6.5, 3.5) << QPointF(12.5, 3.5)
                                   << QPointF(12.5, 9.5) << QPointF(11.5, 9.5));
    });
}

// A progress bar's track: inside its well.
QRect progressTrack(const QStyleOptionProgressBar* b)
{
    return b->rect.adjusted(3, 3, -3, -3);
}

// The part of a progress bar's track that is filled.
QRect progressFill(const QStyleOptionProgressBar* b)
{
    const QRect track = progressTrack(b);
    const qreal span = qreal(b->maximum) - b->minimum;
    if (span <= 0)
        return {};
    const qreal done = std::clamp((qreal(b->progress) - b->minimum) / span, 0.0, 1.0);
    if (done <= 0)
        return {};
    QRect bar = track;
    if (b->state & QStyle::State_Horizontal) {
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
    return bar;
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

// Neubrutalism: a selection is a block of the accent at full strength with
// black text on it, as the app's chosen page is.
static void brutalSelection(QPalette& palette)
{
    if (!brutalLook())
        return;
    const Colors c = Colors::from(palette);
    if (!c.brutal)
        return;
    for (const auto group : { QPalette::Active, QPalette::Inactive }) {
        palette.setColor(group, QPalette::Highlight, c.pop);
        palette.setColor(group, QPalette::HighlightedText, c.ink);
    }
}

void Style::polish(QPalette& palette)
{
    QPalette pal;
    if (!underCt() && readPalette(&pal)) {
        palette = pal;
        brutalSelection(palette);
        return;
    }
    QProxyStyle::polish(palette);
    brutalSelection(palette);
}

// A list or text view with no frame fills its viewport edge to edge with
// the Base color: a flat, square box beside the app's shaded shapes. Such a
// view is drawn here as the well a framed one sits in, behind what the
// view draws. Not in a popup, whose list is on the popup's card, nor where
// the app gave the viewport a color or a role of its own.
namespace {

const char* const kWell = "custard-well";
// How far a view's well (depth kFrame) shades in from its edge.
constexpr int kWellRim = 2;

// The floor an item view's rows lie on, in its viewport's coordinates:
// inside the rim of the well this style draws, framed (PE_Frame) or
// frameless (framelessView), so a row painted on it leaves the well's
// rounded corners, its shading and Neubrutalism's outline showing. Empty
// where the view has no such well.
struct Floor {
    QRectF rect;
    qreal radius = 0;
};

Floor rowFloor(const QWidget* w, const Colors& c)
{
    const auto* view = qobject_cast<const QAbstractItemView*>(w);
    if (!view)
        return {};
    const QWidget* port = view->viewport();
    QRect face;
    if (port->property(kWell).isValid())
        face = port->rect();
    else if (view->frameShape() != QFrame::NoFrame && view->lineWidth() > 0
             && view->frameShadow() != QFrame::Raised)
        face = view->frameRect().translated(port->mapFrom(view, QPoint(0, 0)));
    else
        return {};
    // As draw() has it: Neubrutalism's outline, a soft well's shading.
    const int rim = c.brutal ? std::clamp(std::min(face.width(), face.height()) / 8, 1, int(spec::brutalInkWidth))
                             : kWellRim;
    return { QRectF(face.adjusted(rim, rim, -rim, -rim)), std::max<qreal>(0, radiusFor(face) - rim) };
}

// Fill the part of `row` that lies on `floor`: rounded only where the row
// reaches one of its corners.
void fillOnFloor(QPainter* p, const QRect& row, const Floor& floor, const QBrush& brush)
{
    const QRectF r = QRectF(row).intersected(floor.rect);
    if (r.isEmpty())
        return;
    if (r.top() >= floor.rect.top() + floor.radius && r.bottom() <= floor.rect.bottom() - floor.radius) {
        p->fillRect(r, brush);
        return;
    }
    // A filled shape, not a clip: clips are not smoothed.
    QPainterPath shape, band;
    shape.addRoundedRect(floor.rect, floor.radius, floor.radius);
    band.addRect(r);
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->fillPath(shape.intersected(band), brush);
    p->restore();
}

QAbstractScrollArea* framelessView(QWidget* w)
{
    auto* area = qobject_cast<QAbstractScrollArea*>(w);
    if (!area || !(qobject_cast<QAbstractItemView*>(w) || qobject_cast<QTextEdit*>(w)
                   || qobject_cast<QPlainTextEdit*>(w)))
        return nullptr;
    if (area->frameShape() != QFrame::NoFrame || area->isWindow()
        || (area->window()->windowFlags() & Qt::Popup) == Qt::Popup)
        return nullptr;
    return area;
}

} // namespace

void Style::polish(QApplication* app)
{
    QProxyStyle::polish(app);
    if (acrylic().on)
        app->installEventFilter(early());
}

void Style::unpolish(QApplication* app)
{
    app->removeEventFilter(early());
    QProxyStyle::unpolish(app);
}

void Style::polish(QWidget* w)
{
    QProxyStyle::polish(w);
    // Hover shading needs hover events.
    if (qobject_cast<QAbstractButton*>(w) || qobject_cast<QComboBox*>(w)
        || qobject_cast<QAbstractSpinBox*>(w) || qobject_cast<QAbstractSlider*>(w)
        || qobject_cast<QTabBar*>(w) || qobject_cast<QToolBox*>(w) || w->inherits("QToolBoxButton"))
        w->setAttribute(Qt::WA_Hover);
    // A tool box's pages, a calendar's month bar and its year field are
    // given colors of their own (the button color, the selection) that sit
    // apart from the window's; here they are the window's, as the rest is.
    if (auto* area = qobject_cast<QScrollArea*>(w); area && qobject_cast<QToolBox*>(area->parentWidget())) {
        area->viewport()->setBackgroundRole(QPalette::Window);
        if (area->widget())
            area->widget()->setBackgroundRole(QPalette::Window);
    }
    const QString name = w->objectName();
    if (name == QLatin1String("qt_calendar_navigationbar") || name == QLatin1String("qt_calendar_yearedit"))
        w->setBackgroundRole(QPalette::Window);
    if (auto* cal = qobject_cast<QCalendarWidget*>(w)) {
        // Weekends in the accent, in place of Qt's pure red, unless the app
        // chose a color.
        for (const Qt::DayOfWeek day : { Qt::Saturday, Qt::Sunday }) {
            QTextCharFormat f = cal->weekdayTextFormat(day);
            if (f.foreground().color() == QColor(Qt::red)) {
                f.setForeground(Colors::from(cal->palette()).accent);
                cal->setWeekdayTextFormat(day, f);
            }
        }
    }
    // The space behind windows in a window: a well, not Qt's darkest gray;
    // in a see-through window, a frosted one.
    if (auto* mdi = qobject_cast<QMdiArea*>(w); mdi && mdi->background() == mdi->palette().brush(QPalette::Dark)) {
        const QPalette pal = mdi->palette();
        mdi->setBackground(Colors::from(frosted(mdi->window()) ? frostedPalette(pal, pal) : pal).well);
    }

    if (translucentPopups() && popupKind(w) && !w->testAttribute(Qt::WA_WState_Created)) {
        // Before the window is made: its format is fixed then.
        w->setAttribute(Qt::WA_TranslucentBackground);
        w->setProperty(kSeeThrough, true);
        const int s = popupShadow();
        if (auto* f = qobject_cast<QFrame*>(w)) {
            // Its frame widths come from SE_ShapedFrameContents.
            f->setFrameStyle(f->frameStyle());
        } else {
            // A menu: its items stay on the card.
            w->setContentsMargins(0, 0, s, s);
        }
        // A tooltip has nothing on it but its text.
        if (acrylic().on && !w->inherits("QTipLabel")) {
            w->setProperty(kFrostedPopup, true);
            frostPopup(w);
            w->installEventFilter(this);
        }
    }
    if (auto* area = framelessView(w)) {
        QWidget* port = area->viewport();
        const QColor base = port->palette().color(QPalette::Base);
        // In a frosted window every Base is see-through (frostPalette), so
        // an opaque one is not what tells the app's own fill from Qt's; and
        // the window, polished first, may have cleared the fill already
        // (clearFill), which it does only to Qt's own.
        const bool cleared = port->property(kFillOff).isValid();
        if ((port->autoFillBackground() || cleared) && port->backgroundRole() == QPalette::Base
            && (base.alpha() == 255 || frosted(area->window())) && !port->property(kWell).isValid()) {
            port->setProperty(kWell, true);
            // Its corners show the window behind; it is also no longer
            // opaque, so scrolling repaints it rather than moving its edges.
            port->setAutoFillBackground(false);
            port->installEventFilter(this);
        }
    }
    if (frosted(w)) {
        // Its tint, painted under everything else (eventFilter), and the
        // fills of what is in it already.
        frostPalette(w, false);
        w->installEventFilter(this);
        const auto kids = w->findChildren<QWidget*>();
        for (QWidget* kid : kids)
            if (frosted(kid->window()))
                clearFill(kid);
    } else if (!w->isWindow() && frosted(w->window())) {
        clearFill(w);
    }
    if (auto* v = qobject_cast<QAbstractItemView*>(w); v && comboList(v)) {
        // See eventFilter. Installed after the combo box's own filter, so
        // it runs first.
        v->viewport()->installEventFilter(this);
        // With the button held, an item view scrolls by itself while the
        // pointer is within this margin of its edge: in a combo box's list
        // that is the top edge a pointer crosses coming down from the box,
        // pressed. At 0 it scrolls only once dragged past the edge.
        if (!v->property("custard-margin").isValid())
            v->setProperty("custard-margin", v->autoScrollMargin());
        v->setAutoScrollMargin(0);
        // On a see-through card the rows sit on the card, as a menu's do.
        if (translucentPopups())
            v->viewport()->setAutoFillBackground(false);
    }
}

void Style::unpolish(QWidget* w)
{
    if (frosted(w)) {
        w->removeEventFilter(this);
        unfrostPalette(w);
    }
    if (w->property(kFrostedPopup).isValid()) {
        w->setProperty(kFrostedPopup, QVariant());
        w->removeEventFilter(this);
        unfrostPalette(w);
    }
    if (w->property(kFillOff).isValid()) {
        w->setProperty(kFillOff, QVariant());
        w->setAutoFillBackground(true);
    }
    if (seeThrough(w)) {
        w->setProperty(kSeeThrough, QVariant());
        if (auto* f = qobject_cast<QFrame*>(w))
            f->setFrameStyle(f->frameStyle());
        else
            w->setContentsMargins(0, 0, 0, 0);
    }
    if (auto* area = qobject_cast<QAbstractScrollArea*>(w); area && area->viewport()
        && area->viewport()->property(kWell).isValid()) {
        QWidget* port = area->viewport();
        port->setProperty(kWell, QVariant());
        port->setAutoFillBackground(true);
        port->removeEventFilter(this);
    }
    if (auto* v = qobject_cast<QAbstractItemView*>(w); v && comboList(v)) {
        v->viewport()->removeEventFilter(this);
        if (translucentPopups())
            v->viewport()->setAutoFillBackground(true);
        const QVariant margin = v->property("custard-margin");
        if (margin.isValid()) {
            v->setAutoScrollMargin(margin.toInt());
            v->setProperty("custard-margin", QVariant());
        }
    }
    QProxyStyle::unpolish(w);
}

// A combo box's open list highlights the row under the pointer by making it
// the current row, and an item view scrolls its current row fully into
// view. So a pointer coming into the list across a row its edge cuts in
// half scrolled the list, the next row slid under the pointer, and the
// list ran on to its end. Here the row is made current with that scrolling
// off; the combo box then finds it current already and does nothing. Keys
// still scroll to the row they move to.
bool Style::eventFilter(QObject* o, QEvent* e)
{
    if (auto* top = qobject_cast<QWidget*>(o); frosted(top)) {
        if (e->type() == QEvent::Paint) {
            // A see-through window's tint, under what it and its children
            // draw: Qt leaves such a window's background clear.
            QPainter p(top);
            p.setCompositionMode(QPainter::CompositionMode_Source);
            const QColor tint = top->palette().color(QPalette::Window);
            for (const QRect& r : static_cast<QPaintEvent*>(e)->region())
                p.fillRect(r, tint);
        } else if (e->type() == QEvent::ApplicationPaletteChange) {
            frostPalette(top, true);
        }
        return QProxyStyle::eventFilter(o, e);
    }
    if (auto* popup = qobject_cast<QWidget*>(o); popup && popup->property(kFrostedPopup).isValid()) {
        if (e->type() == QEvent::PaletteChange)
            frostPopup(popup);
        else if (e->type() == QEvent::ApplicationPaletteChange)
            frostPalette(popup, true);
        return QProxyStyle::eventFilter(o, e);
    }
    if (e->type() == QEvent::Paint) {
        // A frameless view's well (framelessView), under what it draws.
        auto* port = qobject_cast<QWidget*>(o);
        if (port && port->property(kWell).isValid() && port->parentWidget()) {
            QStyleOption opt;
            opt.initFrom(port->parentWidget());
            // No focus ring: a view repaints only its current row as focus
            // comes and goes, which would leave a ring half drawn.
            opt.state &= ~State_HasFocus;
            QPainter p(port);
            field(&p, &opt, port->rect(), kFrame);
        }
    }
    if (e->type() == QEvent::MouseMove) {
        auto* port = qobject_cast<QWidget*>(o);
        auto* view = port ? qobject_cast<QAbstractItemView*>(port->parentWidget()) : nullptr;
        auto* combo = view && comboList(view)
            ? qobject_cast<QComboBox*>(view->parentWidget()->parentWidget())
            : nullptr;
        if (combo && view->viewport() == port
            && styleHint(SH_ComboBox_ListMouseTracking, nullptr, combo)) {
            const auto* m = static_cast<QMouseEvent*>(e);
            const QModelIndex i = view->indexAt(m->position().toPoint());
            const bool separator
                = i.data(Qt::AccessibleDescriptionRole).toString() == QLatin1String("separator");
            if (i.isValid() && !separator && i != view->currentIndex()) {
                const bool scrolls = view->hasAutoScroll();
                view->setAutoScroll(false);
                view->setCurrentIndex(i);
                view->setAutoScroll(scrolls);
            }
        }
    }
    return QProxyStyle::eventFilter(o, e);
}

QIcon Style::standardIcon(StandardPixmap sp, const QStyleOption* opt, const QWidget* w) const
{
    const QPalette pal = opt ? opt->palette : w ? w->palette() : QApplication::palette();
    switch (sp) {
    case SP_ToolBarHorizontalExtensionButton:
        return moreIcon(pal.color(QPalette::WindowText),
                        (opt ? opt->direction : QApplication::layoutDirection()) == Qt::RightToLeft
                            ? Qt::LeftArrow
                            : Qt::RightArrow);
    case SP_ToolBarVerticalExtensionButton:
        return moreIcon(pal.color(QPalette::WindowText), Qt::DownArrow);
    case SP_TitleBarCloseButton:
    case SP_DockWidgetCloseButton:
        return closeIcon(Colors::from(pal).muted);
    case SP_TitleBarNormalButton:
        return floatIcon(Colors::from(pal).muted);
    case SP_TitleBarMinButton:
        return minIcon(Colors::from(pal).muted);
    case SP_TitleBarShadeButton:
        return arrowIcon(Colors::from(pal).muted, Qt::UpArrow);
    case SP_TitleBarUnshadeButton:
        return arrowIcon(Colors::from(pal).muted, Qt::DownArrow);
    case SP_TitleBarMaxButton:
        return maxIcon(Colors::from(pal).muted);
    case SP_TitleBarMenuButton:
        if (!QApplication::windowIcon().isNull())
            return QApplication::windowIcon();
        return windowIcon(Colors::from(pal).muted);
    case SP_ArrowLeft:
    case SP_ArrowRight:
    case SP_ArrowUp:
    case SP_ArrowDown: {
        const Qt::ArrowType dir = sp == SP_ArrowLeft    ? Qt::LeftArrow
                                  : sp == SP_ArrowRight ? Qt::RightArrow
                                  : sp == SP_ArrowUp    ? Qt::UpArrow
                                                        : Qt::DownArrow;
        return arrowIcon(pal.color(QPalette::WindowText), dir);
    }
    default:
        break;
    }
    return QProxyStyle::standardIcon(sp, opt, w);
}

// ---------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------

void Style::drawPrimitive(PrimitiveElement pe, const QStyleOption* opt, QPainter* p,
                          const QWidget* w) const
{
    switch (pe) {
    case PE_PanelButtonCommand:
        // Neubrutalism fills the default button with the accent, as the
        // app's primary buttons are.
        if (const auto* b = qstyleoption_cast<const QStyleOptionButton*>(opt);
            b && (b->features & QStyleOptionButton::DefaultButton) && brutalLook()) {
            QStyleOptionButton copy = *b;
            copy.state |= State_On;
            button(p, &copy, opt->rect, true);
            return;
        }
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
            Neu n = Neu::pressed(c, kSmallWell, c.well);
            n.radius = radiusFor(r, 6);
            draw(p, r, n);
        } else if (on(opt, State_MouseOver) && on(opt, State_Enabled)) {
            roundedSpan(p, r, radiusFor(r, 6), true, true, wash(c.fg, 0.08));
        } else if (on(opt, State_Raised)) {
            // Shallow, to fit a tight row; a hairline only where even that
            // does not.
            const Face f = raisedFace(opt->rect, 1.5);
            if (f.depth > 0) {
                Neu n = Neu::raised(c, f.depth);
                n.radius = radiusFor(f.rect, 6);
                draw(p, f.rect, n);
            } else {
                ring(p, r, radiusFor(r, 6), wash(c.fg, 0.10));
            }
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
        // Buttons, combo boxes and sliders show focus by their depth; item
        // views show the current item by its selection. Anything else gets
        // a faint wash, not an outline.
        if (qobject_cast<const QAbstractButton*>(w) || qobject_cast<const QAbstractItemView*>(w)
            || (w && qobject_cast<const QAbstractItemView*>(w->parentWidget())))
            return;
        const Colors c = Colors::from(opt->palette);
        roundedSpan(p, opt->rect, radiusFor(opt->rect, 4), true, true, wash(c.accent, 0.14));
        return;
    }

    case PE_IndicatorCheckBox: {
        const Colors c = Colors::from(opt->palette);
        const QRect r = opt->rect;
        p->save();
        if (!on(opt, State_Enabled))
            p->setOpacity(kDisabled);
        // Neubrutalism: filled with the accent when on, a black mark on it.
        const bool filled = c.brutal && (on(opt, State_On) || on(opt, State_NoChange));
        Neu n = Neu::pressed(c, indicatorDepth(opt), filled ? c.pop : c.base);
        n.radius = radiusFor(r, 5);
        draw(p, r, n);
        p->setRenderHint(QPainter::Antialiasing);
        p->setPen(QPen(c.brutal ? c.ink : c.accent, c.brutal ? 2.5 : 2, Qt::SolidLine,
                       c.brutal ? Qt::SquareCap : Qt::RoundCap, c.brutal ? Qt::MiterJoin : Qt::RoundJoin));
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
        Neu n = Neu::pressed(c, indicatorDepth(opt), c.brutal && on(opt, State_On) ? c.pop : c.base);
        n.radius = s / 2.0;
        if (c.brutal) {
            // A round radio button even here, so it is not taken for a
            // check box: outlined in black.
            p->setRenderHint(QPainter::Antialiasing);
            const qreal ow = std::clamp(s / 8, 1, int(spec::brutalInkWidth));
            p->setPen(QPen(c.ink, ow));
            p->setBrush(n.fill);
            p->drawEllipse(QRectF(r).adjusted(ow / 2, ow / 2, -ow / 2, -ow / 2));
        } else {
            draw(p, r, n);
        }
        if (on(opt, State_On)) {
            p->setRenderHint(QPainter::Antialiasing);
            p->setPen(Qt::NoPen);
            p->setBrush(c.brutal ? c.ink : c.accent);
            p->drawEllipse(QRectF(r).center(), s * 0.2, s * 0.2);
        }
        p->restore();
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
            // Alternate rows, which lists, trees and tables all draw here:
            // on the well's floor, inside its rounded corners, rather than
            // squaring them off where a row reaches one.
            if (v->features & QStyleOptionViewItem::Alternate) {
                const Floor floor = rowFloor(w, Colors::from(opt->palette));
                if (!floor.rect.isEmpty()) {
                    const QPalette::ColorGroup g = !on(opt, State_Enabled) ? QPalette::Disabled
                                                   : on(opt, State_Active) ? QPalette::Normal
                                                                           : QPalette::Inactive;
                    fillOnFloor(p, v->rect, floor, opt->palette.brush(g, QPalette::AlternateBase));
                    return;
                }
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
            // A tree with no indent has a branch area no wide at all.
            const bool branchFirst = selected && tree && tree->rootIsDecorated()
                                     && tree->indentation() > 0
                                     && styleHint(SH_ItemView_ShowDecorationSelected, opt, w);
            // A calendar's days are cells of a table, each told it sits in
            // the middle of a row, but a chosen day stands alone: rounded
            // all round, a little in from its neighbors.
            const bool day = w && w->objectName() == QLatin1String("qt_calendar_calendarview");
            const bool left = day
                              || (!branchFirst
                                  && (pos == QStyleOptionViewItem::Beginning
                                      || pos == QStyleOptionViewItem::OnlyOne
                                      || pos == QStyleOptionViewItem::Invalid));
            const bool right = day || pos == QStyleOptionViewItem::End
                               || pos == QStyleOptionViewItem::OnlyOne
                               || pos == QStyleOptionViewItem::Invalid;
            const bool ltr = v->direction != Qt::RightToLeft;
            const QBrush brush = !selected   ? QBrush(wash(c.fg, 0.07))
                                 : comboList(w) ? QBrush(c.brutal ? c.pop : wash(c.accent, 0.16))
                                                : opt->palette.brush(QPalette::Highlight);
            const QRect r = day ? v->rect.adjusted(2, 2, -2, -2) : v->rect;
            roundedSpan(p, r, radiusFor(r, 6), ltr ? left : right, ltr ? right : left, brush);
            return;
        }
        break;

    case PE_FrameTabWidget:
    case PE_FrameTabBarBase:
        return;

    // Menus, and a combo box's list: a card, see-through where windows are
    // composited (popupPanel); elsewhere square, opaque and edged.
    case PE_PanelMenu: {
        const Colors c = Colors::from(opt->palette);
        popupPanel(p, w, opt->rect, popupFace(c));
        return;
    }

    case PE_FrameMenu:
        if (seeThrough(w) && qobject_cast<const QMenu*>(w))
            return;
        popupRing(p, w, opt->rect, popupEdge(Colors::from(opt->palette)));
        return;

    case PE_FrameWindow: {
        // A window in a window: the window's color, with a faint edge. The
        // active one is told by its title.
        const Colors c = Colors::from(opt->palette);
        const int fw = pixelMetric(PM_MdiSubWindowFrameWidth, opt, w);
        const QRect r = opt->rect;
        p->fillRect(QRect(r.left(), r.top(), fw, r.height()), c.face);
        p->fillRect(QRect(r.right() + 1 - fw, r.top(), fw, r.height()), c.face);
        p->fillRect(QRect(r.left(), r.top(), r.width(), fw), c.face);
        p->fillRect(QRect(r.left(), r.bottom() + 1 - fw, r.width(), fw), c.face);
        ring(p, r, 0, wash(c.fg, on(opt, State_Active) ? 0.18 : 0.10));
        return;
    }

    case PE_PanelMenuBar:
    case PE_PanelToolBar:
    case PE_FrameStatusBarItem:
        return;

    case PE_PanelTipLabel: {
        const QColor base = opt->palette.color(QPalette::ToolTipBase);
        const QColor ink = opt->palette.color(QPalette::ToolTipText);
        popupPanel(p, w, opt->rect, base);
        popupRing(p, w, opt->rect, mix(ink, base, 0.22));
        return;
    }

    case PE_IndicatorHeaderArrow:
        if (const auto* h = qstyleoption_cast<const QStyleOptionHeader*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            if (h->sortIndicator == QStyleOptionHeader::SortUp)
                chevron(p, opt->rect, Qt::UpArrow, c.fg);
            else if (h->sortIndicator == QStyleOptionHeader::SortDown)
                chevron(p, opt->rect, Qt::DownArrow, c.fg);
            return;
        }
        break;

    case PE_IndicatorToolBarHandle: {
        // A grip of six dots.
        const Colors c = Colors::from(opt->palette);
        const bool across = on(opt, State_Horizontal);
        const QPointF m = QRectF(opt->rect).center();
        p->save();
        p->setRenderHint(QPainter::Antialiasing);
        p->setPen(Qt::NoPen);
        p->setBrush(wash(c.fg, 0.35));
        for (int i = -1; i <= 1; ++i) {
            for (int j = 0; j < 2; ++j) {
                const qreal along = i * 5.0, aside = j * 5.0 - 2.5;
                p->drawEllipse(across ? QPointF(m.x() + aside, m.y() + along)
                                      : QPointF(m.x() + along, m.y() + aside),
                               1.2, 1.2);
            }
        }
        p->restore();
        return;
    }

    case PE_IndicatorToolBarSeparator: {
        const Colors c = Colors::from(opt->palette);
        const QRect r = opt->rect;
        if (on(opt, State_Horizontal))
            p->fillRect(QRect(r.center().x(), r.top() + 4, 1, r.height() - 8), wash(c.fg, 0.12));
        else
            p->fillRect(QRect(r.left() + 4, r.center().y(), r.width() - 8, 1), wash(c.fg, 0.12));
        return;
    }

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
        if (const auto* b = qstyleoption_cast<const QStyleOptionButton*>(opt); b && brutalLook()) {
            // On the face, wherever it has moved to; black on an accent
            // fill, bold, as the app's buttons are.
            const Colors c = Colors::from(opt->palette);
            const bool flat = (b->features & QStyleOptionButton::Flat) && !on(opt, State_Sunken)
                              && !on(opt, State_On);
            const qreal s = flat ? 0 : brutalShift(opt, raisedFace(b->rect).depth);
            QStyleOptionButton copy = *b;
            if (((b->features & QStyleOptionButton::DefaultButton) || on(opt, State_On)) && on(opt, State_Enabled))
                copy.palette.setColor(QPalette::ButtonText, c.ink);
            p->save();
            p->translate(s, s);
            QFont bold = p->font();
            bold.setBold(true);
            p->setFont(bold);
            QProxyStyle::drawControl(ce, &copy, p, w);
            p->restore();
            return;
        }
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
            if (on(opt, State_Selected) && c.frosted && spec::acrylicChosenRaised) {
                // Frosted, the chosen tab is a sheet lifted above the rest
                // (style/spec.toml), clear of its shadow below.
                const QRect face = liftedTab(r);
                Neu n = Neu::raised(c, kLiftedTab);
                n.radius = radiusFor(face);
                draw(p, face, n);
            } else if (on(opt, State_Selected) && c.brutal) {
                // Neubrutalism: the chosen tab is a raised block of the
                // accent.
                const Face f = raisedFace(r, 1.5);
                Neu n = Neu::raised(c, f.depth);
                n.fill = c.pop;
                draw(p, f.rect, n);
            } else if (on(opt, State_Selected)) {
                Neu n = Neu::pressed(c, kHeld, c.well);
                n.radius = radiusFor(r);
                draw(p, r, n);
            } else if (keyboardFocus(opt) || (on(opt, State_MouseOver) && on(opt, State_Enabled))) {
                roundedSpan(p, r, radiusFor(r), true, true, wash(c.fg, keyboardFocus(opt) ? 0.10 : 0.06));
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
            const QColor text = on(opt, State_Selected) && c.brutal ? c.ink
                                : on(opt, State_Selected)    ? c.accent
                                : on(opt, State_MouseOver) ? c.fg
                                                           : c.muted;
            copy.palette.setColor(QPalette::WindowText, text);
            copy.palette.setColor(QPalette::ButtonText, text);
            // Its focus is shown by its shape (CE_TabBarTabShape), not a box
            // around the text.
            copy.state &= ~State_HasFocus;
            // On a lifted tab, centered on its face, not on the whole tab.
            if (on(opt, State_Selected) && c.frosted && spec::acrylicChosenRaised) {
                const QRect tab = t->rect.adjusted(2, 2, -2, -2);
                const QPoint d = liftedTab(tab).center() - tab.center();
                copy.rect.translate(0, d.y());
            }
            QProxyStyle::drawControl(ce, &copy, p, w);
            return;
        }
        break;

    case CE_ProgressBarGroove: {
        const Colors c = Colors::from(opt->palette);
        Neu n = Neu::pressed(c, kSmallWell, c.base);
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
            const QColor color = on(opt, State_Enabled) ? c.accent : c.muted;
            if (b->minimum == b->maximum) {
                // Busy, with no measure of how far: a still wash. Nothing
                // slides back and forth.
                const QRect track = progressTrack(b);
                roundedSpan(p, track, radiusFor(track, 6), true, true, wash(color, 0.35));
                return;
            }
            const QRect bar = progressFill(b);
            if (!bar.isEmpty())
                roundedSpan(p, bar, radiusFor(bar, 6), true, true, color);
            return;
        }
        break;

    case CE_ProgressBarLabel:
        // A vertical bar's label runs along it, turned, as Fusion's does;
        // on the fill it is in the color that reads on the accent.
        if (const auto* b = qstyleoption_cast<const QStyleOptionProgressBar*>(opt);
            b && !(b->state & State_Horizontal)) {
            if (!b->textVisible || b->text.isEmpty())
                return;
            const Colors c = Colors::from(opt->palette);
            const QRect r = b->rect;
            const QRect fill = b->minimum == b->maximum ? QRect() : progressFill(b);
            const auto label = [&](const QColor& color, const QRegion& clip) {
                p->save();
                p->setClipRegion(clip);
                p->translate(QRectF(r).center());
                p->rotate(b->bottomToTop ? -90 : 90);
                p->setPen(color);
                p->drawText(QRectF(-r.height() / 2.0, -r.width() / 2.0, r.height(), r.width()),
                            Qt::AlignCenter | Qt::TextSingleLine, b->text);
                p->restore();
            };
            const bool enabled = on(opt, State_Enabled);
            label(enabled ? c.fg : c.muted, QRegion(r).subtracted(QRegion(fill)));
            if (!fill.isEmpty())
                label(enabled ? c.onAccent : c.bg, QRegion(fill));
            return;
        }
        break;

    case CE_MenuItem:
        if (const auto* mi = qstyleoption_cast<const QStyleOptionMenuItem*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            const QRect r = mi->rect;
            const Qt::LayoutDirection dir = mi->direction;
            const bool enabled = on(opt, State_Enabled);
            const bool selected = enabled && on(opt, State_Selected);

            if (mi->menuItemType == QStyleOptionMenuItem::EmptyArea)
                return;
            if (mi->menuItemType == QStyleOptionMenuItem::Separator) {
                if (mi->text.isEmpty()) {
                    p->fillRect(QRect(r.left() + kMenuPad, r.center().y(), r.width() - 2 * kMenuPad, 1),
                                wash(c.fg, 0.10));
                } else {
                    // A section's title.
                    p->save();
                    p->setFont(titleFont(w));
                    p->setPen(c.muted);
                    p->drawText(visualRect(dir, r, r.adjusted(kMenuPad, 0, -kMenuPad, 0)),
                                Qt::AlignVCenter | Qt::TextSingleLine | visualAlignment(dir, Qt::AlignLeft),
                                mi->text);
                    p->restore();
                }
                return;
            }

            // The row under the pointer or the keys, as the app's dropdown
            // shows it.
            if (selected)
                roundedSpan(p, r, radiusFor(r, 6), true, true, c.brutal ? c.pop : wash(c.accent, 0.16));
            const QColor ink = !enabled ? c.muted : selected && c.brutal ? c.ink : selected ? c.accent : c.fg;
            int x = r.left() + kMenuPad;
            const int right = r.right() + 1 - kMenuPad;

            if (mi->menuHasCheckableItems) {
                if (mi->checkType != QStyleOptionMenuItem::NotCheckable) {
                    QStyleOptionButton box;
                    box.QStyleOption::operator=(*mi);
                    box.rect = visualRect(dir, r,
                                          QRect(x, r.top() + (r.height() - kMenuCheck) / 2, kMenuCheck,
                                                kMenuCheck));
                    box.state = (mi->state & State_Enabled) | (mi->checked ? State_On : State_Off);
                    drawPrimitive(mi->checkType == QStyleOptionMenuItem::Exclusive ? PE_IndicatorRadioButton
                                                                                   : PE_IndicatorCheckBox,
                                  &box, p, w);
                }
                x += kMenuCheck + 8;
            }

            if (mi->maxIconWidth > 0) {
                if (!mi->icon.isNull()) {
                    const int s = pixelMetric(PM_SmallIconSize, opt, w);
                    const QIcon::Mode mode = !enabled ? QIcon::Disabled
                                             : selected ? QIcon::Active
                                                        : QIcon::Normal;
                    const QPixmap pm = mi->icon.pixmap(QSize(s, s), p->device()->devicePixelRatioF(), mode,
                                                       mi->checked ? QIcon::On : QIcon::Off);
                    const QRect slot(x, r.top(), mi->maxIconWidth, r.height());
                    p->drawPixmap(visualRect(dir, r, alignedRect(Qt::LeftToRight, Qt::AlignCenter, QSize(s, s), slot)),
                                  pm);
                }
                x += mi->maxIconWidth + 6;
            }

            QString label = mi->text;
            QString keys;
            if (const int tab = label.indexOf(QLatin1Char('\t')); tab >= 0) {
                keys = label.mid(tab + 1);
                label = label.left(tab);
            }
            const bool sub = mi->menuItemType == QStyleOptionMenuItem::SubMenu;
            int textRight = right - (sub ? kMenuArrow : 0);
            int flags = Qt::AlignVCenter | Qt::TextSingleLine | Qt::TextShowMnemonic | Qt::TextDontClip;
            if (!styleHint(SH_UnderlineShortcut, mi, w))
                flags |= Qt::TextHideMnemonic;
            QFont font = mi->font;
            if (mi->menuItemType == QStyleOptionMenuItem::DefaultItem)
                font.setBold(true);
            p->save();
            p->setFont(font);
            if (!keys.isEmpty()) {
                const int width = std::max(mi->reservedShortcutWidth, QFontMetrics(font).horizontalAdvance(keys));
                const QRect at(textRight - width, r.top(), width, r.height());
                p->setPen(selected ? c.accent : c.muted);
                p->drawText(visualRect(dir, r, at), flags | visualAlignment(dir, Qt::AlignRight), keys);
                textRight = at.left() - kMenuKeysGap;
            }
            p->setPen(ink);
            p->drawText(visualRect(dir, r, QRect(x, r.top(), textRight - x, r.height())),
                        flags | visualAlignment(dir, Qt::AlignLeft), label);
            p->restore();
            if (sub)
                chevron(p, visualRect(dir, r, QRect(right - kMenuArrow, r.top(), kMenuArrow, r.height())),
                        dir == Qt::RightToLeft ? Qt::LeftArrow : Qt::RightArrow, ink);
            return;
        }
        break;

    case CE_MenuEmptyArea:
    case CE_MenuBarEmptyArea:
    case CE_ToolBar:
        return;

    case CE_ToolButtonLabel:
        // A calendar's month and year buttons set their text to the
        // selection's text color, for the bar they sit on, which here is
        // the window's color: they are drawn in the window's text instead.
        if (w && (w->objectName() == QLatin1String("qt_calendar_monthbutton")
                  || w->objectName() == QLatin1String("qt_calendar_yearbutton"))) {
            if (const auto* t = qstyleoption_cast<const QStyleOptionToolButton*>(opt)) {
                QStyleOptionToolButton copy = *t;
                copy.palette.setColor(QPalette::ButtonText, copy.palette.color(QPalette::WindowText));
                QProxyStyle::drawControl(ce, &copy, p, w);
                return;
            }
        }
        break;

    case CE_ToolBoxTabShape: {
        // The open page's tab pressed in, as a chosen tab is; a chevron
        // says which way each one opens.
        const Colors c = Colors::from(opt->palette);
        const QRect r = opt->rect.adjusted(2, 1, -2, -1);
        const bool open = on(opt, State_Selected);
        const bool enabled = on(opt, State_Enabled);
        if (open) {
            Neu n = Neu::pressed(c, kSmallWell, c.well);
            n.radius = radiusFor(r, 6);
            draw(p, r, n);
        } else if (enabled && on(opt, State_MouseOver)) {
            roundedSpan(p, r, radiusFor(r, 6), true, true, wash(c.fg, 0.06));
        }
        const bool rtl = opt->direction == Qt::RightToLeft;
        const QRect at = visualRect(opt->direction, opt->rect, QRect(r.right() - 24, r.top(), 20, r.height()));
        chevron(p, at, open ? Qt::DownArrow : rtl ? Qt::LeftArrow : Qt::RightArrow,
                enabled ? (open ? c.accent : c.muted) : wash(c.muted, 0.5));
        return;
    }

    case CE_ToolBoxTabLabel:
        if (const auto* t = qstyleoption_cast<const QStyleOptionToolBox*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            QStyleOptionToolBox copy = *t;
            if (on(opt, State_Enabled)) {
                const QColor ink = on(opt, State_Selected) ? c.accent : c.fg;
                copy.palette.setColor(QPalette::ButtonText, ink);
                copy.palette.setColor(QPalette::WindowText, ink);
            }
            copy.rect = t->rect.adjusted(8, 0, -28, 0);
            QProxyStyle::drawControl(ce, &copy, p, w);
            return;
        }
        break;

    case CE_HeaderEmptyArea: {
        const Colors c = Colors::from(opt->palette);
        const QRect r = opt->rect;
        p->fillRect(r, c.base);
        if (on(opt, State_Horizontal))
            p->fillRect(QRect(r.left(), r.bottom(), r.width(), 1), wash(c.fg, 0.10));
        else
            p->fillRect(QRect(opt->direction == Qt::RightToLeft ? r.left() : r.right(), r.top(), 1, r.height()),
                        wash(c.fg, 0.10));
        return;
    }

    case CE_MenuBarItem:
        if (const auto* mi = qstyleoption_cast<const QStyleOptionMenuItem*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            const bool enabled = on(opt, State_Enabled);
            const bool selected = enabled && on(opt, State_Selected);
            const bool open = selected && on(opt, State_Sunken);
            const QRect r = mi->rect.adjusted(1, 2, -1, -2);
            // Pressed in while its menu is open, washed under the pointer.
            if (open) {
                Neu n = Neu::pressed(c, kSmallWell, c.well);
                n.radius = radiusFor(r, 6);
                draw(p, r, n);
            } else if (selected) {
                roundedSpan(p, r, radiusFor(r, 6), true, true, wash(c.fg, 0.07));
            }
            if (mi->text.isEmpty() && !mi->icon.isNull()) {
                const int s = pixelMetric(PM_SmallIconSize, opt, w);
                const QPixmap pm = mi->icon.pixmap(QSize(s, s), p->device()->devicePixelRatioF(),
                                                   enabled ? QIcon::Normal : QIcon::Disabled);
                p->drawPixmap(alignedRect(Qt::LeftToRight, Qt::AlignCenter, QSize(s, s), mi->rect), pm);
                return;
            }
            int flags = Qt::AlignCenter | Qt::TextShowMnemonic | Qt::TextDontClip | Qt::TextSingleLine;
            if (!styleHint(SH_UnderlineShortcut, mi, w))
                flags |= Qt::TextHideMnemonic;
            p->save();
            p->setPen(!enabled ? c.muted : open ? c.accent : c.fg);
            p->drawText(mi->rect, flags, mi->text);
            p->restore();
            return;
        }
        break;

    case CE_ShapedFrame:
        if (const auto* f = qstyleoption_cast<const QStyleOptionFrame*>(opt)) {
            const Colors c = Colors::from(opt->palette);
            const QRect r = f->rect;
            switch (f->frameShape) {
            case QFrame::NoFrame:
                return;
            case QFrame::HLine:
            case QFrame::VLine: {
                // A groove: a shadow line with a lit one beside it.
                const bool across = f->frameShape == QFrame::HLine;
                const QRect line = across ? QRect(r.left(), r.center().y(), r.width(), 1)
                                          : QRect(r.center().x(), r.top(), 1, r.height());
                p->fillRect(line, wash(c.shadowDark, c.dark ? 0.6 : 0.35));
                p->fillRect(line.translated(across ? 0 : 1, across ? 1 : 0), c.shadowLight);
                return;
            }
            case QFrame::StyledPanel:
                // A combo box's list is framed as a menu.
                if (w && w->inherits("QComboBoxPrivateContainer")) {
                    if (seeThrough(w))
                        popupPanel(p, w, r, popupFace(c));
                    drawPrimitive(PE_FrameMenu, opt, p, w);
                    return;
                }
                Q_FALLTHROUGH();
            case QFrame::Panel:
            case QFrame::WinPanel:
                if (on(opt, State_Sunken)) {
                    field(p, opt, r, kFrame);
                    return;
                }
                Q_FALLTHROUGH();
            case QFrame::Box: {
                // Raised or plain: a raised face where the frame has room
                // for its shadows, a hairline where it does not.
                const Face f = raisedFace(r);
                if (f.depth > 0) {
                    Neu n = Neu::raised(c, f.depth);
                    n.radius = radiusFor(f.rect, 6);
                    draw(p, f.rect, n);
                } else {
                    ring(p, r, radiusFor(r, 6), wash(c.fg, 0.12));
                }
                return;
            }
            default:
                break;
            }
        }
        break;

    case CE_HeaderSection:
        if (const auto* h = qstyleoption_cast<const QStyleOptionHeader*>(opt)) {
            // Flat on the list's own color; a thin rule under the row and a
            // short one between sections. Pressed in while clicked.
            const Colors c = Colors::from(opt->palette);
            const QRect r = h->rect;
            const bool across = h->orientation == Qt::Horizontal;
            p->fillRect(r, c.base);
            if (on(opt, State_Sunken)) {
                Neu n = Neu::pressed(c, kSmallWell, c.base);
                n.radius = radiusFor(r.adjusted(1, 1, -1, -1), 4);
                draw(p, r.adjusted(1, 1, -1, -1), n);
            } else if (on(opt, State_MouseOver) && on(opt, State_Enabled)) {
                p->fillRect(r, wash(c.fg, 0.05));
            }
            const QColor rule = wash(c.fg, 0.10);
            if (across) {
                p->fillRect(QRect(r.left(), r.bottom(), r.width(), 1), rule);
                const bool last = h->position == QStyleOptionHeader::End
                                  || h->position == QStyleOptionHeader::OnlyOneSection;
                if (!last) {
                    const int x = h->direction == Qt::RightToLeft ? r.left() : r.right();
                    p->fillRect(QRect(x, r.top() + r.height() / 4, 1, r.height() / 2), rule);
                }
            } else {
                const int x = h->direction == Qt::RightToLeft ? r.left() : r.right();
                p->fillRect(QRect(x, r.top(), 1, r.height()), rule);
            }
            return;
        }
        break;

    case CE_HeaderLabel:
        if (const auto* h = qstyleoption_cast<const QStyleOptionHeader*>(opt)) {
            // Muted, but for the column the list is sorted by, or a
            // section that is selected.
            const Colors c = Colors::from(opt->palette);
            QStyleOptionHeader copy = *h;
            const bool strong = on(opt, State_Enabled)
                                && (on(opt, State_On) || h->sortIndicator != QStyleOptionHeader::None);
            copy.palette.setColor(QPalette::ButtonText, strong ? c.fg : c.muted);
            copy.palette.setColor(QPalette::WindowText, strong ? c.fg : c.muted);
            QProxyStyle::drawControl(ce, &copy, p, w);
            return;
        }
        break;

    case CE_ItemViewItem:
        // A combo box's list marks its current row as the app's dropdown
        // does: an accent wash and accent text (PE_PanelItemViewItem); in
        // neubrutalism a block of the accent with black text.
        if (const auto* v = qstyleoption_cast<const QStyleOptionViewItem*>(opt); v && comboList(w)) {
            QStyleOptionViewItem copy = *v;
            const Colors c = Colors::from(opt->palette);
            copy.palette.setColor(QPalette::HighlightedText, c.brutal ? c.ink : c.accent);
            QProxyStyle::drawControl(ce, &copy, p, w);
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
                // Neubrutalism: square, as the rest of its shapes.
                const qreal round = c.brutal ? 0 : thick / 2.0;
                Neu n = Neu::pressed(c, kSmallWell, c.base);
                n.radius = round;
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
                    roundedSpan(p, fill, round, true, true,
                                c.brutal ? (on(opt, State_Enabled) ? c.pop : c.muted)
                                         : wash(on(opt, State_Enabled) ? c.accent : c.muted, 0.7));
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
                n.radius = c.brutal ? 0 : kHandle / 2.0;
                if (c.brutal) {
                    // A square over its small shadow, sitting into it while
                    // held.
                    n = Neu::raised(c, kHandleDepth);
                    n.radius = 0;
                    if (held)
                        n.shift = std::min<qreal>(n.offset, spec::brutalShadowSmall);
                }
                if (!held && keyboardFocus(opt))
                    n.strength = kFocus;
                else if (!held && (s->activeSubControls & SC_SliderHandle) && on(opt, State_MouseOver))
                    n.strength = kHover;
                draw(p, face, n);
                p->setRenderHint(QPainter::Antialiasing, !c.brutal);
                p->setPen(Qt::NoPen);
                p->setBrush(on(opt, State_Enabled) ? c.accent : c.muted);
                if (c.brutal)
                    p->drawRect(QRectF(face).translated(n.shift, n.shift).adjusted(5, 5, -5, -5));
                else
                    p->drawEllipse(QRectF(face).center(), 3, 3);
            }
            p->restore();
            return;
        }
        break;

    case CC_ScrollBar:
        if (const auto* sb = qstyleoption_cast<const QStyleOptionSlider*>(opt)) {
            // A pressed-in track and a bar inside it. Under the pointer the
            // bar darkens; held, it takes the accent. Its size never changes.
            const Colors c = Colors::from(opt->palette);
            const QRect track = subControlRect(cc, opt, SC_ScrollBarGroove, w).adjusted(1, 1, -1, -1);
            const QRect handle = subControlRect(cc, opt, SC_ScrollBarSlider, w).adjusted(3, 3, -3, -3);
            p->save();
            if (!on(opt, State_Enabled))
                p->setOpacity(kDisabled);
            Neu n = Neu::pressed(c, 1, c.base);
            n.radius = radiusFor(track);
            draw(p, track, n);
            if ((sb->subControls & SC_ScrollBarSlider) && sb->maximum > sb->minimum && handle.isValid()) {
                const bool held = (sb->activeSubControls & SC_ScrollBarSlider) && on(opt, State_Sunken);
                const bool over = (sb->activeSubControls & SC_ScrollBarSlider) && on(opt, State_MouseOver);
                const QColor color = held ? c.accent
                                     : over ? wash(c.fg, 0.55)
                                     : on(opt, State_MouseOver) ? wash(c.fg, 0.42)
                                                                : wash(c.fg, 0.30);
                roundedSpan(p, handle, radiusFor(handle), true, true, color);
            }
            p->restore();
            return;
        }
        break;

    case CC_Dial:
        if (const auto* d = qstyleoption_cast<const QStyleOptionSlider*>(opt)) {
            // A raised knob with an accent dot at its value, inside a
            // track whose filled part runs from the minimum to the value.
            const Colors c = Colors::from(opt->palette);
            const QRectF r = d->rect;
            const qreal side = std::min(r.width(), r.height());
            const QPointF mid = r.center();
            const qreal outer = side / 2 - 1;
            // QDial asks for notches with SC_DialTickmarks alone.
            const bool notches = d->subControls & SC_DialTickmarks;
            const qreal arc = outer - (notches ? 7 : 3);
            const qreal knob = std::max<qreal>(6, arc - 4 - reach(kHandleDepth));
            const bool enabled = on(opt, State_Enabled);
            // As QStyleHelper places a dial's handle.
            const auto angle = [&](int value) {
                const int at = d->upsideDown ? value : d->maximum - value + d->minimum;
                const qreal span = qreal(d->maximum) - d->minimum;
                if (span <= 0)
                    return M_PI / 2;
                if (d->dialWrapping)
                    return M_PI * 3 / 2 - (at - d->minimum) * 2 * M_PI / span;
                return (M_PI * 8 - (at - d->minimum) * 10 * M_PI / span) / 6;
            };
            const qreal a = angle(d->sliderPosition);
            p->save();
            if (!enabled)
                p->setOpacity(kDisabled);
            p->setRenderHint(QPainter::Antialiasing);

            const QRect face = QRectF(mid.x() - knob, mid.y() - knob, 2 * knob, 2 * knob).toAlignedRect();
            const bool held = on(opt, State_Sunken);
            Neu n = Neu::raised(c, held ? 1 : kHandleDepth);
            n.radius = face.width() / 2.0;
            if (!held && keyboardFocus(opt))
                n.strength = kFocus;
            else if (!held && on(opt, State_MouseOver) && enabled)
                n.strength = kHover;
            draw(p, face, n);

            const QRectF ring_(mid.x() - arc, mid.y() - arc, 2 * arc, 2 * arc);
            const auto deg = [](qreal rad) { return int(std::lround(rad * 180 / M_PI * 16)); };
            p->setBrush(Qt::NoBrush);
            p->setPen(QPen(wash(c.fg, 0.12), 3, Qt::SolidLine, Qt::RoundCap));
            if (d->dialWrapping) {
                p->drawEllipse(ring_);
            } else {
                p->drawArc(ring_, deg(M_PI * 8 / 6), -deg(M_PI * 10 / 6));
                p->setPen(QPen(enabled ? c.accent : c.muted, 3, Qt::SolidLine, Qt::RoundCap));
                const qreal from = angle(d->upsideDown ? d->minimum : d->maximum);
                if (std::abs(a - from) > 1e-3)
                    p->drawArc(ring_, deg(from), deg(a - from));
            }

            if (notches) {
                // QDial::notchSize: a whole number of single steps, about
                // notchTarget pixels apart along the arc.
                int len = int(int(side / 2) * (d->dialWrapping ? 6 : 5) * M_PI / 6);
                if (d->maximum > d->minimum + d->pageStep)
                    len = int(0.5 + qreal(len) * d->pageStep / (d->maximum - d->minimum));
                len = len * d->singleStep / (d->pageStep ? d->pageStep : 1);
                len = std::max(1, len);
                const int step = std::max(1, d->singleStep * std::max(1, int(0.5 + d->notchTarget / len)));
                p->setPen(QPen(wash(c.fg, 0.35), 1));
                for (int v = d->minimum; v <= d->maximum; v += step) {
                    const qreal t = angle(v);
                    const QPointF dir(std::cos(t), -std::sin(t));
                    p->drawLine(mid + dir * (outer - 3), mid + dir * outer);
                    if (d->dialWrapping && v + step > d->maximum)
                        break;
                }
            }

            p->setPen(Qt::NoPen);
            p->setBrush(enabled ? c.accent : c.muted);
            p->drawEllipse(mid + QPointF(std::cos(a), -std::sin(a)) * (knob - 6), 3, 3);
            p->restore();
            return;
        }
        break;

    case CC_TitleBar:
        if (const auto* tb = qstyleoption_cast<const QStyleOptionTitleBar*>(opt)) {
            // A window in a window's title bar: flat, its title muted while
            // another window is active, and buttons drawn as the app's.
            const Colors c = Colors::from(opt->palette);
            const QRect r = tb->rect;
            const bool active = tb->titleBarState & State_Active;
            const auto flags = tb->titleBarFlags;
            const auto state = tb->titleBarState;
            p->fillRect(r, c.face);
            p->fillRect(QRect(r.left(), r.bottom(), r.width(), 1), wash(c.fg, 0.10));

            if (tb->subControls & SC_TitleBarLabel) {
                const QRect label = subControlRect(cc, opt, SC_TitleBarLabel, w);
                QFont f = w ? w->font() : QApplication::font();
                if (active)
                    f.setWeight(QFont::DemiBold);
                p->save();
                p->setFont(f);
                p->setPen(active ? c.fg : c.muted);
                p->drawText(label, Qt::AlignCenter | Qt::TextSingleLine,
                            QFontMetrics(f).elidedText(tb->text, Qt::ElideRight, label.width()));
                p->restore();
            }

            const auto button = [&](SubControl sc, bool shown, StandardPixmap icon) {
                if (!(tb->subControls & sc) || !shown)
                    return;
                const QRect at = subControlRect(cc, opt, sc, w);
                if (!at.isValid())
                    return;
                const bool hot = (tb->activeSubControls & sc) && on(opt, State_MouseOver);
                const bool down = (tb->activeSubControls & sc) && on(opt, State_Sunken);
                if (down) {
                    Neu n = Neu::pressed(c, kSmallWell, c.well);
                    n.radius = radiusFor(at, 4);
                    draw(p, at, n);
                } else if (hot) {
                    roundedSpan(p, at, radiusFor(at, 4), true, true, wash(c.fg, 0.10));
                }
                const int size = std::min({ at.width(), at.height(), 16 });
                QIcon ico = standardIcon(icon, opt, w);
                if (sc == SC_TitleBarSysMenu && !tb->icon.isNull())
                    ico = tb->icon;
                const QPixmap pm = ico.pixmap(QSize(size, size), p->device()->devicePixelRatioF(),
                                              on(opt, State_Enabled) ? QIcon::Normal : QIcon::Disabled);
                p->drawPixmap(alignedRect(Qt::LeftToRight, Qt::AlignCenter, QSize(size, size), at), pm);
            };
            const bool min = flags & Qt::WindowMinimizeButtonHint;
            const bool max = flags & Qt::WindowMaximizeButtonHint;
            const bool shade = flags & Qt::WindowShadeButtonHint;
            button(SC_TitleBarCloseButton, flags & Qt::WindowSystemMenuHint, SP_TitleBarCloseButton);
            button(SC_TitleBarMaxButton, max && !(state & Qt::WindowMaximized), SP_TitleBarMaxButton);
            button(SC_TitleBarMinButton, min && !(state & Qt::WindowMinimized), SP_TitleBarMinButton);
            button(SC_TitleBarNormalButton,
                   (min && (state & Qt::WindowMinimized)) || (max && (state & Qt::WindowMaximized)),
                   SP_TitleBarNormalButton);
            button(SC_TitleBarShadeButton, shade && !(state & Qt::WindowMinimized), SP_TitleBarShadeButton);
            button(SC_TitleBarUnshadeButton, shade && (state & Qt::WindowMinimized), SP_TitleBarUnshadeButton);
            button(SC_TitleBarContextHelpButton, flags & Qt::WindowContextHelpButtonHint,
                   SP_TitleBarContextHelpButton);
            button(SC_TitleBarSysMenu, flags & Qt::WindowSystemMenuHint, SP_TitleBarMenuButton);
            return;
        }
        break;

    case CC_GroupBox:
        if (const auto* gb = qstyleoption_cast<const QStyleOptionGroupBox*>(opt)) {
            // A card, raised as the app's are, its title above it.
            const Colors c = Colors::from(opt->palette);
            const bool enabled = on(opt, State_Enabled);
            if ((gb->subControls & SC_GroupBoxFrame) && !(gb->features & QStyleOptionFrame::Flat)) {
                const QRect frame = subControlRect(cc, opt, SC_GroupBoxFrame, w);
                const Face f = raisedFace(frame, kCardDepth);
                if (f.depth > 0) {
                    Neu n = Neu::raised(c, f.depth);
                    n.radius = radiusFor(f.rect, kCardRadius);
                    draw(p, f.rect, n);
                }
            }
            if ((gb->subControls & SC_GroupBoxLabel) && !gb->text.isEmpty()) {
                const QRect label = subControlRect(cc, opt, SC_GroupBoxLabel, w);
                // The label's rect is the title's own width.
                int flags = Qt::AlignCenter | Qt::TextShowMnemonic | Qt::TextSingleLine | Qt::TextDontClip;
                if (!styleHint(SH_UnderlineShortcut, opt, w))
                    flags |= Qt::TextHideMnemonic;
                p->save();
                p->setFont(titleFont(w));
                p->setPen(enabled ? c.fg : c.muted);
                p->drawText(label, flags, gb->text);
                p->restore();
            }
            if (gb->subControls & SC_GroupBoxCheckBox) {
                QStyleOptionButton box;
                box.QStyleOption::operator=(*gb);
                box.rect = subControlRect(cc, opt, SC_GroupBoxCheckBox, w);
                box.state &= ~State_MouseOver;
                if ((gb->activeSubControls & (SC_GroupBoxCheckBox | SC_GroupBoxLabel)) && on(opt, State_MouseOver))
                    box.state |= State_MouseOver;
                drawPrimitive(PE_IndicatorCheckBox, &box, p, w);
            }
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
                // The list opens under the face, as wide as it; a
                // see-through list's window is wider by its shadow's room
                // and the inset from its card's corners.
                out = translucentPopups() ? face.adjusted(0, 0, popupShadow() + 2, 0) : face;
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

    case CC_ScrollBar:
        if (const auto* sb = qstyleoption_cast<const QStyleOptionSlider*>(opt)) {
            // No arrow buttons: the track is the whole bar. The handle's
            // length and place are worked out as QCommonStyle does.
            const QRect r = sb->rect;
            const bool across = sb->orientation == Qt::Horizontal;
            const int full = across ? r.width() : r.height();
            int len = full;
            if (sb->maximum != sb->minimum) {
                const qint64 range = qint64(sb->maximum) - sb->minimum;
                len = int(qint64(sb->pageStep) * full / (range + sb->pageStep));
                const int least = pixelMetric(PM_ScrollBarSliderMin, opt, w);
                if (len < least || range > INT_MAX / 2)
                    len = least;
                len = std::min(len, full);
            }
            const int start = sliderPositionFromValue(sb->minimum, sb->maximum, sb->sliderPosition, full - len,
                                                      sb->upsideDown);
            const auto span = [&](int from, int length) {
                return across ? QRect(r.x() + from, r.y(), length, r.height())
                              : QRect(r.x(), r.y() + from, r.width(), length);
            };
            QRect out;
            switch (sc) {
            case SC_ScrollBarGroove:
                out = r;
                break;
            case SC_ScrollBarSlider:
                out = span(start, len);
                break;
            case SC_ScrollBarSubPage:
                out = span(0, start);
                break;
            case SC_ScrollBarAddPage:
                out = span(start + len, full - start - len);
                break;
            default:
                // SubLine, AddLine, First, Last: none.
                return {};
            }
            return visualRect(sb->direction, r, out);
        }
        break;

    case CC_GroupBox:
        if (const auto* gb = qstyleoption_cast<const QStyleOptionGroupBox*>(opt)) {
            // The title on a row of its own, in line with the card's face;
            // the card under it, with room for its shadows.
            const QRect r = gb->rect;
            const int R = reach(kCardDepth);
            const bool checkable = gb->subControls & SC_GroupBoxCheckBox;
            const QFontMetrics fm(titleFont(w));
            const int ind = pixelMetric(PM_IndicatorHeight, opt, w);
            const bool titled = !gb->text.isEmpty() || checkable;
            const int th = titled ? std::max(fm.height(), checkable ? ind : 0) : 0;
            const int textWidth = gb->text.isEmpty() ? 0 : fm.horizontalAdvance(gb->text) + 2;
            const int boxWidth = checkable ? ind + (textWidth ? 6 : 0) : 0;
            const int titleWidth = boxWidth + textWidth;
            int x = r.left() + R + 4;
            if (gb->textAlignment & Qt::AlignHCenter)
                x = r.left() + (r.width() - titleWidth) / 2;
            else if (gb->textAlignment & Qt::AlignRight)
                x = r.right() + 1 - R - 4 - titleWidth;
            const bool flat = gb->features & QStyleOptionFrame::Flat;
            const QRect frame = titled ? r.adjusted(0, th + 2, 0, 0) : r;
            QRect out;
            switch (sc) {
            case SC_GroupBoxCheckBox:
                if (!checkable)
                    return {};
                out = QRect(x, r.top() + (th - ind) / 2, ind, ind);
                break;
            case SC_GroupBoxLabel:
                out = QRect(x + boxWidth, r.top(), textWidth, th);
                break;
            case SC_GroupBoxFrame:
                out = frame;
                break;
            case SC_GroupBoxContents:
                // A flat box has no card: its children's own shadows are
                // all the room they need.
                out = flat ? frame : frame.adjusted(R, R, -R, -R);
                break;
            default:
                return QProxyStyle::subControlRect(cc, opt, sc, w);
            }
            return visualRect(gb->direction, r, out);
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
    case SE_ShapedFrameContents:
        // A see-through popup's contents stay on its card; a combo box's
        // list clear of the card's rounded corners.
        if (seeThrough(w)) {
            const QRect card = popupCard(w, opt->rect);
            return w->inherits("QComboBoxPrivateContainer") ? card.adjusted(4, 4, -4, -4) : card;
        }
        break;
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

    case CT_MenuItem:
        if (const auto* mi = qstyleoption_cast<const QStyleOptionMenuItem*>(opt)) {
            if (mi->menuItemType == QStyleOptionMenuItem::Separator) {
                if (mi->text.isEmpty())
                    return { 2 * kMenuPad, 9 };
                const QFontMetrics fm(titleFont(w));
                return { fm.horizontalAdvance(mi->text) + 2 * kMenuPad, fm.height() + 10 };
            }
            int width = contents.width() + 2 * kMenuPad;
            if (mi->menuHasCheckableItems)
                width += kMenuCheck + 8;
            if (mi->maxIconWidth > 0)
                width += mi->maxIconWidth + 6;
            // QMenu adds the widest shortcut's width itself.
            if (mi->text.contains(QLatin1Char('\t')))
                width += kMenuKeysGap;
            if (mi->menuItemType == QStyleOptionMenuItem::SubMenu)
                width += kMenuArrow;
            return { width, std::max(contents.height() + 10, kMenuRow) };
        }
        break;

    case CT_MenuBarItem: {
        const QSize s = QProxyStyle::sizeFromContents(ct, opt, contents, w);
        return { s.width() + 8, std::max(s.height(), kMenuRow) };
    }

    case CT_HeaderSection: {
        const QSize s = QProxyStyle::sizeFromContents(ct, opt, contents, w);
        return { s.width() + 8, std::max(s.height(), 26) };
    }

    case CT_ItemViewItem:
        // A combo box's list has rows as tall as a menu's.
        if (comboList(w)) {
            const QSize s = QProxyStyle::sizeFromContents(ct, opt, contents, w);
            return { s.width() + 8, std::max(s.height() + 8, kMenuRow) };
        }
        break;

    case CT_GroupBox:
        return { contents.width() + 2 * reach(kCardDepth) + 16, contents.height() + 2 * reach(kCardDepth) + 8 };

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
    case PM_ScrollBarExtent:
        return kScrollBar;
    case PM_ScrollBarSliderMin:
        return kScrollBarMin;
    case PM_MenuPanelWidth:
        return 1;
    case PM_MenuHMargin:
    case PM_MenuVMargin:
        return 4;
    case PM_MenuBarPanelWidth:
        return 0;
    case PM_ToolTipLabelFrameWidth:
        return 6;
    case PM_ToolBarExtensionExtent:
        return 22;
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
    // A menu longer than the screen is laid out in columns, not given
    // arrows that scroll it while the pointer rests on them.
    case SH_Menu_Scrollable:
    case SH_Menu_FadeOutOnHide:
    case SH_EtchDisabledText:
        return 0;
    case SH_Menu_SupportsSections:
        return 1;
    case SH_ToolTipLabel_Opacity:
        return 255;
    default:
        break;
    }
    return QProxyStyle::styleHint(sh, opt, w, ret);
}

} // namespace custard
