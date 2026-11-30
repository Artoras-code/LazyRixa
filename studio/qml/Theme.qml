
import QtQuick

QtObject {
    id: theme

    property string palette: "twilight"

    readonly property string fontFamily: "Departure Mono"

    readonly property color background:
        palette === "twilight" ? "#292831" :
        palette === "curiosities" ? "#46425e" :
        "#212123"

    readonly property color surface:
        palette === "twilight" ? "#333f58" :
        palette === "curiosities" ? "#15788c" :
        "#352b42"

    readonly property color accent:
        palette === "twilight" ? "#ee8695" :
        palette === "curiosities" ? "#00b9be" :
        "#68c2d3"

    readonly property color secondary:
        palette === "twilight" ? "#4a7a96" :
        palette === "curiosities" ? "#ff6973" :
        "#cf8acb"

    readonly property color foreground:
        palette === "twilight" ? "#fbbbad" :
        palette === "curiosities" ? "#ffeccc" :
        "#f2f0e5"
}
