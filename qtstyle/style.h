// Custard: hyprcustard's Qt 6 style. Fusion underneath, through
// QProxyStyle; the controls people look at are drawn here instead, raised
// out of the window or pressed into it as the app's own are.
//
// Colors come from the palette. With qt6ct as the platform theme (and
// custom_palette=true) that is ~/.config/qt6ct/colors/hyprcustard.conf,
// which hyprcustard writes; qt6ct reloads it when it changes. Without
// qt6ct the style reads that file itself.
//
// Nothing moves unless the user moves it: hover changes color and shading,
// never geometry; a pressed control sinks where it is; no popup or
// scrollbar scrolls, grows or appears on a pointer passing over it.
// qtstyle/motion.cpp (`make style-test`) checks the parts Qt would
// otherwise move.
#pragma once

#include <QProxyStyle>

namespace custard {

class Style : public QProxyStyle {
    Q_OBJECT

public:
    Style();

    void drawPrimitive(PrimitiveElement pe, const QStyleOption* opt, QPainter* p,
                       const QWidget* w = nullptr) const override;
    void drawControl(ControlElement ce, const QStyleOption* opt, QPainter* p,
                     const QWidget* w = nullptr) const override;
    void drawComplexControl(ComplexControl cc, const QStyleOptionComplex* opt, QPainter* p,
                            const QWidget* w = nullptr) const override;
    QRect subControlRect(ComplexControl cc, const QStyleOptionComplex* opt, SubControl sc,
                         const QWidget* w = nullptr) const override;
    QRect subElementRect(SubElement se, const QStyleOption* opt,
                         const QWidget* w = nullptr) const override;
    QSize sizeFromContents(ContentsType ct, const QStyleOption* opt, const QSize& contents,
                           const QWidget* w = nullptr) const override;
    int pixelMetric(PixelMetric pm, const QStyleOption* opt = nullptr,
                    const QWidget* w = nullptr) const override;
    int styleHint(StyleHint sh, const QStyleOption* opt = nullptr, const QWidget* w = nullptr,
                  QStyleHintReturn* ret = nullptr) const override;

    QIcon standardIcon(StandardPixmap sp, const QStyleOption* opt = nullptr,
                       const QWidget* w = nullptr) const override;

    QPalette standardPalette() const override;
    using QProxyStyle::polish;
    void polish(QPalette& palette) override;
    void polish(QApplication* app) override;
    void polish(QWidget* w) override;
    using QProxyStyle::unpolish;
    void unpolish(QApplication* app) override;
    void unpolish(QWidget* w) override;

protected:
    bool eventFilter(QObject* o, QEvent* e) override;
};

} // namespace custard
