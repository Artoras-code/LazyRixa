
import QtQuick
import LazyRixa

Item {
    id: root

    // ==========================================
    // PROPIEDADES
    // ==========================================

    required property var tokens

    property string statusMessage: "SYSTEM READY"

    // Señales que recibirá Main.qml
    signal actionSelected(string action)
    signal themeSelected(string key, string label)

    // ==========================================
    // ESTRUCTURA PRINCIPAL
    // ==========================================

    Column {
        id: layout

        anchors.fill: parent
        anchors.margins: 24
        spacing: 16

        // ENCABEZADO
        AsciiHeader {
            id: header

            width: layout.width
            height: 25

            tokens: root.tokens
            label: "LAZYRIXA / STUDIO"
            fontSize: 18
        }

        // PANEL CENTRAL
        PixelPanel {
            id: mainPanel

            width: layout.width
            height: Math.max(
                0,
                layout.height
                    - header.height
                    - footer.height
                    - layout.spacing * 2
            )

            tokens: root.tokens

            Column {
                width: Math.min(620, parent.width - 48)

                anchors.centerIn: parent
                spacing: 20

                // LOGOTIPO
                Text {
                    width: parent.width

                    text: "LAZYRIXA_"

                    horizontalAlignment: Text.AlignHCenter

                    color: root.tokens.foreground

                    font.family: root.tokens.fontFamily
                    font.pixelSize: 42
                }

                // ESLOGAN
                Text {
                    width: parent.width

                    text: "Your desktop. Your rules."

                    horizontalAlignment: Text.AlignHCenter

                    color: root.tokens.accent

                    font.family: root.tokens.fontFamily
                    font.pixelSize: 18
                }

                // MENSAJE DE BIENVENIDA
                Text {
                    width: parent.width

                    text: "> SELECT YOUR NEXT ACTION"

                    horizontalAlignment: Text.AlignHCenter

                    color: root.tokens.foreground

                    font.family: root.tokens.fontFamily
                    font.pixelSize: 13
                }

                // ==================================
                // BOTONES PRINCIPALES
                // ==================================

                Item {
                    width: parent.width
                    height: 46

                    Row {
                        anchors.centerIn: parent
                        spacing: 12

                        Repeater {
                            model: [
                                "CREATE RICE",
                                "IMPORT RICE"
                            ]

                            delegate: PixelButton {
                                required property var modelData

                                tokens: root.tokens
                                label: modelData

                                onActivated: {
                                    root.actionSelected(modelData)
                                }
                            }
                        }
                    }
                }

                // ==================================
                // SELECTOR DE TEMAS
                // ==================================

                AsciiHeader {
                    width: parent.width
                    height: 24

                    tokens: root.tokens
                    label: "SELECT THEME"

                    centered: true
                    fontSize: 14
                    textColor: root.tokens.foreground
                }

                Item {
                    width: parent.width
                    height: 42

                    Row {
                        anchors.centerIn: parent
                        spacing: 10

                        Repeater {
                            model: [
                                {
                                    key: "twilight",
                                    label: "TWILIGHT 5"
                                },
                                {
                                    key: "curiosities",
                                    label: "CURIOSITIES"
                                },
                                {
                                    key: "cc29",
                                    label: "CC-29"
                                }
                            ]

                            delegate: Rectangle {
                                id: themeButton

                                required property var modelData

                                property bool selected:
                                    root.tokens.palette
                                        === modelData.key

                                width: 165
                                height: 40

                                radius: 0

                                color: selected
                                    ? root.tokens.accent
                                    : root.tokens.background

                                border.color: root.tokens.secondary
                                border.width: 2

                                Text {
                                    anchors.centerIn: parent

                                    text: themeButton.modelData.label

                                    color: themeButton.selected
                                        ? root.tokens.background
                                        : root.tokens.foreground

                                    font.family: root.tokens.fontFamily
                                    font.pixelSize: 13
                                }

                                MouseArea {
                                    anchors.fill: parent

                                    cursorShape:
                                        Qt.PointingHandCursor

                                    onClicked: {
                                        root.themeSelected(
                                            themeButton.modelData.key,
                                            themeButton.modelData.label
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // ======================================
        // BARRA DE ESTADO INFERIOR
        // ======================================

        Text {
            id: footer

            height: 20

            text: "└─ " + root.statusMessage + " _"

            color: root.tokens.accent

            font.family: root.tokens.fontFamily
            font.pixelSize: 13
        }
    }
}
