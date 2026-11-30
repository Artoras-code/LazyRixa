
import QtQuick
import LazyRixa

Item {
    id: root

    required property var tokens
    required property var client

    property string notice: ""
    property string selectedPath: ""

    signal closeRequested()
    signal newRiceRequested()

    implicitWidth: 620
    implicitHeight: 500

    onVisibleChanged: {
        if (visible) {
            root.notice = ""
            root.selectedPath = ""
            root.client.unearthRices()
        }
    }

    Connections {
        target: root.client

        function onRiceAwakened(name, path) {
            root.notice = "PROJECT / LOADED: " + name
            root.selectedPath = path
        }
    }

    PixelPanel {
        anchors.fill: parent
        tokens: root.tokens
    }

    MouseArea {
        anchors.fill: parent
    }

    Column {
        anchors.fill: parent
        anchors.margins: 24
        spacing: 10

        AsciiHeader {
            width: parent.width
            height: 28

            tokens: root.tokens
            label: "MY RICES"
            fontSize: 18
        }

        Rectangle {
            width: parent.width
            height: 2
            color: root.tokens.secondary
        }

        Text {
            width: parent.width
            height: 20

            text: "> YOUR SAVED RICE PROJECTS"

            font.family: root.tokens.fontFamily
            font.pixelSize: 13
            color: root.tokens.accent
        }

        Rectangle {
            width: parent.width
            height: 242

            color: root.tokens.background
            border.color: root.tokens.secondary
            border.width: 2

            ListView {
                id: riceList

                anchors.fill: parent
                anchors.margins: 8

                clip: true
                spacing: 8

                model: root.client.rices

                delegate: Rectangle {
                    width: riceList.width
                    height: 64

                    color: root.tokens.surface
                    border.color: root.tokens.secondary
                    border.width: 1

                    Column {
                        anchors.left: parent.left
                        anchors.right: openButton.left
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        anchors.verticalCenter: parent.verticalCenter

                        spacing: 5

                        Text {
                            width: parent.width

                            text: modelData.name

                            color: root.tokens.foreground
                            font.family: root.tokens.fontFamily
                            font.pixelSize: 13
                            elide: Text.ElideRight
                        }

                        Text {
                            width: parent.width

                            text: modelData.id.toUpperCase()
                                + " / HYPRLAND"

                            color: root.tokens.accent
                            font.family: root.tokens.fontFamily
                            font.pixelSize: 10
                            elide: Text.ElideRight
                        }
                    }

                    PixelButton {
                        id: openButton

                        anchors.right: parent.right
                        anchors.rightMargin: 12
                        anchors.verticalCenter: parent.verticalCenter

                        width: 110
                        height: 36

                        tokens: root.tokens
                        label: "OPEN"

                        enabled: !root.client.busy

                        onActivated: {
                            root.notice = ""
                            root.selectedPath = ""
                            root.client.awakenRice(modelData.id)
                        }
                    }
                }
            }

            Text {
                anchors.centerIn: parent

                visible: !root.client.busy &&
                         root.client.rices.length === 0

                text: "NO RICES FOUND"

                color: root.tokens.accent
                font.family: root.tokens.fontFamily
                font.pixelSize: 13
            }
        }

        Text {
            width: parent.width
            height: 32

            text: root.notice.length > 0
                ? root.notice
                : root.client.status

            color: root.tokens.accent
            font.family: root.tokens.fontFamily
            font.pixelSize: 12

            wrapMode: Text.WordWrap
            verticalAlignment: Text.AlignVCenter
        }

        Text {
            width: parent.width
            height: 18

            text: root.selectedPath.length > 0
                ? root.selectedPath
                : "READ ONLY / NO DESKTOP CHANGES"

            color: root.tokens.foreground
            font.family: root.tokens.fontFamily
            font.pixelSize: 11
            elide: Text.ElideMiddle
        }

        Row {
            width: parent.width
            spacing: 10

            PixelButton {
                width: (parent.width - 20) / 3
                height: 44

                tokens: root.tokens
                label: "NEW RICE"

                enabled: !root.client.busy

                onActivated: {
                    root.newRiceRequested()
                }
            }

            PixelButton {
                width: (parent.width - 20) / 3
                height: 44

                tokens: root.tokens
                label: root.client.busy
                    ? "LOADING..."
                    : "REFRESH"

                enabled: !root.client.busy

                onActivated: {
                    root.notice = ""
                    root.selectedPath = ""
                    root.client.unearthRices()
                }
            }

            PixelButton {
                width: (parent.width - 20) / 3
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
