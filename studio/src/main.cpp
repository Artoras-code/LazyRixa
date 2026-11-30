
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>

#include "CoreClient.h"
#include "RiceVaultClient.h"
#include "RiceFileClient.h"

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);

    CoreClient coreClient;
    RiceVaultClient riceVaultClient;
    RiceFileClient riceFileClient;

    QQmlApplicationEngine engine;

    engine.rootContext()->setContextProperty(
        "coreClient",
        &coreClient
    );

    engine.rootContext()->setContextProperty(
        "riceVaultClient",
        &riceVaultClient
    );

    engine.rootContext()->setContextProperty(
        "riceFileClient",
        &riceFileClient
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
