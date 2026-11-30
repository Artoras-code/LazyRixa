
import QtQuick
import QtQuick.Window
import LazyRixa

Window {
    id: window

    width: 1000
    height: 650

    minimumWidth: 720
    minimumHeight: 480

    visible: true
    title: "LazyRixa Studio v0.1.0"

    // ======================================
    // SISTEMA DE TEMAS
    // ======================================

    Theme {
        id: theme
    }

    color: theme.background

    property string statusMessage: "SYSTEM READY"

    // ======================================
    // PANTALLA DE BIENVENIDA
    // ======================================

    WelcomePage {
        anchors.fill: parent

        tokens: theme
        statusMessage: window.statusMessage

        onActionSelected: function(action) {
            window.statusMessage =
                action + " / NOT IMPLEMENTED YET"
        }

        onThemeSelected: function(key, label) {
            theme.palette = key

            window.statusMessage =
                "THEME / " + label
        }
    }

    // ======================================
    // ESTADO DE CORE Y HYPRLAND
    // ======================================

    Column {
        anchors.top: parent.top
        anchors.right: parent.right

        anchors.topMargin: 25
        anchors.rightMargin: 30

        spacing: 6
        z: 10

        Text {
            anchors.right: parent.right

            text: coreClient.status

            color: coreClient.ready
                ? theme.foreground
                : theme.accent

            font.family: theme.fontFamily
            font.pixelSize: 12
        }

        Text {
            anchors.right: parent.right

            text: coreClient.systemStatus === "SYSTEM / DETECTED"
                ? "HYPRLAND / "
                    + coreClient.hyprlandVersion
                    + " / "
                    + coreClient.configFormat.toUpperCase()
                : coreClient.systemStatus

            color: theme.accent

            font.family: theme.fontFamily
            font.pixelSize: 12
        }
    }

    // ======================================
    // INICIAR IPC
    // ======================================

    Component.onCompleted: {
        coreClient.connectToCore()
    }
}
