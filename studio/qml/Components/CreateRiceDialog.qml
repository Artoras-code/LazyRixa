
import QtQuick
import LazyRixa

Item {
    id: root

    required property var tokens
    required property var client

    property string feedback: ""
    property string createdPath: ""
    property bool finished: false

    signal closeRequested()

    implicitWidth: 520
    implicitHeight: 410

    function launchRiceForge() {
        if (root.client.projectBusy || root.finished)
            return

        const name = riceNameInput.text.trim()

        if (name.length === 0) {
            root.feedback = "Escribe un nombre para tu rice."
            return
        }

        root.feedback = "PROJECT / CREATING..."
        root.createdPath = ""

        root.client.forgeRiceProject(name)
    }

    onVisibleChanged: {
        if (visible) {
            root.feedback = ""
            root.createdPath = ""
            root.finished = false

            riceNameInput.text = ""
            riceNameInput.forceActiveFocus()
        }
    }

    Connections {
        target: root.client

        function onRiceForged(name, path) {
            root.feedback = "PROJECT / CREATED: " + name
            root.createdPath = path
            root.finished = true
        }

        function onRiceForgeFailed(message) {
            root.feedback = "ERROR / " + message
            root.finished = false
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
        spacing: 12

        AsciiHeader {
            width: parent.width
            height: 28

            tokens: root.tokens
            label: "CREATE RICE"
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

            text: "> FORGE A NEW RICE PROJECT"

            font.family: root.tokens.fontFamily
            font.pixelSize: 13
            color: root.tokens.accent
        }

        Rectangle {
            width: parent.width
            height: 44

            color: root.tokens.background
            border.color: riceNameInput.activeFocus
                ? root.tokens.accent
                : root.tokens.secondary
            border.width: 2

            Text {
                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.verticalCenter: parent.verticalCenter

                text: "Nombre del rice..."
                visible: riceNameInput.text.length === 0

                font.family: root.tokens.fontFamily
                font.pixelSize: 13
                color: root.tokens.secondary
            }

            TextInput {
                id: riceNameInput

                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 14

                verticalAlignment: TextInput.AlignVCenter

                color: root.tokens.foreground
                font.family: root.tokens.fontFamily
                font.pixelSize: 14

                maximumLength: 64
                selectByMouse: true
                clip: true
                focus: true

                enabled: !root.client.projectBusy &&
                         !root.finished

                Keys.onReturnPressed: {
                    root.launchRiceForge()
                }

                Keys.onEscapePressed: {
                    if (!root.client.projectBusy)
                        root.closeRequested()
                }
            }
        }

        Text {
            width: parent.width
            height: 36

            text: "El proyecto se guardará en los datos locales de LazyRixa. No modificaremos tu escritorio."

            wrapMode: Text.WordWrap

            color: root.tokens.foreground
            font.family: root.tokens.fontFamily
            font.pixelSize: 11
        }

        Text {
            width: parent.width
            height: 36

            text: root.feedback.length > 0
                ? root.feedback
                : "READY / ENTER PROJECT NAME"

            wrapMode: Text.WordWrap
            verticalAlignment: Text.AlignVCenter

            color: root.finished
                ? root.tokens.foreground
                : root.tokens.accent

            font.family: root.tokens.fontFamily
            font.pixelSize: 12
        }

        Text {
            width: parent.width
            height: 32

            text: root.createdPath.length > 0
                ? root.createdPath
                : "DESTINATION / LAZYRIXA PROJECTS"

            color: root.tokens.secondary
            font.family: root.tokens.fontFamily
            font.pixelSize: 11

            elide: Text.ElideMiddle
        }

        Row {
            width: parent.width
            spacing: 12

            PixelButton {
                width: (parent.width - 12) / 2
                height: 44

                tokens: root.tokens

                label: root.finished
                    ? "DONE"
                    : root.client.projectBusy
                        ? "CREATING..."
                        : "CREATE"

                enabled: !root.client.projectBusy

                onActivated: {
                    if (root.finished)
                        root.closeRequested()
                    else
                        root.launchRiceForge()
                }
            }

            PixelButton {
                width: (parent.width - 12) / 2
                height: 44

                tokens: root.tokens
                label: "CANCEL / CLOSE"

                enabled: !root.client.projectBusy

                onActivated: {
                    root.closeRequested()
                }
            }
        }
    }
}
