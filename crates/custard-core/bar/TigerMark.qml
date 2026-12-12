import QtQuick
import QtQuick.Shapes

// The volume mark, drawn rather than taken from a font: a speech bubble
// that is a tiger shouting, ears up, eye squeezed shut, mouth wide open
// with its teeth and tongue showing (a nod to the Doctor who was likened to
// a tiger). Drawn on a 52 × 40 grid and scaled to `size`.
//  - waves: 0 to 3, the speed lines in front of the mouth: none, or all
//    three, longer the louder (one line alone would read as a minus);
//  - muted: no lines, dimmed, the mouth still open;
//  - mono: black and white rather than orange, the tongue still red.
// The colors are the drawing's own, not the scheme's: a scheme's "orange"
// can be any color. Room for the longest lines is always kept, so the bar
// never shifts when the volume or the mute changes.
Item {
    id: mark

    // 0 to 3.
    property int waves: 3
    property bool muted: false
    property bool mono: false
    // Drawn to this height, in whole pixels.
    property int size: 20

    readonly property real k: mark.size / 40
    readonly property color coat: mark.mono ? "#f4f4f4" : "#f08a24"
    readonly property color ink: "#141414"
    readonly property color teeth: "#f2f2f2"
    readonly property color tongue: "#c8324a"

    implicitWidth: Math.ceil(52 * mark.k)
    implicitHeight: mark.size
    opacity: mark.muted ? 0.6 : 1


    Shape {
        width: 52
        height: 40
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }

        ShapePath {
            strokeWidth: 1.6
            strokeColor: mark.ink
            fillColor: mark.coat
            joinStyle: ShapePath.RoundJoin
            // From the tail up round the ears to the upper jaw, in round the
            // open mouth, and from the lower jaw back down to the tail.
            PathSvg {
                path: "M 3 39 L 8.5 31 Q 4 25 4.5 17 Q 5 9 10 6 "
                    + "Q 9 1.5 13 1.5 Q 16.5 1.5 16.8 4.5 Q 21 3.2 25 3.8 Q 26 0.5 29.5 1.2 Q 32.5 2 31.5 6 "
                    + "Q 36.5 8.5 38.5 13 L 22 16.5 Q 17.5 22 20 28 L 37.5 30.5 "
                    + "Q 34.5 36.5 25 37.5 Q 18 38 13 35.5 Z"
            }
        }
        // The mouth, open.
        ShapePath {
            strokeWidth: 1.6
            strokeColor: mark.ink
            fillColor: mark.ink
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: "M 22 16.5 L 38.5 13 Q 41.5 21 37.5 30.5 L 20 28 Q 17.5 22 22 16.5 Z"
            }
        }
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.teeth
            PathSvg {
                path: "M 22.8 16.6 L 38 13.4 L 38.3 15.4 L 36 15.2 L 35.4 17 L 33.5 16.2 L 32.6 18 "
                    + "L 30.6 17.2 L 29.6 18.8 L 27.6 18 L 26.6 19.6 L 24.8 18.6 L 23.6 20 Z "
                    + "M 21 27.4 L 37.2 29.8 L 37.6 28 L 35.4 28 L 34.8 26.4 L 32.8 27.2 L 32.2 25.6 "
                    + "L 30.2 26.4 L 29.6 24.8 L 27.6 25.8 L 27 24.4 L 25 25.4 L 24 24 L 22.6 25.4 Z"
            }
        }
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.tongue
            PathSvg {
                path: "M 22.5 24.5 Q 25 20.5 29 22.5 Q 32 20.5 36 23.5 Q 33 25 29 24.6 Q 25 25.5 22.5 24.5 Z"
            }
        }
        // The eye squeezed shut, and the stripes.
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.ink
            PathSvg {
                path: "M 23.5 7.5 L 29 9.2 L 23.8 10.4 L 24.6 9.1 Z "
                    + "M 18 4.6 L 20.4 4.3 L 19 9 Z "
                    + "M 5 14 Q 10 13.8 13 15.8 Q 9.5 16.8 5.2 16.6 Z "
                    + "M 4.6 20.5 Q 10 20.6 13.5 22.6 Q 9.5 23.6 5 23 Z "
                    + "M 6.4 27 Q 10 27.4 12.5 29.2 Q 9.5 30 7.4 29.6 Z"
            }
        }
        // The speed lines, in the text's color.
        ShapePath {
            strokeWidth: 3
            strokeColor: Theme.foreground
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: {
                    const n = mark.muted ? 0 : Math.max(0, Math.min(3, mark.waves));
                    if (n === 0)
                        return "";
                    // Each line from by the mouth, outward along its own slant.
                    const len = [0, 3.2, 4.9, 6.5][n];
                    const line = (x, y, dx, dy) => "M " + x + " " + y + " L " + (x + dx * len)
                                                 + " " + (y + dy * len) + " ";
                    return line(43.5, 21.5, 1, 0) + line(43, 14, 0.94, -0.34) + line(43, 29, 0.94, 0.34);
                }
            }
        }
    }
}
