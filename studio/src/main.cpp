
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QCoreApplication>
#include <QObject>

#include "CoreClient.h"

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);

    // Cliente IPC nativo.
    CoreClient coreClient;

    QQmlApplicationEngine engine;

    // Exponer CoreClient a QML.
    engine.rootContext()->setContextProperty(
        "coreClient",
        &coreClient
    );

    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() {
            QCoreApplication::exit(-1);
        },
        Qt::QueuedConnection
    );

    engine.loadFromModule("LazyRixa", "Main");

    return app.exec();
}
