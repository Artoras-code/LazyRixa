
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

    title: window.workspaceVisible
        ? "LazyRixa Studio - " + window.workspaceRiceName
        : "LazyRixa Studio v0.1.0"

    Theme {
        id: theme
    }

    color: theme.background

    property string statusMessage: "SYSTEM READY"

    property bool systemInfoVisible: false
    property bool createRiceVisible: false
    property bool createRiceImportMode: false
    property bool myRicesVisible: false
    property bool workspaceVisible: false

    property string workspaceRiceId: ""
    property string workspaceRiceName: ""
    property string workspaceRicePath: ""

    function resolveRiceId(path) {
        const projects = riceVaultClient.rices

        for (let i = 0; i < projects.length; i++) {
            if (projects[i].path === path)
                return projects[i].id
        }

        return ""
    }

    function revealWorkspace(riceId, riceName, ricePath) {
        if (riceId.length === 0 || ricePath.length === 0) {
            window.statusMessage = "ERROR / INVALID PROJECT"
            return
        }

        window.workspaceRiceId = riceId
        window.workspaceRiceName = riceName
        window.workspaceRicePath = ricePath

        window.statusMessage =
            "RICE / " + riceName.toUpperCase() + " / LOADED"

        window.createRiceVisible = false
        window.myRicesVisible = false
        window.workspaceVisible = true
    }

    onClosing: function(close) {
        if (!window.workspaceVisible)
            return

        if (riceFileClient.busy) {
            close.accepted = false
            return
        }

        if (workspace.dirty) {
            close.accepted = false
            workspace.requestAppExit()
        }
    }

    WelcomePage {
        anchors.fill: parent

        visible: !window.workspaceVisible

        tokens: theme
        statusMessage: window.statusMessage

        onActionSelected: function(action) {
            const selectedAction =
                String(action).toUpperCase()

            if (selectedAction.includes("CREATE")) {
                window.createRiceImportMode = false
                window.createRiceVisible = true
                return
            }

            if (selectedAction.includes("IMPORT")) {
                window.createRiceImportMode = true
                window.createRiceVisible = true
                return
            }

            window.statusMessage =
                action + " / NOT IMPLEMENTED YET"
        }

        onThemeSelected: function(key, label) {
            theme.palette = key
            window.statusMessage = "THEME / " + label
        }
    }

    Connections {
        target: coreClient

        function onRiceForged(name, path) {
            window.statusMessage =
                "RICE / " + name.toUpperCase() + " / CREATED"
        }
    }

    Connections {
        target: riceVaultClient

        function onRiceAwakened(name, path) {
            const projectId = window.resolveRiceId(path)

            if (projectId.length === 0) {
                window.statusMessage =
                    "ERROR / PROJECT ID NOT FOUND"
                return
            }

            window.revealWorkspace(projectId, name, path)
        }
    }

    Column {
        width: 300

        visible: !window.workspaceVisible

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

        Item {
            width: parent.width
            height: 42

            PixelButton {
                anchors.right: parent.right

                width: 180
                height: 38

                tokens: theme
                label: "MY RICES"

                onActivated: {
                    window.myRicesVisible = true
                }
            }
        }
    }

    Item {
        anchors.fill: parent

        visible: window.systemInfoVisible
        z: 20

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

    Item {
        anchors.fill: parent

        visible: window.createRiceVisible
        z: 30

        Rectangle {
            anchors.fill: parent
            color: "#B3292831"

            MouseArea {
                anchors.fill: parent

                onClicked: {
                    if (!createRiceDialog.locked)
                        window.createRiceVisible = false
                }
            }
        }

        CreateRiceDialog {
            id: createRiceDialog

            anchors.centerIn: parent

            width: Math.min(520, parent.width - 48)
            height: 430

            tokens: theme
            client: coreClient
            fileClient: riceFileClient
            importMode: window.createRiceImportMode

            onCloseRequested: {
                window.createRiceVisible = false
            }

            onWorkspaceRequested: function(riceId, riceName, ricePath) {
                window.revealWorkspace(
                    riceId,
                    riceName,
                    ricePath
                )
            }
        }
    }

    Item {
        anchors.fill: parent

        visible: window.myRicesVisible
        z: 40

        Rectangle {
            anchors.fill: parent
            color: "#B3292831"

            MouseArea {
                anchors.fill: parent

                onClicked: {
                    window.myRicesVisible = false
                }
            }
        }

        MyRicesPage {
            anchors.centerIn: parent

            width: Math.min(620, parent.width - 48)
            height: 500

            tokens: theme
            client: riceVaultClient

            onCloseRequested: {
                window.myRicesVisible = false
            }

            onNewRiceRequested: {
                window.myRicesVisible = false
                window.createRiceImportMode = false
                window.createRiceVisible = true
            }
        }
    }

    RiceWorkspace {
        id: workspace

        anchors.fill: parent

        visible: window.workspaceVisible
        z: 50

        tokens: theme
        client: riceFileClient

        riceId: window.workspaceRiceId
        riceName: window.workspaceRiceName
        ricePath: window.workspaceRicePath

        onBackRequested: {
            window.workspaceVisible = false
            window.myRicesVisible = true
        }

        onExitRequested: {
            Qt.quit()
        }
    }

    Component.onCompleted: {
        coreClient.connectToCore()
    }
}
