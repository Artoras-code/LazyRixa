
import QtQuick
import LazyRixa

Item {
    id: root

    required property var tokens
    required property var client

    signal closeRequested()

    implicitWidth: 520
    implicitHeight: 410

    // =====================================
    // PANEL PIXEL ART
    // =====================================

    PixelPanel {
        anchors.fill: parent
        tokens: root.tokens
    }

    // Evitar que los clics dentro del panel
    // cierren el fondo modal.
    MouseArea {
        anchors.fill: parent
    }

    Column {
        anchors.fill: parent
        anchors.margins: 24
        spacing: 15

        AsciiHeader {
            width: parent.width
            height: 28

            tokens: root.tokens
            label: "SYSTEM INFO"
            fontSize: 18
        }

        Rectangle {
            width: parent.width
            height: 2
            color: root.tokens.secondary
        }

        Text {
            text: "> DETECTED ENVIRONMENT"

            font.family: root.tokens.fontFamily
            font.pixelSize: 13
            color: root.tokens.accent
        }

        // =====================================
        // CORE
        // =====================================

        Row {
            width: parent.width
            spacing: 10

            Text {
                width: 165
                text: "CORE / LAST HELLO"
                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.foreground
            }

            Text {
                width: parent.width - 175

                text: root.client.status

                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.accent
                elide: Text.ElideRight
            }
        }

        // =====================================
        // COMPOSITOR
        // =====================================

        Row {
            width: parent.width
            spacing: 10

            Text {
                width: 165
                text: "COMPOSITOR"
                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.foreground
            }

            Text {
                text: root.client.hyprlandActive
                    ? "HYPRLAND"
                    : "NOT DETECTED"

                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.accent
            }
        }

        // =====================================
        // VERSION
        // =====================================

        Row {
            width: parent.width
            spacing: 10

            Text {
                width: 165
                text: "VERSION"
                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.foreground
            }

            Text {
                text: root.client.hyprlandVersion

                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.accent
            }
        }

        // =====================================
        // CONFIGURACION
        // =====================================

        Row {
            width: parent.width
            spacing: 10

            Text {
                width: 165
                text: "CONFIG FOUND"
                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.foreground
            }

            Text {
                text: root.client.configFormat.toUpperCase()

                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.accent
            }
        }

        // =====================================
        // ESTADO
        // =====================================

        Row {
            width: parent.width
            spacing: 10

            Text {
                width: 165
                text: "STATUS"
                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.foreground
            }

            Text {
                width: parent.width - 175
                text: root.client.systemStatus

                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                color: root.tokens.accent
                elide: Text.ElideRight
            }
        }

        Rectangle {
            width: parent.width
            height: 2
            color: root.tokens.secondary
        }

        Text {
            text: "READ ONLY / NO CHANGES APPLIED"

            color: root.tokens.foreground
            font.family: root.tokens.fontFamily
            font.pixelSize: 11
        }

        // =====================================
        // BOTONES
        // =====================================

        Row {
            width: parent.width
            spacing: 12

            PixelButton {
                width: (parent.width - 12) / 2
                height: 44

                tokens: root.tokens
                label: "REFRESH"

                onActivated: {
                    root.client.probeSystem()
                }
            }

            PixelButton {
                width: (parent.width - 12) / 2
                height: 44

                tokens: root.tokens
                label: "CLOSE"

                onActivated: {
                    root.closeRequested()
                }
            }
        }
    }
}
