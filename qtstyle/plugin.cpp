// The plugin Qt loads the Custard style from: styles/libcustard-style.so.

#include "style.h"

#include <QStylePlugin>

namespace custard {

class Plugin : public QStylePlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QStyleFactoryInterface_iid FILE "custard.json")

public:
    QStyle* create(const QString& key) override
    {
        if (key.compare(QLatin1String("custard"), Qt::CaseInsensitive) == 0)
            return new Style;
        return nullptr;
    }
};

} // namespace custard

#include "plugin.moc"
