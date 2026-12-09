// The application font, which plain QML Text items take their family from.
//
// cxx-qt-lib can read QGuiApplication's font but not set it, so these two
// small functions do. The font Qt started with — the platform theme's, which
// is qt6ct's or the desktop's — is kept the first time either is called, so
// following the system again puts it back exactly.
#pragma once

#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtGui/QFont>
#include <QtGui/QFontDatabase>
#include <QtGui/QGuiApplication>

namespace hyprcustard {

inline const QFont& system_font()
{
    static const QFont font = QGuiApplication::font();
    return font;
}

// The family chosen in Settings when the app started; empty for the
// system's.
inline QString& chosen_at_start()
{
    static QString family;
    return family;
}

// An empty family follows the system font.
inline void set_app_font(const QString& family)
{
    chosen_at_start() = family;
    QFont font = system_font();
    if (!family.isEmpty()) {
        font.setFamilies(QStringList{ family });
    }
    QGuiApplication::setFont(font);
}

inline QString system_font_family()
{
    return system_font().family();
}

inline QString startup_app_font()
{
    return chosen_at_start();
}

// What code, paths and values are drawn in: the app's font when it is
// itself monospaced, so choosing one changes all the text; otherwise
// fontconfig's monospace.
inline QString app_mono_family()
{
    const QString family = QGuiApplication::font().family();
    if (QFontDatabase::isFixedPitch(family))
        return family;
    return QStringLiteral("monospace");
}

// The installed monospaced families, one per line.
inline QString fixed_families()
{
    QStringList out;
    for (const QString& f : QFontDatabase::families())
        if (QFontDatabase::isFixedPitch(f) && !QFontDatabase::isPrivateFamily(f))
            out << f;
    return out.join(QLatin1Char('\n'));
}

} // namespace hyprcustard
