import QtQuick

// Says to Stats that something shows a reading, while `on`, so that only
// what is shown is read.
QtObject {
    id: need

    property string stat: ""
    property bool on: false
    property string held: ""

    function sync() {
        const want = need.on && need.stat !== "none" ? need.stat : "";
        if (want === need.held)
            return;
        const had = need.held;
        need.held = want;
        if (want !== "")
            Stats.take(want);
        if (had !== "")
            Stats.drop(had);
    }
    onStatChanged: need.sync()
    onOnChanged: need.sync()
    Component.onCompleted: need.sync()
    Component.onDestruction: if (need.held !== "") Stats.drop(need.held)
}
