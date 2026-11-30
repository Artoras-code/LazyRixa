
import QtQuick
import LazyRixa

Item {
    id: root

    required property var tokens
    required property string riceName
    required property string ricePath

    signal backRequested()

    Rectangle {
        anchors.fill: parent
        color: root.tokens.background
    }

    Rectangle {
        id: workspaceHeader

        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 18

        height: 74

        color: root.tokens.surface
        border.color: root.tokens.secondary
        border.width: 2

        Row {
            anchors.fill: parent
            anchors.margins: 14
            spacing: 16

            PixelButton {
                width: 155
                height: 42

                anchors.verticalCenter: parent.verticalCenter

                tokens: root.tokens
                label: "BACK TO RICES"

                onActivated: root.backRequested()
            }

            Column {
                width: parent.width - 171

                anchors.verticalCenter: parent.verticalCenter
                spacing: 6

                Text {
                    width: parent.width

                    text: "LAZYRIXA / WORKSPACE"

                    color: root.tokens.accent
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 15
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width

                    text: root.riceName.toUpperCase()

                    color: root.tokens.foreground
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }
        }
    }

    Rectangle {
        id: workspaceFooter

        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 18

        height: 36

        color: root.tokens.surface
        border.color: root.tokens.secondary
        border.width: 1

        Row {
            anchors.fill: parent
            anchors.margins: 9
            spacing: 12

            Text {
                width: Math.min(190, parent.width * 0.35)

                text: "PROJECT / OPENED"

                color: root.tokens.accent
                font.family: root.tokens.fontFamily
                font.pixelSize: 10
                elide: Text.ElideRight
            }

            Text {
                width: parent.width - 202

                text: root.ricePath

                color: root.tokens.foreground
                font.family: root.tokens.fontFamily
                font.pixelSize: 10
                elide: Text.ElideMiddle
            }
        }
    }

    Row {
        id: workspaceContent

        anchors.top: workspaceHeader.bottom
        anchors.bottom: workspaceFooter.top
        anchors.left: parent.left
        anchors.right: parent.right

        anchors.topMargin: 12
        anchors.bottomMargin: 12
        anchors.leftMargin: 18
        anchors.rightMargin: 18

        spacing: 12

        Rectangle {
            id: projectExplorer

            width: Math.min(
                246,
                Math.max(190, workspaceContent.width * 0.28)
            )

            height: parent.height

            color: root.tokens.surface
            border.color: root.tokens.secondary
            border.width: 2

            Column {
                anchors.fill: parent
                anchors.margins: 16
                spacing: 14

                Text {
                    width: parent.width

                    text: "PROJECT EXPLORER"

                    color: root.tokens.accent
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }

                Rectangle {
                    width: parent.width
                    height: 2
                    color: root.tokens.secondary
                }

                Text {
                    width: parent.width

                    text: "> " + root.riceName

                    color: root.tokens.foreground
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width

                    text: "   > rice/"

                    color: root.tokens.accent
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 12
                }

                Text {
                    width: parent.width

                    text: "CONTENTS / NOT INDEXED"

                    color: root.tokens.secondary
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 10
                    wrapMode: Text.WordWrap
                }

                Rectangle {
                    width: parent.width
                    height: 2
                    color: root.tokens.secondary
                }

                Text {
                    width: parent.width

                    text: "ADAPTER / HYPRLAND"

                    color: root.tokens.foreground
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Text {
                    width: parent.width

                    text: "MODE / READ ONLY"

                    color: root.tokens.accent
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
        }

        Rectangle {
            id: editorSurface

            width: Math.max(
                0,
                workspaceContent.width
                    - projectExplorer.width
                    - workspaceContent.spacing
            )

            height: parent.height

            color: root.tokens.surface
            border.color: root.tokens.secondary
            border.width: 2

            Column {
                anchors.fill: parent
                anchors.margins: 16
                spacing: 12

                Text {
                    width: parent.width

                    text: "EDITOR / WORKSPACE"

                    color: root.tokens.accent
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }

                Rectangle {
                    width: parent.width
                    height: 2
                    color: root.tokens.secondary
                }

                Rectangle {
                    width: parent.width
                    height: Math.max(
                        0,
                        parent.height - 56
                    )

                    color: root.tokens.background
                    border.color: root.tokens.secondary
                    border.width: 1

                    Column {
                        anchors.centerIn: parent

                        width: Math.max(
                            0,
                            parent.width - 36
                        )

                        spacing: 16

                        Text {
                            width: parent.width

                            text: "RICE WORKSPACE_"

                            horizontalAlignment: Text.AlignHCenter

                            color: root.tokens.foreground
                            font.family: root.tokens.fontFamily
                            font.pixelSize: 19
                            elide: Text.ElideRight
                        }

                        Text {
                            width: parent.width

                            text: "> PROJECT READY"

                            horizontalAlignment: Text.AlignHCenter

                            color: root.tokens.accent
                            font.family: root.tokens.fontFamily
                            font.pixelSize: 12
                        }

                        Text {
                            width: parent.width

                            text: "El editor de archivos se integrara en la siguiente etapa."

                            wrapMode: Text.WordWrap
                            horizontalAlignment: Text.AlignHCenter

                            color: root.tokens.foreground
                            font.family: root.tokens.fontFamily
                            font.pixelSize: 11
                        }
                    }
                }
            }
        }
    }
}
