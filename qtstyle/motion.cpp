// Checks the Custard style against the rule that nothing moves unless the
// user moves it: a pointer passing over an open list or menu highlights,
// and never scrolls anything. Not installed; `make style-test`.
//
//   motion [style]
//
// Run with QT_QPA_PLATFORM=offscreen and QT_PLUGIN_PATH at the built
// plugin. Exits 0 when every check passes.

#include <QAbstractItemView>
#include <QApplication>
#include <QComboBox>
#include <QCompleter>
#include <QLineEdit>
#include <QCursor>
#include <QMenu>
#include <QMouseEvent>
#include <QScreen>
#include <QScrollBar>
#include <QStyleFactory>
#include <QTest>

#include <cstdio>

namespace {

int failures = 0;

void check(bool ok, const char* what)
{
    std::printf("%s  %s\n", ok ? "ok  " : "FAIL", what);
    if (!ok)
        ++failures;
}

// The pointer moves to `at` in `w`, with `buttons` held.
void move(QWidget* w, const QPoint& at, Qt::MouseButtons buttons = Qt::NoButton)
{
    // Item views' timed scrolling reads the cursor, not the event.
    QCursor::setPos(w->mapToGlobal(at));
    QMouseEvent e(QEvent::MouseMove, QPointF(at), w->mapToGlobal(QPointF(at)), Qt::NoButton, buttons,
                  Qt::NoModifier);
    QApplication::sendEvent(w, &e);
}

void settle()
{
    for (int i = 0; i < 5; ++i)
        QApplication::processEvents();
}

// The pointer comes down from the button into the open list and stops on
// a row the list's edge cuts in half.
void comboList()
{
    QComboBox combo;
    for (int i = 0; i < 40; ++i)
        combo.addItem(QStringLiteral("Item %1").arg(i + 1));
    combo.setMaxVisibleItems(8);
    combo.setCurrentIndex(20);
    combo.setAttribute(Qt::WA_DontShowOnScreen);
    combo.show();
    settle();
    combo.showPopup();
    settle();

    QAbstractItemView* view = combo.view();
    QWidget* port = view->viewport();
    check(view->isVisible(), "combo box list opens");
    check(view->visualRect(combo.model()->index(20, 0)).intersects(port->rect()),
          "combo box list opens with the current item in view");

    // Make a row the bottom edge cuts in half, if the list has none.
    QScrollBar* bar = view->verticalScrollBar();
    QModelIndex cut;
    for (int pass = 0; pass < 2 && !cut.isValid(); ++pass) {
        for (int row = 0; row < combo.count(); ++row) {
            const QRect r = view->visualRect(combo.model()->index(row, 0));
            if (r.top() < port->height() && r.bottom() >= port->height()) {
                cut = combo.model()->index(row, 0);
                break;
            }
        }
        if (!cut.isValid()) {
            view->setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
            settle();
            bar->setValue(bar->value() + view->visualRect(combo.model()->index(0, 0)).height() / 2);
            settle();
        }
    }
    check(cut.isValid(), "combo box list has a row cut by its edge");
    if (!cut.isValid())
        return;

    const int before = bar->value();
    const QRect r = view->visualRect(cut);
    const QPoint at(r.center().x(), (r.top() + port->height()) / 2);
    // Moving in from above, as a pointer coming down from the button does.
    move(port, QPoint(at.x(), 2));
    settle();
    move(port, at);
    settle();
    check(bar->value() == before, "hovering a half-shown row does not scroll the combo box list");
    check(view->indexAt(at) == cut, "the row stays under the pointer");
    check(view->currentIndex() == cut, "hovering a row still highlights it");

    // A row cut by the top edge, which a pointer coming down from the
    // button crosses first; and the same with the button still held, as
    // when the list is opened by pressing and picked by releasing.
    view->setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
    settle();
    view->scrollTo(cut, QAbstractItemView::PositionAtTop);
    bar->setValue(bar->value() + r.height() / 2);
    settle();
    const QModelIndex top = view->indexAt(QPoint(at.x(), 0));
    check(top.isValid() && view->visualRect(top).top() < 0, "combo box list has a row cut by its top edge");
    const int above = bar->value();
    move(port, QPoint(at.x(), 1));
    settle();
    check(bar->value() == above, "entering the list across its top edge does not scroll it");
    check(view->currentIndex() == top, "the row it enters on is highlighted");
    move(port, QPoint(at.x(), 1), Qt::LeftButton);
    QTest::qWait(400);
    check(bar->value() == above, "holding the button just inside the top edge does not scroll the list");
    move(port, QPoint(at.x(), port->height() - 2), Qt::LeftButton);
    QTest::qWait(400);
    check(bar->value() == above, "holding the button just inside the bottom edge does not scroll the list");
    // Dragged past the edge, it is the user scrolling.
    move(port, QPoint(at.x(), port->height() + 10), Qt::LeftButton);
    QTest::qWait(400);
    check(bar->value() > above, "dragging past the bottom edge still scrolls the list");
    view->scrollTo(top, QAbstractItemView::PositionAtTop);
    bar->setValue(bar->value() + view->visualRect(top).height() / 2);
    QMouseEvent release(QEvent::MouseButtonRelease, QPointF(-5, -5), port->mapToGlobal(QPointF(-5, -5)),
                        Qt::LeftButton, Qt::NoButton, Qt::NoModifier);
    QApplication::sendEvent(port, &release);
    settle();

    // The keyboard still brings the row it moves to into view: up from
    // the row the top edge cuts.
    move(port, QPoint(at.x(), 1));
    settle();
    QTest::keyClick(view, Qt::Key_Up);
    settle();
    const QModelIndex next = view->currentIndex();
    check(next.row() == top.row() - 1, "up key moves to the row before");
    check(port->rect().contains(view->visualRect(next)), "up key scrolls the row it moves to into view");
    combo.hidePopup();
}

// A line edit's completions: the same, in a list of their own.
void completions()
{
    QStringList words;
    for (int i = 0; i < 40; ++i)
        words << QStringLiteral("word %1").arg(i + 1, 2, 10, QLatin1Char('0'));
    QLineEdit edit;
    auto* completer = new QCompleter(words, &edit);
    completer->setMaxVisibleItems(7);
    edit.setCompleter(completer);
    edit.setAttribute(Qt::WA_DontShowOnScreen);
    edit.show();
    settle();
    completer->complete();
    settle();
    QAbstractItemView* view = completer->popup();
    QWidget* port = view->viewport();
    check(view->isVisible(), "completion list opens");
    view->setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
    settle();
    QScrollBar* bar = view->verticalScrollBar();
    const int rowHeight = view->visualRect(view->model()->index(0, 0)).height();
    bar->setValue(rowHeight * 3 + rowHeight / 2);
    settle();
    const int before = bar->value();
    const QModelIndex top = view->indexAt(QPoint(10, 0));
    check(top.isValid() && view->visualRect(top).top() < 0, "completion list has a row cut by its top edge");
    move(port, QPoint(10, 1));
    settle();
    move(port, QPoint(10, port->height() - 2));
    settle();
    check(bar->value() == before, "hovering half-shown rows does not scroll the completion list");
}

// A menu longer than the screen (but not wider than it, in columns): no
// scroll arrows that scroll while the pointer rests on them; every item
// is placed on screen.
void tallMenu()
{
    QMenu menu;
    for (int i = 0; i < 80; ++i)
        menu.addAction(QStringLiteral("Action %1").arg(i + 1));
    const QRect screen = QGuiApplication::primaryScreen()->availableGeometry();
    menu.popup(screen.topLeft());
    settle();
    const QList<QAction*> actions = menu.actions();
    bool all = true;
    for (QAction* a : actions)
        all = all && menu.rect().contains(menu.actionGeometry(a));
    check(all, "a menu taller than the screen shows every item, without scrolling");
    check(menu.height() <= screen.height(), "a menu taller than the screen fits on it");
    menu.close();
}

} // namespace

int main(int argc, char** argv)
{
    QApplication app(argc, argv);
    const QString style = argc > 1 ? QString::fromUtf8(argv[1]) : QStringLiteral("custard");
    QStyle* s = QStyleFactory::create(style);
    if (!s) {
        std::printf("FAIL  no style %s\n", qPrintable(style));
        return 3;
    }
    QApplication::setStyle(s);
    comboList();
    completions();
    tallMenu();
    std::printf("%s\n", failures ? "motion: failed" : "motion: all passed");
    return failures ? 1 : 0;
}
