
import QtQuick

Item {
    id: root

    required property var tokens

    // personalizables
    property string label: "SECTION"
    property bool centered: false
    property int fontSize: 18
    property color textColor: tokens.accent

    implicitWidth: headerText.implicitWidth
    implicitHeight: headerText.implicitHeight

    Text {
        id: headerText

        anchors.fill: parent

        text: "┌─ " + root.label + " ─┐"

        color: root.textColor

        font.family: root.tokens.fontFamily
        font.pixelSize: root.fontSize

        horizontalAlignment: root.centered
            ? Text.AlignHCenter
            : Text.AlignLeft

        verticalAlignment: Text.AlignVCenter

        elide: Text.ElideRight
    }
}
