
import QtQuick
import LazyRixa

Item {
    id: root

    required property var tokens

    property bool barVisible: true
    property int barHeight: 36
    property int barRadius: 8
    property real barOpacity: 0.9

    function resetProperties() {
        root.barVisible = true
        root.barHeight = 36
        root.barRadius = 8
        root.barOpacity = 0.9
    }

    Row {
        id: editorLayout

        anchors.fill: parent
        spacing: 12

        PreviewCanvas {
            id: preview

            width: Math.max(
                0,
                editorLayout.width
                    - inspector.width
                    - editorLayout.spacing
            )

            height: editorLayout.height

            tokens: root.tokens

            barVisible: root.barVisible
            barHeight: root.barHeight
            barRadius: root.barRadius
            barOpacity: root.barOpacity
        }

        PropertyInspector {
            id: inspector

            width: Math.min(
                260,
                Math.max(190, editorLayout.width * 0.28)
            )

            height: editorLayout.height

            tokens: root.tokens

            barVisible: root.barVisible
            barHeight: root.barHeight
            barRadius: root.barRadius
            barOpacity: root.barOpacity

            onPropertyEdited: function(propertyName, value) {
                switch (propertyName) {
                case "barVisible":
                    root.barVisible = Boolean(value)
                    break

                case "barHeight":
                    root.barHeight = Math.max(
                        20,
                        Math.min(80, Math.round(value))
                    )
                    break

                case "barRadius":
                    root.barRadius = Math.max(
                        0,
                        Math.min(30, Math.round(value))
                    )
                    break

                case "barOpacity":
                    root.barOpacity = Math.max(
                        0.2,
                        Math.min(1.0, Number(value))
                    )
                    break
                }
            }
        }
    }
}
