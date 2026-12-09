// Written from style/spec.toml by `make style-spec`. Do not edit here:
// change the spec, which hyprcustard's window, its bar and this style share.

#pragma once

#include <QtGlobal>

namespace spec {

// A value on a dark background and on a light one.
struct Pair {
    qreal onDark;
    qreal onLight;
    constexpr qreal operator()(bool dark) const { return dark ? onDark : onLight; }
};

constexpr int acrylicChosenRaised = 1;
constexpr Pair acrylicDropAlpha{0.55, 0.22};
constexpr qreal acrylicDropBlur = 1.0;
constexpr qreal acrylicDropOffset = 0.8;
constexpr Pair acrylicFaceShade{0.07, 0.5};
constexpr Pair acrylicInnerAlpha{0.6, 0.2};
constexpr Pair acrylicRimAlpha{0.11, 0.6};
constexpr qreal acrylicWellExtra = 0.05;
constexpr Pair acrylicWellShade{-0.45, -0.12};
constexpr Pair acrylicWindowTint{0.72, 0.9};
constexpr Pair brutalFaceShade{0.2, 0.75};
constexpr qreal brutalInkShade = -1.0;
constexpr int brutalInkWidth = 3;
constexpr int brutalLift = 2;
constexpr qreal brutalPopFillLuminance = 0.42;
constexpr qreal brutalPopSaturation = 0.8;
constexpr Pair brutalPopTextLuminance{0.36, 0.1};
constexpr int brutalRadius = 0;
constexpr int brutalShadow = 5;
constexpr int brutalShadowLarge = 8;
constexpr int brutalShadowSmall = 3;
constexpr int depthCard = 4;
constexpr int depthNormal = 3;
constexpr int depthPopup = 4;
constexpr Pair neuConvex{0.05, 0.035};
constexpr Pair neuFloatAlpha{0.8, 0.35};
constexpr qreal neuFloatBlur = 2.5;
constexpr qreal neuFloatOffset = 1.0;
constexpr Pair neuInnerDarkAlpha{0.9, 0.6};
constexpr Pair neuInnerDarkShade{-0.75, -0.32};
constexpr Pair neuInnerLightAlpha{0.55, 0.8};
constexpr Pair neuInnerLightShade{0.2, 1.0};
constexpr qreal neuPopupShade = 0.07;
constexpr qreal neuRaisedBlur = 0.9;
constexpr Pair neuShadowDarkAlpha{1.0, 1.0};
constexpr Pair neuShadowDarkShade{-0.75, -0.28};
constexpr Pair neuShadowLightAlpha{0.85, 0.95};
constexpr Pair neuShadowLightShade{0.22, 1.0};
constexpr qreal neuSunkBlur = 1.1;
constexpr qreal neuSunkOffset = 0.6;
constexpr Pair neuWellShade{-0.16, -0.05};

} // namespace spec
