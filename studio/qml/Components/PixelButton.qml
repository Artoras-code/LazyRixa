
import QtQuick

Rectangle {
    id: root
    property var tokens
    property string label: "BUTTON"

    signal activated()

    // Tamaño
    implicitWidth: Math.max(180, buttonText.implicitWidth + 28)
    implicitHeight: 44

    // Estilo
    radius: 0

    readonly property bool highlighted:
        mouseArea.containsMouse || activeFocus

    color: highlighted
        ? tokens.accent
        : tokens.background

    border.width: activeFocus ? 3 : 2
    border.color: tokens.accent

    // Accesibilidad mediante teclado
    activeFocusOnTab: true

    Keys.onPressed: function(event) {
        if (event.key === Qt.Key_Return ||
            event.key === Qt.Key_Enter ||
            event.key === Qt.Key_Space) {

            root.activated()
            event.accepted = true
        }
    }

    Text {
        id: buttonText

        anchors.centerIn: parent

        text: "[ " + root.label + " ]"

        font.family: root.tokens.fontFamily
        font.pixelSize: 15

        color: root.highlighted
            ? root.tokens.background
            : root.tokens.foreground
    }

    MouseArea {
        id: mouseArea

        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor

        onClicked: root.activated()
    }
}
