
import QtQuick

Rectangle {
    id: root
    required property var tokens

    // Tamaño 
    implicitWidth: 400
    implicitHeight: 300

    // Estilo Pixel Art
    radius: 0

    color: tokens.surface

    border.width: 2
    border.color: tokens.secondary
}
