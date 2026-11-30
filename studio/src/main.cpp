
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>

#include "CoreClient.h"
#include "RiceVaultClient.h"

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);

    CoreClient coreClient;
    RiceVaultClient riceVaultClient;

    QQmlApplicationEngine engine;

    engine.rootContext()->setContextProperty(
        "coreClient",
        &coreClient
    );

    engine.rootContext()->setContextProperty(
        "riceVaultClient",
        &riceVaultClient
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
