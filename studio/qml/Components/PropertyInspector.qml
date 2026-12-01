
import QtQuick

Item {
    id: root

    required property var tokens

    property bool barVisible: true
    property int barHeight: 36
    property int barRadius: 8
    property real barOpacity: 0.9

    signal propertyEdited(string propertyName, var value)

    component NumberEditor: Column {
        id: editor

        property var tokens
        property string heading: ""
        property real value: 0
        property real minimum: 0
        property real maximum: 100
        property real step: 1
        property int decimals: 0

        signal changeRequested(real nextValue)

        spacing: 8

        Text {
            width: parent.width

            text: editor.heading

            color: editor.tokens.foreground
            font.family: editor.tokens.fontFamily
            font.pixelSize: 11
        }

        Row {
            width: parent.width
            spacing: 6

            Rectangle {
                width: 36
                height: 34

                color: editor.tokens.background
                border.color: editor.tokens.accent
                border.width: 1

                Text {
                    anchors.centerIn: parent

                    text: "-"
                    color: editor.tokens.foreground
                    font.family: editor.tokens.fontFamily
                    font.pixelSize: 18
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor

                    enabled: editor.value > editor.minimum

                    onClicked: {
                        editor.changeRequested(
                            Math.max(
                                editor.minimum,
                                Number(
                                    (editor.value - editor.step).toFixed(4)
                                )
                            )
                        )
                    }
                }
            }

            Rectangle {
                width: Math.max(0, parent.width - 84)
                height: 34

                color: editor.tokens.background
                border.color: editor.tokens.secondary
                border.width: 1

                Text {
                    anchors.centerIn: parent

                    text: editor.value.toFixed(editor.decimals)

                    color: editor.tokens.accent
                    font.family: editor.tokens.fontFamily
                    font.pixelSize: 12
                }
            }

            Rectangle {
                width: 36
                height: 34

                color: editor.tokens.background
                border.color: editor.tokens.accent
                border.width: 1

                Text {
                    anchors.centerIn: parent

                    text: "+"
                    color: editor.tokens.foreground
                    font.family: editor.tokens.fontFamily
                    font.pixelSize: 18
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor

                    enabled: editor.value < editor.maximum

                    onClicked: {
                        editor.changeRequested(
                            Math.min(
                                editor.maximum,
                                Number(
                                    (editor.value + editor.step).toFixed(4)
                                )
                            )
                        )
                    }
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent

        color: root.tokens.surface
        border.color: root.tokens.secondary
        border.width: 2
    }

    Flickable {
        id: inspectorViewport

        anchors.fill: parent
        anchors.margins: 14

        clip: true

        contentWidth: width
        contentHeight: inspectorContent.implicitHeight

        Column {
            id: inspectorContent

            width: inspectorViewport.width
            spacing: 16

            Text {
                width: parent.width

                text: "PROPERTY INSPECTOR"

                color: root.tokens.accent
                font.family: root.tokens.fontFamily
                font.pixelSize: 13
                font.bold: true
                elide: Text.ElideRight
            }

            Rectangle {
                width: parent.width
                height: 2

                color: root.tokens.secondary
            }

            Text {
                width: parent.width

                text: "SELECTED / TOP BAR"

                color: root.tokens.foreground
                font.family: root.tokens.fontFamily
                font.pixelSize: 11
                elide: Text.ElideRight
            }

            Text {
                width: parent.width

                text: "VISIBILITY"

                color: root.tokens.foreground
                font.family: root.tokens.fontFamily
                font.pixelSize: 11
            }

            Rectangle {
                width: parent.width
                height: 36

                color: root.barVisible
                    ? root.tokens.accent
                    : root.tokens.background

                border.color: root.tokens.secondary
                border.width: 1

                Text {
                    anchors.centerIn: parent

                    text: root.barVisible
                        ? "VISIBLE / ON"
                        : "HIDDEN / OFF"

                    color: root.barVisible
                        ? root.tokens.background
                        : root.tokens.foreground

                    font.family: root.tokens.fontFamily
                    font.pixelSize: 11
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor

                    onClicked: {
                        root.propertyEdited(
                            "barVisible",
                            !root.barVisible
                        )
                    }
                }
            }

            Rectangle {
                width: parent.width
                height: 2

                color: root.tokens.secondary
            }

            NumberEditor {
                width: parent.width

                tokens: root.tokens
                heading: "HEIGHT / PX"

                value: root.barHeight
                minimum: 20
                maximum: 80
                step: 2

                onChangeRequested: function(value) {
                    root.propertyEdited(
                        "barHeight",
                        Math.round(value)
                    )
                }
            }

            NumberEditor {
                width: parent.width

                tokens: root.tokens
                heading: "CORNER RADIUS / PX"

                value: root.barRadius
                minimum: 0
                maximum: 30
                step: 2

                onChangeRequested: function(value) {
                    root.propertyEdited(
                        "barRadius",
                        Math.round(value)
                    )
                }
            }

            NumberEditor {
                width: parent.width

                tokens: root.tokens
                heading: "OPACITY"

                value: root.barOpacity
                minimum: 0.2
                maximum: 1.0
                step: 0.05
                decimals: 2

                onChangeRequested: function(value) {
                    root.propertyEdited(
                        "barOpacity",
                        value
                    )
                }
            }

            Rectangle {
                width: parent.width
                height: 2

                color: root.tokens.secondary
            }

            Text {
                width: parent.width

                text: "PREVIEW MODE / LOCAL"

                color: root.tokens.accent
                font.family: root.tokens.fontFamily
                font.pixelSize: 10
                wrapMode: Text.WordWrap
            }

            Text {
                width: parent.width

                text: "Changes are not written to Hyprland."

                color: root.tokens.foreground
                font.family: root.tokens.fontFamily
                font.pixelSize: 10
                wrapMode: Text.WordWrap
            }
        }
    }
}
