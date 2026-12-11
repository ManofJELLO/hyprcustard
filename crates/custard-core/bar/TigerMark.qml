import QtQuick
import QtQuick.Shapes

// The volume mark, drawn rather than taken from a font: a cartoon tiger's
// head in profile, singing, with sound waves for the volume (a nod to the
// Doctor who was likened to a tiger). Drawn on a 58 × 40 grid and scaled to
// `size`; the round shapes keep it readable at bar size.
//  - waves: 0 to 3 arcs in front of the open mouth;
//  - muted: mouth closed, no waves, dimmed.
// Room for all three waves is always kept, so the bar never shifts when the
// volume or the mute changes.
Item {
    id: mark

    // 0 to 3.
    property int waves: 3
    property bool muted: false
    // Drawn to this height, in whole pixels.
    property int size: 20

    readonly property real k: mark.size / 40
    readonly property color lineColor: Theme.foreground

    implicitWidth: Math.ceil(58 * mark.k)
    implicitHeight: mark.size
    opacity: mark.muted ? 0.6 : 1

    // The head down to the nose, the same open or shut.
    readonly property string crown:
          "M 9 31 Q 4.5 30.5 5 26.5 Q 2.2 23.5 4.8 19.5 Q 4.2 13.5 7.8 10.5 "
        + "Q 6.5 4 10.8 3.8 Q 14.5 3.8 14.8 7.6 "
        + "Q 21 5 26.5 8.5 Q 29.8 10.8 30.5 13.2 "
        + "Q 34.5 13 36 15.2 Q 37.4 17.8 34.5 19.5 "
    // The open mouth, or the shut one, then the chin and jaw back round.
    readonly property string open:
          "Q 31 20.2 28 21.3 Q 28.2 27 32.8 26.3 Q 33.5 30 28.5 31.8 "
    readonly property string shut:
          "Q 35.6 22.5 33.4 25.2 Q 33.8 30 28.5 31.8 "
    readonly property string jaw: "Q 22 34.2 15 33.2 Q 11.5 32.8 9 31 Z "
    // Cut out of the head: the eye, the stripes, and a smile when shut.
    readonly property string holes:
          "M 22 13.2 A 2.2 2.2 0 1 0 26.4 13.2 A 2.2 2.2 0 1 0 22 13.2 Z "
        + "M 5.6 16 Q 10 15.8 13 17.6 Q 9.5 18.6 6 18.3 Z "
        + "M 4.8 21.6 Q 10 21.6 13.5 23.4 Q 9.5 24.4 5 24 Z "
        + "M 6.5 27.2 Q 10.5 27.4 13 28.8 Q 10 29.8 7.5 29.5 Z "
        + "M 16.5 7.6 Q 18 7.2 19 7.5 L 17.9 11.4 Z "
    readonly property string smile: "M 34.2 21 Q 31.5 22.6 29 21.8 Q 31.5 24 34 22.4 Z "

    Shape {
        width: 58
        height: 40
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }

        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.lineColor
            fillRule: ShapePath.OddEvenFill
            PathSvg {
                path: mark.crown + (mark.muted ? mark.shut : mark.open) + mark.jaw
                      + mark.holes + (mark.muted ? mark.smile : "")
            }
        }
        ShapePath {
            strokeWidth: 3.6
            strokeColor: mark.lineColor
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: {
                    const n = mark.muted ? 0 : Math.max(0, Math.min(3, mark.waves));
                    const arcs = ["M 39.5 19.5 A 6 6 0 0 1 39.5 27.5 ",
                                  "M 44.5 15.5 A 11 11 0 0 1 44.5 31.5 ",
                                  "M 49.5 11.5 A 16 16 0 0 1 49.5 35.5 "];
                    return arcs.slice(0, n).join("");
                }
            }
        }
    }
}
