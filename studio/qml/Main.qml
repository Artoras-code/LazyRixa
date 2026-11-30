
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

    // =====================================
    // SISTEMA DE TEMAS
    // =====================================

    Theme {
        id: theme
    }

    color: theme.background

    // =====================================
    // ESTADO DE LA INTERFAZ
    // =====================================

    property string statusMessage: "SYSTEM READY"
    property bool systemInfoVisible: false

    // =====================================
    // PANTALLA DE BIENVENIDA
    // =====================================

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
            window.statusMessage = "THEME / " + label
        }
    }

    // =====================================
    // ESTADO DE CORE Y HYPRLAND
    // =====================================

    Column {
        width: 300

        anchors.top: parent.top
        anchors.right: parent.right

        anchors.topMargin: 25
        anchors.rightMargin: 30

        spacing: 6

        Text {
            width: parent.width

            text: coreClient.status

            horizontalAlignment: Text.AlignRight

            color: coreClient.ready
                ? theme.foreground
                : theme.accent

            font.family: theme.fontFamily
            font.pixelSize: 12
        }

        Text {
            width: parent.width

            text: coreClient.systemStatus === "SYSTEM / DETECTED"
                ? "HYPRLAND / "
                    + coreClient.hyprlandVersion
                    + " / "
                    + coreClient.configFormat.toUpperCase()
                : coreClient.systemStatus

            horizontalAlignment: Text.AlignRight

            color: theme.accent

            font.family: theme.fontFamily
            font.pixelSize: 12
        }

        // BOTON PARA ABRIR SYSTEM INFO
        Item {
            width: parent.width
            height: 42

            PixelButton {
                anchors.right: parent.right

                width: 180
                height: 38

                tokens: theme
                label: "SYSTEM INFO"

                onActivated: {
                    window.systemInfoVisible = true
                }
            }
        }
    }

    // =====================================
    // VENTANA MODAL SYSTEM INFO
    // =====================================

    Item {
        anchors.fill: parent

        visible: window.systemInfoVisible
        z: 20

        // Fondo oscurecido
        Rectangle {
            anchors.fill: parent
            color: "#B3292831"

            MouseArea {
                anchors.fill: parent

                onClicked: {
                    window.systemInfoVisible = false
                }
            }
        }

        // Panel central
        SystemInfo {
            anchors.centerIn: parent

            width: Math.min(520, parent.width - 48)
            height: 410

            tokens: theme
            client: coreClient

            onCloseRequested: {
                window.systemInfoVisible = false
            }
        }
    }

    // =====================================
    // INICIAR IPC
    // =====================================

    Component.onCompleted: {
        coreClient.connectToCore()
    }
}
