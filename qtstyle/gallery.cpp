// A test sheet for the Custard style: every widget it draws, in the states
// a resting preview cannot show (under the pointer, held, checked,
// disabled), drawn offscreen to a PNG. Not installed; `make style-gallery`.
//
//   gallery <out.png> [style]
//
// Popups (a menu, a combo box's list, a tooltip) are windows of their own;
// they go to <out>-popups.png.
//
// Run with QT_QPA_PLATFORM=offscreen and QT_PLUGIN_PATH at the built
// plugin; CUSTARD_QT_PALETTE picks a palette file.

#include <QAbstractItemView>
#include <QActionGroup>
#include <QApplication>
#include <QCalendarWidget>
#include <QCheckBox>
#include <QDial>
#include <QComboBox>
#include <QDockWidget>
#include <QDoubleSpinBox>
#include <QGridLayout>
#include <QGroupBox>
#include <QHBoxLayout>
#include <QHeaderView>
#include <QLabel>
#include <QLineEdit>
#include <QMainWindow>
#include <QMdiArea>
#include <QMdiSubWindow>
#include <QMenu>
#include <QMenuBar>
#include <QPainter>
#include <QProgressBar>
#include <QPushButton>
#include <QRadioButton>
#include <QScrollBar>
#include <QSlider>
#include <QSpinBox>
#include <QStatusBar>
#include <QStyleOption>
#include <QStyleFactory>
#include <QTabWidget>
#include <QTableWidget>
#include <QTextEdit>
#include <QToolBar>
#include <QToolBox>
#include <QToolButton>
#include <QToolTip>
#include <QTreeWidget>
#include <QVBoxLayout>

namespace {

// As if the pointer were over it.
template <typename W>
W* hovered(W* w)
{
    w->setAttribute(Qt::WA_UnderMouse);
    return w;
}

template <typename W>
W* disabled(W* w)
{
    w->setEnabled(false);
    return w;
}

QWidget* row(std::initializer_list<QWidget*> widgets)
{
    auto* box = new QWidget;
    auto* l = new QHBoxLayout(box);
    l->setContentsMargins(0, 0, 0, 0);
    for (QWidget* w : widgets)
        l->addWidget(w);
    l->addStretch();
    return box;
}

QGroupBox* group(const QString& title, std::initializer_list<QWidget*> widgets)
{
    auto* g = new QGroupBox(title);
    auto* l = new QVBoxLayout(g);
    for (QWidget* w : widgets)
        l->addWidget(w);
    return g;
}

} // namespace

int main(int argc, char** argv)
{
    QApplication app(argc, argv);
    if (argc < 2)
        return 2;
    const QString style = argc > 2 ? QString::fromUtf8(argv[2]) : QStringLiteral("custard");
    QStyle* s = QStyleFactory::create(style);
    if (!s)
        return 3;
    QApplication::setStyle(s);

    QWidget window;
    auto* grid = new QGridLayout(&window);

    // Buttons
    auto* held = new QPushButton(QStringLiteral("Held"));
    held->setDown(true);
    auto* checked = new QPushButton(QStringLiteral("Checked"));
    checked->setCheckable(true);
    checked->setChecked(true);
    auto* flat = hovered(new QPushButton(QStringLiteral("Flat, hover")));
    flat->setFlat(true);
    auto* withMenu = new QPushButton(QStringLiteral("Menu"));
    withMenu->setMenu(new QMenu(withMenu));
    auto* def = new QPushButton(QStringLiteral("Default"));
    def->setDefault(true);
    auto* tight = new QPushButton(QStringLiteral("Squeezed"));
    tight->setFixedHeight(24);
    grid->addWidget(group(QStringLiteral("Buttons"),
                          { row({ new QPushButton(QStringLiteral("Normal")),
                                  hovered(new QPushButton(QStringLiteral("Hover"))), held, checked }),
                            row({ def, disabled(new QPushButton(QStringLiteral("Disabled"))), flat,
                                  withMenu, tight }) }),
                    0, 0, 1, 2);

    // Tool buttons
    auto tool = [](const QString& text, bool autoRaise) {
        auto* t = new QToolButton;
        t->setText(text);
        t->setAutoRaise(autoRaise);
        return t;
    };
    auto* toolOn = tool(QStringLiteral("On"), true);
    toolOn->setCheckable(true);
    toolOn->setChecked(true);
    grid->addWidget(group(QStringLiteral("Tool buttons"),
                          { row({ tool(QStringLiteral("Auto"), true),
                                  hovered(tool(QStringLiteral("Hover"), true)), toolOn,
                                  tool(QStringLiteral("Raised"), false),
                                  tool(QStringLiteral("..."), false) }) }),
                    1, 0);

    // Checks
    auto* tri = new QCheckBox(QStringLiteral("Partly"));
    tri->setTristate(true);
    tri->setCheckState(Qt::PartiallyChecked);
    auto* offDisabled = disabled(new QCheckBox(QStringLiteral("Disabled")));
    auto* onDisabled = disabled(new QCheckBox(QStringLiteral("Disabled, on")));
    onDisabled->setChecked(true);
    auto* radioOn = new QRadioButton(QStringLiteral("On"));
    radioOn->setChecked(true);
    grid->addWidget(group(QStringLiteral("Checks"),
                          { row({ new QCheckBox(QStringLiteral("Off")),
                                  hovered(new QCheckBox(QStringLiteral("Hover"))), tri }),
                            row({ offDisabled, onDisabled }),
                            row({ new QRadioButton(QStringLiteral("Off")), radioOn,
                                  disabled(new QRadioButton(QStringLiteral("Disabled"))) }) }),
                    1, 1);

    // Fields
    auto* spin = new QSpinBox;
    spin->setValue(42);
    auto* plusMinus = new QDoubleSpinBox;
    plusMinus->setButtonSymbols(QAbstractSpinBox::PlusMinus);
    plusMinus->setValue(1.5);
    auto* atMax = new QSpinBox;
    atMax->setRange(0, 10);
    atMax->setValue(10);
    auto* editable = new QComboBox;
    editable->setEditable(true);
    editable->addItem(QStringLiteral("Editable combo"));
    auto* combo = hovered(new QComboBox);
    combo->addItem(QStringLiteral("Combo, hover"));
    auto* empty = new QLineEdit;
    empty->setPlaceholderText(QStringLiteral("Placeholder"));
    grid->addWidget(group(QStringLiteral("Fields"),
                          { row({ new QLineEdit(QStringLiteral("Text")), empty,
                                  disabled(new QLineEdit(QStringLiteral("Disabled"))) }),
                            row({ spin, plusMinus, atMax, disabled(new QSpinBox) }),
                            row({ editable, combo, disabled(new QComboBox) }) }),
                    2, 0, 1, 2);

    // Sliders and bars
    auto slider = [](Qt::Orientation o, int value, QSlider::TickPosition ticks) {
        auto* s = new QSlider(o);
        s->setValue(value);
        s->setTickPosition(ticks);
        s->setTickInterval(10);
        if (o == Qt::Horizontal)
            s->setMinimumWidth(180);
        else
            s->setMinimumHeight(120);
        return s;
    };
    auto bar = [](int value, Qt::Orientation o = Qt::Horizontal) {
        auto* b = new QProgressBar;
        b->setOrientation(o);
        b->setValue(value);
        return b;
    };
    auto* busy = new QProgressBar;
    busy->setRange(0, 0);
    auto* inverted = bar(30);
    inverted->setInvertedAppearance(true);
    auto* sliders = new QWidget;
    auto* sl = new QGridLayout(sliders);
    sl->addWidget(slider(Qt::Horizontal, 30, QSlider::NoTicks), 0, 0);
    sl->addWidget(slider(Qt::Horizontal, 70, QSlider::TicksBelow), 1, 0);
    sl->addWidget(disabled(slider(Qt::Horizontal, 50, QSlider::NoTicks)), 2, 0);
    sl->addWidget(bar(0), 3, 0);
    sl->addWidget(bar(100), 4, 0);
    sl->addWidget(inverted, 5, 0);
    sl->addWidget(busy, 6, 0);
    sl->addWidget(slider(Qt::Vertical, 25, QSlider::TicksBothSides), 0, 1, 7, 1);
    sl->addWidget(bar(60, Qt::Vertical), 0, 2, 7, 1);
    grid->addWidget(group(QStringLiteral("Sliders and bars"), { sliders }), 3, 0);

    // Views and tabs
    auto* tree = new QTreeWidget;
    tree->setColumnCount(3);
    tree->setHeaderLabels({ QStringLiteral("Name"), QStringLiteral("Size"), QStringLiteral("Kind") });
    tree->setSelectionBehavior(QAbstractItemView::SelectRows);
    for (int i = 0; i < 4; ++i)
        new QTreeWidgetItem(tree, { QStringLiteral("Item %1").arg(i + 1), QStringLiteral("%1 kB").arg(i * 12),
                                    QStringLiteral("File") });
    tree->topLevelItem(1)->setSelected(true);
    tree->setSortingEnabled(true);
    tree->sortByColumn(0, Qt::AscendingOrder);
    tree->setMinimumHeight(110);
    // A frameless list, as Octopi's package list is: Custard draws its well.
    auto* bare = new QTreeWidget;
    bare->setFrameShape(QFrame::NoFrame);
    bare->setIndentation(0);
    bare->setColumnCount(2);
    bare->setHeaderLabels({ QStringLiteral("Frameless"), QStringLiteral("Version") });
    // With alternating rows, the last of which reaches the well's rounded
    // bottom corners.
    bare->setAlternatingRowColors(true);
    for (int i = 0; i < 12; ++i)
        new QTreeWidgetItem(bare, { QStringLiteral("package-%1").arg(i + 1), QStringLiteral("1.%1-1").arg(i) });
    bare->topLevelItem(0)->setSelected(true);
    bare->setMinimumHeight(90);
    auto* tabs = new QTabWidget;
    tabs->addTab(new QTextEdit(QStringLiteral("A text area in a tab.")), QStringLiteral("Chosen"));
    tabs->addTab(new QWidget, QStringLiteral("Other"));
    tabs->addTab(new QWidget, QStringLiteral("Disabled"));
    tabs->setTabEnabled(2, false);
    grid->addWidget(group(QStringLiteral("Views and tabs"), { tree, bare, tabs }), 3, 1);

    // Scrollbars, frames and lines
    auto scrollBar = [](Qt::Orientation o, int value) {
        auto* b = new QScrollBar(o);
        b->setRange(0, 100);
        b->setPageStep(30);
        b->setValue(value);
        if (o == Qt::Horizontal)
            b->setMinimumWidth(160);
        else
            b->setMinimumHeight(110);
        return b;
    };
    auto frame = [](QFrame::Shape shape, QFrame::Shadow shadow, const QString& text) {
        auto* f = new QLabel(text);
        f->setFrameShape(shape);
        f->setFrameShadow(shadow);
        f->setMargin(6);
        return f;
    };
    auto line = [](QFrame::Shape shape) {
        auto* f = new QFrame;
        f->setFrameShape(shape);
        f->setFrameShadow(QFrame::Sunken);
        return f;
    };
    auto* bars = new QWidget;
    auto* bl = new QGridLayout(bars);
    bl->addWidget(scrollBar(Qt::Horizontal, 0), 0, 0);
    bl->addWidget(hovered(scrollBar(Qt::Horizontal, 40)), 1, 0);
    bl->addWidget(disabled(scrollBar(Qt::Horizontal, 100)), 2, 0);
    bl->addWidget(line(QFrame::HLine), 3, 0);
    bl->addWidget(row({ frame(QFrame::StyledPanel, QFrame::Sunken, QStringLiteral("Sunken")),
                        frame(QFrame::StyledPanel, QFrame::Raised, QStringLiteral("Raised")),
                        frame(QFrame::Box, QFrame::Plain, QStringLiteral("Box")) }),
                  4, 0);
    bl->addWidget(scrollBar(Qt::Vertical, 70), 0, 1, 5, 1);
    bl->addWidget(line(QFrame::VLine), 0, 2, 5, 1);
    auto* table = new QTableWidget(3, 2);
    table->setHorizontalHeaderLabels({ QStringLiteral("Key"), QStringLiteral("Value") });
    for (int i = 0; i < 3; ++i) {
        table->setItem(i, 0, new QTableWidgetItem(QStringLiteral("key%1").arg(i)));
        table->setItem(i, 1, new QTableWidgetItem(QString::number(i * 7)));
    }
    table->setAlternatingRowColors(true);
    table->setMinimumSize(200, 120);
    bl->addWidget(table, 0, 3, 5, 1);
    grid->addWidget(group(QStringLiteral("Scrollbars, frames and lines"), { bars }), 4, 0);

    // Group boxes
    auto* checkable = new QGroupBox(QStringLiteral("Checkable"));
    checkable->setCheckable(true);
    (new QVBoxLayout(checkable))->addWidget(new QPushButton(QStringLiteral("Inside")));
    auto* off = new QGroupBox(QStringLiteral("Checkable, off"));
    off->setCheckable(true);
    off->setChecked(false);
    (new QVBoxLayout(off))->addWidget(new QPushButton(QStringLiteral("Inside")));
    auto* flatBox = new QGroupBox(QStringLiteral("Flat"));
    flatBox->setFlat(true);
    (new QVBoxLayout(flatBox))->addWidget(new QCheckBox(QStringLiteral("Inside")));
    auto* boxes = new QWidget;
    auto* gl = new QHBoxLayout(boxes);
    gl->setContentsMargins(0, 0, 0, 0);
    gl->addWidget(checkable);
    gl->addWidget(off);
    gl->addWidget(flatBox);
    grid->addWidget(group(QStringLiteral("Group boxes"), { boxes }), 4, 1);

    // A main window: menu bar, toolbar, dock, status bar
    auto* main = new QMainWindow;
    main->setWindowFlags(Qt::Widget);
    auto* file = main->menuBar()->addMenu(QStringLiteral("&File"));
    file->addAction(QStringLiteral("Open"));
    main->menuBar()->addMenu(QStringLiteral("&Edit"));
    main->menuBar()->addMenu(QStringLiteral("&View"));
    auto* tools = main->addToolBar(QStringLiteral("Tools"));
    tools->addAction(QStringLiteral("New"));
    tools->addAction(QStringLiteral("Save"));
    tools->addSeparator();
    auto* toggled = tools->addAction(QStringLiteral("Bold"));
    toggled->setCheckable(true);
    toggled->setChecked(true);
    for (int i = 0; i < 8; ++i)
        tools->addAction(QStringLiteral("More %1").arg(i + 1));
    auto* dock = new QDockWidget(QStringLiteral("Dock"));
    dock->setWidget(new QLabel(QStringLiteral("  A docked panel")));
    main->addDockWidget(Qt::LeftDockWidgetArea, dock);
    main->setCentralWidget(new QTextEdit(QStringLiteral("The central area.")));
    main->statusBar()->showMessage(QStringLiteral("A status message"));
    main->statusBar()->addPermanentWidget(new QLabel(QStringLiteral("Permanent")));
    main->setFixedSize(560, 220);
    grid->addWidget(group(QStringLiteral("Menu bar, toolbar, dock, status bar"), { main }), 5, 0, 1, 2);

    // Dials, a tool box, a calendar, windows in a window
    auto dial = [](int value, bool notches) {
        auto* d = new QDial;
        d->setValue(value);
        d->setNotchesVisible(notches);
        d->setFixedSize(80, 80);
        return d;
    };
    auto* box = new QToolBox;
    box->addItem(new QLabel(QStringLiteral("  The open page.")), QStringLiteral("Open page"));
    box->addItem(new QWidget, QStringLiteral("Another page"));
    box->addItem(new QWidget, QStringLiteral("Disabled page"));
    box->setItemEnabled(2, false);
    box->setMinimumSize(200, 140);
    box->setMaximumHeight(150);
    auto* calendar = new QCalendarWidget;
    calendar->setSelectedDate(QDate(2026, 12, 7));
    calendar->setCurrentPage(2026, 12);
    calendar->setMaximumHeight(240);
    auto* mdi = new QMdiArea;
    for (int i = 0; i < 2; ++i) {
        auto* sub = mdi->addSubWindow(new QLabel(QStringLiteral("  Window %1").arg(i + 1)));
        sub->setWindowTitle(i ? QStringLiteral("Active") : QStringLiteral("Inactive"));
        sub->setGeometry(12 + i * 90, 10 + i * 40, 200, 110);
        sub->show();
    }
    mdi->setActiveSubWindow(mdi->subWindowList().last());
    mdi->setMinimumSize(320, 180);
    mdi->setMaximumHeight(240);
    auto* more = new QWidget;
    auto* ml = new QGridLayout(more);
    ml->addWidget(row({ dial(30, false), dial(70, true), disabled(dial(50, true)) }), 0, 0);
    ml->addWidget(box, 1, 0);
    ml->addWidget(calendar, 0, 1, 2, 1);
    ml->addWidget(mdi, 0, 2, 2, 1);
    grid->addWidget(group(QStringLiteral("Dials, tool box, calendar, windows in a window"), { more }), 6, 0, 1, 2);

    window.setAttribute(Qt::WA_DontShowOnScreen);
    window.resize(window.sizeHint().expandedTo(QSize(760, 0)));
    window.show();
    QApplication::processEvents();
    const QString out = QString::fromUtf8(argv[1]);
    if (!window.grab().save(out))
        return 1;

    // Popups, each grabbed and laid side by side.
    QList<QPixmap> shots;

    QMenu menu;
    menu.addSection(QStringLiteral("Section"));
    menu.addAction(QStringLiteral("Plain"));
    auto* withKeys = menu.addAction(QStringLiteral("With shortcut"));
    withKeys->setShortcut(QKeySequence(QStringLiteral("Ctrl+Shift+S")));
    withKeys->setShortcutVisibleInContextMenu(true);
    auto* chosen = menu.addAction(QStringLiteral("Selected"));
    menu.addAction(QStringLiteral("Disabled"))->setEnabled(false);
    menu.addSeparator();
    auto* check = menu.addAction(QStringLiteral("Check, on"));
    check->setCheckable(true);
    check->setChecked(true);
    menu.addAction(QStringLiteral("Check, off"))->setCheckable(true);
    auto* radios = new QActionGroup(&menu);
    for (int i = 0; i < 2; ++i) {
        auto* a = menu.addAction(i ? QStringLiteral("Radio, off") : QStringLiteral("Radio, on"));
        a->setCheckable(true);
        a->setChecked(i == 0);
        radios->addAction(a);
    }
    menu.addSeparator();
    menu.addMenu(QStringLiteral("Submenu"))->addAction(QStringLiteral("Inside"));
    menu.popup(QPoint(0, 0));
    QApplication::processEvents();
    menu.setActiveAction(chosen);
    QApplication::processEvents();
    shots << menu.grab();
    menu.close();

    QComboBox list;
    for (int i = 0; i < 12; ++i)
        list.addItem(QStringLiteral("Choice %1").arg(i + 1));
    list.setCurrentIndex(3);
    list.setAttribute(Qt::WA_DontShowOnScreen);
    list.show();
    QApplication::processEvents();
    list.showPopup();
    QApplication::processEvents();
    shots << list.view()->parentWidget()->grab();
    list.hidePopup();

    QToolTip::showText(QPoint(0, 0), QStringLiteral("A tooltip, in the palette's tooltip colors"));
    QApplication::processEvents();
    for (QWidget* top : QApplication::topLevelWidgets())
        if (top->inherits("QTipLabel") && top->isVisible())
            shots << top->grab();

    // States no widget here can be put in: drawn through the style.
    {
        QStyle* st = QApplication::style();
        QPixmap states(QSize(300, 150) * window.devicePixelRatio());
        states.setDevicePixelRatio(window.devicePixelRatio());
        states.fill(window.palette().color(QPalette::Window));
        QPainter sp(&states);
        auto barItem = [&](int x, const QString& text, QStyle::State state) {
            QStyleOptionMenuItem o;
            o.initFrom(&window);
            o.rect = QRect(x, 4, 70, 28);
            o.text = text;
            o.menuItemType = QStyleOptionMenuItem::Normal;
            o.state = QStyle::State_Enabled | state;
            st->drawControl(QStyle::CE_MenuBarItem, &o, &sp);
        };
        barItem(4, QStringLiteral("Rest"), {});
        barItem(78, QStringLiteral("Hover"), QStyle::State_Selected);
        barItem(152, QStringLiteral("Open"), QStyle::State_Selected | QStyle::State_Sunken);
        auto scroll = [&](int y, QStyle::State state, QStyle::SubControls active) {
            QStyleOptionSlider o;
            o.initFrom(&window);
            o.rect = QRect(4, y, 220, 14);
            o.orientation = Qt::Horizontal;
            o.minimum = 0;
            o.maximum = 100;
            o.pageStep = 30;
            o.sliderPosition = o.sliderValue = 40;
            o.subControls = QStyle::SC_All;
            o.activeSubControls = active;
            o.state = QStyle::State_Enabled | QStyle::State_Horizontal | state;
            st->drawComplexControl(QStyle::CC_ScrollBar, &o, &sp);
        };
        scroll(44, QStyle::State_MouseOver, QStyle::SC_ScrollBarSlider);
        scroll(64, QStyle::State_MouseOver | QStyle::State_Sunken, QStyle::SC_ScrollBarSlider);
        auto header = [&](int x, const QString& text, QStyle::State state) {
            QStyleOptionHeader o;
            o.initFrom(&window);
            o.rect = QRect(x, 92, 90, 26);
            o.text = text;
            o.orientation = Qt::Horizontal;
            o.position = QStyleOptionHeader::Middle;
            o.state = QStyle::State_Enabled | QStyle::State_Raised | state;
            st->drawControl(QStyle::CE_Header, &o, &sp);
        };
        header(4, QStringLiteral("Rest"), {});
        header(94, QStringLiteral("Hover"), QStyle::State_MouseOver);
        header(184, QStringLiteral("Pressed"), QStyle::State_Sunken);
        sp.end();
        shots << states;
    }

    int width = 16, height = 0;
    for (const QPixmap& pm : shots) {
        width += int(pm.width() / pm.devicePixelRatio()) + 16;
        height = std::max(height, int(pm.height() / pm.devicePixelRatio()));
    }
    QPixmap sheet(QSize(width, height + 32) * window.devicePixelRatio());
    sheet.setDevicePixelRatio(window.devicePixelRatio());
    sheet.fill(window.palette().color(QPalette::Window));
    QPainter painter(&sheet);
    // Stripes behind the popups, so a see-through one shows it.
    QColor stripe = window.palette().color(QPalette::WindowText);
    stripe.setAlphaF(0.12f);
    painter.setPen(QPen(stripe, 6));
    for (int d = -height - 32; d < width; d += 24)
        painter.drawLine(d, height + 32, d + height + 32, 0);
    int x = 16;
    for (const QPixmap& pm : shots) {
        painter.drawPixmap(x, 16, pm);
        x += int(pm.width() / pm.devicePixelRatio()) + 16;
    }
    painter.end();
    QString popups = out;
    popups.replace(QStringLiteral(".png"), QStringLiteral("-popups.png"));
    return sheet.save(popups) ? 0 : 1;
}
