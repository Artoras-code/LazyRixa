
import QtQuick
import LazyRixa

Item {
    id: root

    required property var tokens
    required property var client
    required property string riceId
    required property string riceName
    required property string ricePath

    property bool dirty: root.client.selectedFile.length > 0
                         && codeText.text !== root.client.content

    property bool visualMode: false

    property bool confirmDiscardVisible: false
    property string pendingAction: ""
    property string pendingFilename: ""

    signal backRequested()
    signal exitRequested()

    function hydrateEditor() {
        const incoming = root.client.selectedFile.length > 0
                       ? root.client.content
                       : ""

        if (codeText.text !== incoming)
            codeText.text = incoming
    }

    function saveDraft() {
        if (root.client.busy || !root.dirty)
            return

        root.client.sealRiceChanges(codeText.text)
    }

    function executeTransition(action, filename) {
        switch (action) {
        case "back":
            root.backRequested()
            break

        case "exit":
            root.exitRequested()
            break

        case "read":
            root.client.unfoldFile(filename)
            break

        case "refresh":
            root.client.refreshShelf()
            break

        case "import":
            root.client.harvestConfig()
            break
        }
    }

    function proposeTransition(action, filename) {
        if (root.client.busy)
            return

        if (root.dirty) {
            root.pendingAction = action
            root.pendingFilename = filename || ""
            root.confirmDiscardVisible = true
            return
        }

        root.executeTransition(action, filename || "")
    }

    function confirmDiscard() {
        const action = root.pendingAction
        const filename = root.pendingFilename

        root.confirmDiscardVisible = false
        root.pendingAction = ""
        root.pendingFilename = ""

        root.hydrateEditor()
        root.executeTransition(action, filename)
    }

    function requestAppExit() {
        root.proposeTransition("exit", "")
    }

    onVisibleChanged: {
        if (visible && riceId.length > 0)
            root.client.enterRice(riceId)
    }

    Connections {
        target: root.client

        function onContentChanged() {
            root.hydrateEditor()
        }

        function onSelectedFileChanged() {
            root.hydrateEditor()
        }
    }

    Shortcut {
        sequences: ["Ctrl+S"]

        enabled: root.visible
                 && root.dirty
                 && !root.visualMode
                 && !root.client.busy
                 && !root.confirmDiscardVisible

        onActivated: root.saveDraft()
    }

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

                enabled: !root.client.busy

                onActivated: {
                    root.proposeTransition("back", "")
                }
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

                text: root.dirty
                    ? "FILE / MODIFIED"
                    : root.client.status

                color: root.tokens.accent
                font.family: root.tokens.fontFamily
                font.pixelSize: 10
                elide: Text.ElideRight
            }

            Text {
                width: Math.max(0, parent.width - 202)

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

            Flickable {
                id: explorerViewport

                anchors.fill: parent
                anchors.margins: 14

                clip: true
                contentWidth: width
                contentHeight: explorerItems.implicitHeight

                Column {
                    id: explorerItems

                    width: explorerViewport.width
                    spacing: 12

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

                    Repeater {
                        model: root.client.files

                        delegate: PixelButton {
                            width: explorerItems.width
                            height: 36

                            tokens: root.tokens
                            label: modelData.name

                            enabled: !root.client.busy

                            onActivated: {
                                root.proposeTransition(
                                    "read",
                                    modelData.name
                                )
                            }
                        }
                    }

                    Text {
                        width: parent.width

                        visible: root.client.files.length === 0

                        text: root.client.busy
                            ? "SCANNING / PLEASE WAIT"
                            : "NO RICE FILES FOUND"

                        color: root.tokens.secondary
                        font.family: root.tokens.fontFamily
                        font.pixelSize: 11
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
                    }

                    Text {
                        width: parent.width

                        text: root.dirty
                            ? "EDITOR / MODIFIED"
                            : "EDITOR / READY"

                        color: root.tokens.accent
                        font.family: root.tokens.fontFamily
                        font.pixelSize: 11
                    }

                    PixelButton {
                        width: parent.width
                        height: 42

                        tokens: root.tokens
                        label: "IMPORT CONFIG"

                        enabled: !root.client.busy

                        onActivated: {
                            root.proposeTransition("import", "")
                        }
                    }

                    PixelButton {
                        width: parent.width
                        height: 42

                        tokens: root.tokens
                        label: "REFRESH FILES"

                        enabled: !root.client.busy

                        onActivated: {
                            root.proposeTransition("refresh", "")
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 2
                        color: root.tokens.secondary
                    }

                    PixelButton {
                        width: parent.width
                        height: 42

                        tokens: root.tokens
                        label: "EXPORT RICE"

                        enabled: !root.client.busy
                                 && !root.dirty
                                 && root.client.files.length > 0

                        onActivated: {
                            root.client.shipRiceSnapshot()
                        }
                    }

                    Text {
                        width: parent.width

                        text: root.dirty
                            ? "SAVE CHANGES BEFORE EXPORT"
                            : "EXPORT / SAVED SNAPSHOT"

                        color: root.dirty
                            ? root.tokens.accent
                            : root.tokens.foreground

                        font.family: root.tokens.fontFamily
                        font.pixelSize: 10
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        width: parent.width

                        visible: root.client.exportPath.length > 0

                        text: "LAST EXPORT:\n"
                              + root.client.exportPath

                        color: root.tokens.foreground
                        font.family: root.tokens.fontFamily
                        font.pixelSize: 10
                        wrapMode: Text.WrapAnywhere
                    }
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
                anchors.margins: 14
                spacing: 10

                Text {
                    width: parent.width
                    height: 20

                    text: root.client.selectedFile.length > 0
                        ? "EDITOR / " + root.client.selectedFile
                        : "EDITOR / NO FILE SELECTED"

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

                Row {
                    width: parent.width
                    height: 36
                    spacing: 10

                    PixelButton {
                        width: Math.min(116, (parent.width - 10) / 2)
                        height: 36

                        tokens: root.tokens
                        label: root.visualMode ? "CODE" : "> CODE"

                        onActivated: {
                            root.visualMode = false
                        }
                    }

                    PixelButton {
                        width: Math.min(116, (parent.width - 10) / 2)
                        height: 36

                        tokens: root.tokens
                        label: root.visualMode ? "> VISUAL" : "VISUAL"

                        onActivated: {
                            root.visualMode = true
                        }
                    }

                    Text {
                        width: Math.max(0, parent.width - 242)
                        height: parent.height

                        verticalAlignment: Text.AlignVCenter

                        text: root.visualMode
                            ? "ISOLATED PREVIEW"
                            : "SOURCE EDITOR"

                        color: root.tokens.accent
                        font.family: root.tokens.fontFamily
                        font.pixelSize: 10
                        elide: Text.ElideRight
                    }
                }

                Row {
                    width: parent.width
                    height: 40
                    spacing: 10

                    PixelButton {
                        width: Math.min(172, parent.width * 0.45)
                        height: 36

                        tokens: root.tokens

                        label: root.client.busy
                            ? "WORKING..."
                            : "SAVE CHANGES"

                        enabled: root.dirty
                                 && !root.client.busy
                                 && !root.visualMode

                        onActivated: {
                            root.saveDraft()
                        }
                    }

                    Text {
                        width: Math.max(0, parent.width - 182)
                        height: parent.height

                        verticalAlignment: Text.AlignVCenter

                        text: root.visualMode
                            ? "VISUAL DEMO / NOT SAVED"
                            : root.dirty
                                ? "MODIFIED / UNSAVED"
                                : "NO PENDING CHANGES"

                        color: root.dirty
                            ? root.tokens.accent
                            : root.tokens.foreground

                        font.family: root.tokens.fontFamily
                        font.pixelSize: 10
                        elide: Text.ElideRight
                    }
                }

                Text {
                    width: parent.width
                    height: 18

                    text: root.client.status

                    color: root.tokens.foreground
                    font.family: root.tokens.fontFamily
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }

                VisualEditor {
                    id: visualEditor

                    width: parent.width
                    height: Math.max(0, parent.height - 166)

                    visible: root.visualMode
                    tokens: root.tokens
                }

                Rectangle {
                    id: codeSurface

                    visible: !root.visualMode
                    width: parent.width
                    height: Math.max(0, parent.height - 166)

                    color: root.tokens.background
                    border.color: root.tokens.secondary
                    border.width: 1

                    Flickable {
                        id: codeViewport

                        anchors.fill: parent
                        clip: true

                        contentWidth: Math.max(
                            width,
                            codeText.paintedWidth + 28
                        )

                        contentHeight: Math.max(
                            height,
                            codeText.paintedHeight + 28
                        )

                        TextEdit {
                            id: codeText

                            x: 12
                            y: 12

                            width: Math.max(
                                0,
                                codeViewport.width - 24
                            )

                            height: Math.max(
                                0,
                                codeViewport.contentHeight - 24
                            )

                            textFormat: TextEdit.PlainText
                            wrapMode: TextEdit.NoWrap

                            readOnly: root.client.busy
                                      || root.client.selectedFile.length === 0
                                      || root.confirmDiscardVisible

                            color: root.tokens.foreground
                            selectionColor: root.tokens.secondary
                            selectedTextColor: root.tokens.foreground

                            font.family: root.tokens.fontFamily
                            font.pixelSize: 12

                            onCursorRectangleChanged: {
                                const cursor = cursorRectangle

                                const right = x + cursor.x
                                              + cursor.width

                                const bottom = y + cursor.y
                                               + cursor.height

                                if (right > codeViewport.contentX
                                            + codeViewport.width) {
                                    codeViewport.contentX =
                                        right - codeViewport.width
                                } else if (x + cursor.x
                                           < codeViewport.contentX) {
                                    codeViewport.contentX = x + cursor.x
                                }

                                if (bottom > codeViewport.contentY
                                             + codeViewport.height) {
                                    codeViewport.contentY =
                                        bottom - codeViewport.height
                                } else if (y + cursor.y
                                           < codeViewport.contentY) {
                                    codeViewport.contentY = y + cursor.y
                                }
                            }
                        }
                    }

                    Text {
                        anchors.centerIn: parent

                        width: Math.max(0, parent.width - 36)

                        visible: root.client.selectedFile.length === 0

                        text: root.client.busy
                            ? "LOADING PROJECT FILES..."
                            : "NO FILE SELECTED\nIMPORT A CONFIG TO BEGIN"

                        horizontalAlignment: Text.AlignHCenter

                        color: root.tokens.accent
                        font.family: root.tokens.fontFamily
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }

    Item {
        anchors.fill: parent
        visible: root.confirmDiscardVisible
        z: 100

        Rectangle {
            anchors.fill: parent
            color: "#B3292831"

            MouseArea {
                anchors.fill: parent
            }
        }

        PixelPanel {
            id: discardPanel

            anchors.centerIn: parent

            width: Math.min(480, parent.width - 48)
            height: 220

            tokens: root.tokens
        }

        Column {
            anchors.centerIn: discardPanel

            width: discardPanel.width - 40
            spacing: 20

            Text {
                width: parent.width
                text: "UNSAVED CHANGES"

                color: root.tokens.accent
                font.family: root.tokens.fontFamily
                font.pixelSize: 18
            }

            Text {
                width: parent.width

                text: "Hay cambios sin guardar. Si continuas, se descartaran."

                color: root.tokens.foreground
                font.family: root.tokens.fontFamily
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Row {
                width: parent.width
                spacing: 10

                PixelButton {
                    width: (parent.width - 10) / 2
                    height: 42

                    tokens: root.tokens
                    label: "KEEP EDITING"

                    onActivated: {
                        root.confirmDiscardVisible = false
                        root.pendingAction = ""
                        root.pendingFilename = ""
                    }
                }

                PixelButton {
                    width: (parent.width - 10) / 2
                    height: 42

                    tokens: root.tokens
                    label: "DISCARD"

                    onActivated: {
                        root.confirmDiscard()
                    }
                }
            }
        }
    }
}
