
import QtQuick

Rectangle {
    id: root

    required property var tokens

    property bool barVisible: true
    property int barHeight: 36
    property int barRadius: 8
    property real barOpacity: 0.9

    color: root.tokens.background
    border.color: root.tokens.secondary
    border.width: 2
    clip: true

    Rectangle {
        anchors.fill: parent
        anchors.margins: 12

        color: Qt.darker(root.tokens.background, 1.15)
        radius: 4
    }

    Text {
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottomMargin: 18

        text: "LAZYRIXA / ISOLATED PREVIEW"
        color: root.tokens.secondary
        font.family: root.tokens.fontFamily
        font.pixelSize: 10
    }

    Rectangle {
        id: topBar

        visible: root.barVisible

        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 24

        height: root.barHeight
        radius: root.barRadius
        opacity: root.barOpacity

        color: root.tokens.surface
        border.color: root.tokens.secondary
        border.width: 1

        Row {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 12

            spacing: 12

            Repeater {
                model: ["1", "2", "3", "4"]

                Text {
                    required property string modelData

                    text: modelData
                    color: root.tokens.foreground
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 12
                }
            }
        }

        Text {
            anchors.centerIn: parent

            text: "LAZYRIXA"
            color: root.tokens.accent
            font.family: root.tokens.fontFamily
            font.pixelSize: 11
        }

        Text {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.rightMargin: 12

            text: "12:00"
            color: root.tokens.foreground
            font.family: root.tokens.fontFamily
            font.pixelSize: 11
        }
    }

    Rectangle {
        id: demoWindow

        anchors.centerIn: parent

        width: Math.max(0, Math.min(parent.width - 64, 340))
        height: Math.max(0, Math.min(parent.height - 120, 190))

        radius: 6

        color: root.tokens.surface
        border.color: root.tokens.accent
        border.width: 2

        Rectangle {
            id: windowHeader

            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right

            height: 30

            color: root.tokens.secondary
            radius: 4

            Text {
                anchors.centerIn: parent

                text: "LAZYRIXA TERMINAL"
                color: root.tokens.background
                font.family: root.tokens.fontFamily
                font.pixelSize: 11
            }
        }

        Text {
            anchors.top: windowHeader.bottom
            anchors.left: parent.left
            anchors.margins: 14

            text: "> Welcome to LazyRixa"
            color: root.tokens.foreground
            font.family: root.tokens.fontFamily
            font.pixelSize: 12
        }
    }
}
