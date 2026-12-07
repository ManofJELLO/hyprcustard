// A test sheet for the Custard style: every widget it draws, in the states
// a resting preview cannot show (under the pointer, held, checked,
// disabled), drawn offscreen to a PNG. Not installed; `make style-gallery`.
//
//   gallery <out.png> [style]
//
// Run with QT_QPA_PLATFORM=offscreen and QT_PLUGIN_PATH at the built
// plugin; CUSTARD_QT_PALETTE picks a palette file.

#include <QApplication>
#include <QCheckBox>
#include <QComboBox>
#include <QDoubleSpinBox>
#include <QGridLayout>
#include <QGroupBox>
#include <QHBoxLayout>
#include <QLabel>
#include <QLineEdit>
#include <QMenu>
#include <QProgressBar>
#include <QPushButton>
#include <QRadioButton>
#include <QSlider>
#include <QSpinBox>
#include <QStyleFactory>
#include <QTabWidget>
#include <QTextEdit>
#include <QToolButton>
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
    tree->setMinimumHeight(110);
    auto* tabs = new QTabWidget;
    tabs->addTab(new QTextEdit(QStringLiteral("A text area in a tab.")), QStringLiteral("Chosen"));
    tabs->addTab(new QWidget, QStringLiteral("Other"));
    tabs->addTab(new QWidget, QStringLiteral("Disabled"));
    tabs->setTabEnabled(2, false);
    grid->addWidget(group(QStringLiteral("Views and tabs"), { tree, tabs }), 3, 1);

    window.setAttribute(Qt::WA_DontShowOnScreen);
    window.resize(window.sizeHint().expandedTo(QSize(760, 0)));
    window.show();
    QApplication::processEvents();
    return window.grab().save(QString::fromUtf8(argv[1])) ? 0 : 1;
}
