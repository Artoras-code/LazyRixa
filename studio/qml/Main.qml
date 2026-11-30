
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

    title: "LazyRixa Studio v0.1.0"

    // ==========================================
    // SISTEMA DE TEMAS
    // ==========================================

    Theme {
        id: theme
    }

    color: theme.background

    // ==========================================
    // ESTADO GENERAL
    // ==========================================

    property string statusMessage: "SYSTEM READY"

    // ==========================================
    // PANTALLA DE BIENVENIDA
    // ==========================================

    WelcomePage {
        anchors.fill: parent

        tokens: theme

        statusMessage: window.statusMessage

        // Acciones principales
        onActionSelected: function(action) {
            window.statusMessage =
                action + " / NOT IMPLEMENTED YET"
        }

        // Cambiar paleta
        onThemeSelected: function(key, label) {
            theme.palette = key

            window.statusMessage =
                "THEME / " + label
        }
    }
}
