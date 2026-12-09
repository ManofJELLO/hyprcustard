// The window's surface, set up before Qt makes it.

#include <QQuickWindow>

// Give windows an alpha channel, so a see-through window color (the acrylic
// style) shows the desktop behind it, which Hyprland blurs. It has to be
// set before the first window is made, and costs nothing while the window
// color is opaque, so it is always on: a style switched to acrylic later
// needs no restart.
extern "C" void custard_window_alpha()
{
    QQuickWindow::setDefaultAlphaBuffer(true);
}
