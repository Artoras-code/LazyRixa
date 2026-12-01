
cmake_minimum_required(VERSION 3.21)

project(LazyRixaStudio
    VERSION 0.1.0
    LANGUAGES CXX
)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(
    Qt6 6.5 REQUIRED
    COMPONENTS Quick Network
)

qt_standard_project_setup(REQUIRES 6.5)

qt_add_executable(lazyrixa-studio
    src/main.cpp
    src/CoreClient.cpp
    src/CoreClient.h
    src/RiceVaultClient.cpp
    src/RiceVaultClient.h
    src/RiceFileClient.cpp
    src/RiceFileClient.h
)

set_source_files_properties(
    qml/Main.qml
    PROPERTIES QT_RESOURCE_ALIAS Main.qml
)

set_source_files_properties(
    qml/Theme.qml
    PROPERTIES QT_RESOURCE_ALIAS Theme.qml
)

set_source_files_properties(
    qml/Components/PixelButton.qml
    PROPERTIES QT_RESOURCE_ALIAS PixelButton.qml
)

set_source_files_properties(
    qml/Components/PixelPanel.qml
    PROPERTIES QT_RESOURCE_ALIAS PixelPanel.qml
)

set_source_files_properties(
    qml/Components/AsciiHeader.qml
    PROPERTIES QT_RESOURCE_ALIAS AsciiHeader.qml
)

set_source_files_properties(
    qml/Components/SystemInfo.qml
    PROPERTIES QT_RESOURCE_ALIAS SystemInfo.qml
)

set_source_files_properties(
    qml/Components/CreateRiceDialog.qml
    PROPERTIES QT_RESOURCE_ALIAS CreateRiceDialog.qml
)

set_source_files_properties(
    qml/Components/PreviewCanvas.qml
    PROPERTIES QT_RESOURCE_ALIAS PreviewCanvas.qml
)

set_source_files_properties(
    qml/Components/PropertyInspector.qml
    PROPERTIES QT_RESOURCE_ALIAS PropertyInspector.qml
)

set_source_files_properties(
    qml/Pages/WelcomePage.qml
    PROPERTIES QT_RESOURCE_ALIAS WelcomePage.qml
)

set_source_files_properties(
    qml/Pages/MyRicesPage.qml
    PROPERTIES QT_RESOURCE_ALIAS MyRicesPage.qml
)

set_source_files_properties(
    qml/Pages/RiceWorkspace.qml
    PROPERTIES QT_RESOURCE_ALIAS RiceWorkspace.qml
)

set_source_files_properties(
    qml/Pages/VisualEditor.qml
    PROPERTIES QT_RESOURCE_ALIAS VisualEditor.qml
)

qt_add_qml_module(lazyrixa-studio
    URI LazyRixa
    VERSION 1.0

    QML_FILES
        qml/Main.qml
        qml/Theme.qml
        qml/Components/PixelButton.qml
        qml/Components/PixelPanel.qml
        qml/Components/AsciiHeader.qml
        qml/Components/SystemInfo.qml
        qml/Components/CreateRiceDialog.qml
        qml/Components/PreviewCanvas.qml
        qml/Components/PropertyInspector.qml
        qml/Pages/WelcomePage.qml
        qml/Pages/MyRicesPage.qml
        qml/Pages/RiceWorkspace.qml
        qml/Pages/VisualEditor.qml
)

target_link_libraries(lazyrixa-studio
    PRIVATE
        Qt6::Quick
        Qt6::Network
)
