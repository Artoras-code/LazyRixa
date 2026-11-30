
import QtQuick
import LazyRixa

Item {
    id: root

    required property var tokens
    required property var client
    required property var fileClient

    property bool importMode: false
    property string feedback: ""
    property string createdPath: ""
    property string createdName: ""
    property string createdId: ""
    property string stage: "idle"
    property bool finished: false

    readonly property bool locked:
        root.client.projectBusy ||
        root.fileClient.busy ||
        root.stage === "creating" ||
        root.stage === "inventory" ||
        root.stage === "importing"

    signal closeRequested()
    signal workspaceRequested(string riceId, string riceName, string ricePath)

    implicitWidth: 520
    implicitHeight: 430

    function resetForge() {
        root.feedback = ""
        root.createdPath = ""
        root.createdName = ""
        root.createdId = ""
        root.stage = "idle"
        root.finished = false

        riceNameInput.text = ""
        riceNameInput.forceActiveFocus()
    }

    function forgeNewRice() {
        if (root.locked || root.finished || root.createdId.length > 0)
            return

        const name = riceNameInput.text.trim()

        if (name.length === 0) {
            root.feedback = "Escribe un nombre para tu rice."
            return
        }

        root.stage = "creating"
        root.feedback = "PROJECT / CREATING..."
        root.client.forgeRiceProject(name)
    }

    function beginConfigHarvest() {
        if (root.fileClient.busy || root.createdId.length === 0)
            return

        root.stage = "importing"
        root.feedback = "IMPORT / COPYING CONFIG..."
        root.fileClient.harvestConfig()
    }

    function enterForgedRice() {
        if (root.locked || root.createdId.length === 0)
            return

        root.workspaceRequested(
            root.createdId,
            root.createdName,
            root.createdPath
        )
    }

    function activatePrimaryAction() {
        if (root.locked)
            return

        if (root.importMode && root.createdId.length > 0) {
            root.enterForgedRice()
            return
        }

        if (root.finished) {
            root.closeRequested()
            return
        }

        root.forgeNewRice()
    }

    onVisibleChanged: {
        if (visible)
            root.resetForge()
    }

    Connections {
        target: root.client

        function onRiceForged(name, path) {
            if (!root.visible || root.stage !== "creating")
                return

            root.createdName = name
            root.createdPath = path

            if (!root.importMode) {
                root.finished = true
                root.stage = "done"
                root.feedback = "PROJECT / CREATED: " + name
                return
            }

            const segments = String(path)
                .split("/")
                .filter(function(segment) {
                    return segment.length > 0
                })

            const id = segments.length > 0
                ? segments[segments.length - 1]
                : ""

            if (!/^[a-z0-9][a-z0-9-]*$/.test(id)) {
                root.stage = "failed"
                root.feedback = "ERROR / INVALID PROJECT ID"
                return
            }

            root.createdId = id
            root.stage = "inventory"
            root.feedback = "IMPORT / PREPARING PROJECT..."
            root.fileClient.enterRice(id)
        }

        function onRiceForgeFailed(message) {
            if (!root.visible || root.stage !== "creating")
                return

            root.stage = "idle"
            root.feedback = "ERROR / " + message
        }
    }

    Connections {
        target: root.fileClient

        function onBusyChanged() {
            if (!root.visible ||
                root.stage !== "inventory" ||
                root.fileClient.busy) {
                return
            }

            root.stage = "importing"

            Qt.callLater(function() {
                if (!root.visible || root.stage !== "importing")
                    return

                if (root.fileClient.status.startsWith("ERROR /")) {
                    root.stage = "failed"
                    root.feedback = root.fileClient.status
                    return
                }

                root.beginConfigHarvest()
            })
        }

        function onStatusChanged() {
            if (!root.visible || root.stage !== "importing")
                return

            const current = root.fileClient.status

            if (current.startsWith("ERROR /")) {
                root.stage = "failed"
                root.feedback = current
                return
            }

            if (current.startsWith("IMPORT /") &&
                current.endsWith(" COPIED")) {
                root.stage = "done"
                root.finished = true
                root.feedback = "IMPORT / COMPLETED"
            }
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
            label: root.importMode ? "IMPORT RICE" : "CREATE RICE"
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

            text: root.importMode
                ? "> IMPORT YOUR CURRENT HYPRLAND CONFIG"
                : "> FORGE A NEW RICE PROJECT"

            color: root.tokens.accent
            font.family: root.tokens.fontFamily
            font.pixelSize: 12
            elide: Text.ElideRight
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

                color: root.tokens.secondary
                font.family: root.tokens.fontFamily
                font.pixelSize: 13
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

                enabled: !root.locked &&
                         !root.finished &&
                         root.createdId.length === 0

                Keys.onReturnPressed: root.activatePrimaryAction()

                Keys.onEscapePressed: {
                    if (!root.locked)
                        root.closeRequested()
                }
            }
        }

        Text {
            width: parent.width
            height: 48

            text: root.importMode
                ? "Se creará una copia de hyprland.lua o hyprland.conf dentro del proyecto. Tu configuración activa permanecerá intacta."
                : "El proyecto se guardará en los datos locales de LazyRixa. No modificaremos tu escritorio."

            wrapMode: Text.WordWrap

            color: root.tokens.foreground
            font.family: root.tokens.fontFamily
            font.pixelSize: 11
        }

        Text {
            width: parent.width
            height: 44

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

                label: root.locked
                    ? "WORKING..."
                    : root.importMode && root.createdId.length > 0
                        ? "OPEN WORKSPACE"
                        : root.finished
                            ? "DONE"
                            : root.importMode
                                ? "CREATE & IMPORT"
                                : "CREATE"

                enabled: !root.locked

                onActivated: root.activatePrimaryAction()
            }

            PixelButton {
                width: (parent.width - 12) / 2
                height: 44

                tokens: root.tokens
                label: "CANCEL / CLOSE"

                enabled: !root.locked

                onActivated: root.closeRequested()
            }
        }
    }
}
