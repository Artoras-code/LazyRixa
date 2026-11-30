
#include "CoreClient.h"

#include <QJsonDocument>
#include <QJsonParseError>
#include <QtGlobal>

namespace {
constexpr quint32 MaxMessageSize = 1024 * 1024;
constexpr int TimeoutMs = 5000;
}

CoreClient::CoreClient(QObject *parent)
    : QObject(parent)
{
    m_timeout.setSingleShot(true);
    m_timeout.setInterval(TimeoutMs);

    connect(&m_timeout, &QTimer::timeout,
            this, [this]() {
        if (m_waiting)
            fail("TIMEOUT");
    });

    connect(&m_socket, &QLocalSocket::connected,
            this, &CoreClient::sendRequest);

    connect(&m_socket, &QLocalSocket::readyRead,
            this, &CoreClient::readIncoming);

    connect(&m_socket, &QLocalSocket::disconnected,
            this, [this]() {
        if (!m_waiting)
            return;

        if (m_socket.bytesAvailable() > 0)
            readIncoming();

        if (m_waiting)
            fail("CONNECTION CLOSED");
    });

    connect(&m_socket, &QLocalSocket::errorOccurred,
            this, [this](QLocalSocket::LocalSocketError) {
        if (m_waiting)
            fail(m_socket.errorString());
    });
}

void CoreClient::setStatus(const QString &value)
{
    if (m_status == value)
        return;

    m_status = value;
    emit statusChanged();
}

void CoreClient::setVersion(const QString &value)
{
    if (m_version == value)
        return;

    m_version = value;
    emit versionChanged();
}

void CoreClient::setReady(bool value)
{
    if (m_ready == value)
        return;

    m_ready = value;
    emit readyChanged();
}

void CoreClient::setSystemStatus(const QString &value)
{
    if (m_systemStatus == value)
        return;

    m_systemStatus = value;
    emit systemInfoChanged();
}

void CoreClient::setProjectBusy(bool value)
{
    if (m_projectBusy == value)
        return;

    m_projectBusy = value;
    emit projectBusyChanged();
}

void CoreClient::connectToCore()
{
    if (m_waiting)
        return;

    setReady(false);
    setVersion("");
    setStatus("CORE / CONNECTING");

    m_hyprlandVersion = "—";
    m_configFormat = "unknown";
    m_hyprlandActive = false;

    setSystemStatus("SYSTEM / NOT CHECKED");
    emit systemInfoChanged();

    startOperation(Operation::Hello);
}

void CoreClient::probeSystem()
{
    if (!m_ready) {
        setSystemStatus("SYSTEM / CORE OFFLINE");
        return;
    }

    if (m_waiting) {
        setSystemStatus("SYSTEM / BUSY");
        return;
    }

    setSystemStatus("SYSTEM / DETECTING");
    startOperation(Operation::Probe);
}

void CoreClient::forgeRiceProject(const QString &name)
{
    const QString cleanName = name.trimmed();

    if (!m_ready) {
        emit riceForgeFailed(
            "LazyRixa Core no está disponible."
        );
        return;
    }

    if (m_waiting) {
        emit riceForgeFailed(
            "Core está atendiendo otra solicitud."
        );
        return;
    }

    if (cleanName.isEmpty()) {
        emit riceForgeFailed(
            "Debes escribir un nombre para el rice."
        );
        return;
    }

    m_projectName = cleanName;
    setProjectBusy(true);

    startOperation(Operation::CreateProject);
}

void CoreClient::startOperation(Operation operation)
{
    m_waiting = false;
    m_timeout.stop();
    m_socket.abort();

    m_buffer.clear();
    m_expectedSize = 0;
    m_operation = operation;

    const QString runtime =
        qEnvironmentVariable("XDG_RUNTIME_DIR");

    if (runtime.isEmpty()) {
        fail("RUNTIME DIR MISSING");
        return;
    }

    const QString path =
        runtime + "/lazyrixa/core.sock";

    m_waiting = true;
    m_timeout.start();

    m_socket.connectToServer(path);
}

void CoreClient::sendRequest()
{
    if (!m_waiting)
        return;

    QString method;
    QString id;
    QJsonObject params;

    switch (m_operation) {
    case Operation::Hello:
        method = "core.hello";
        id = "studio-hello-001";
        break;

    case Operation::Probe:
        method = "system.probe";
        id = "studio-probe-001";
        params.insert("adapter", "hyprland");
        break;

    case Operation::CreateProject:
        method = "project.create";
        id = "studio-project-001";
        params.insert("name", m_projectName);
        break;

    case Operation::None:
        return;
    }

    const QJsonObject request{
        {"type", "request"},
        {"protocol", 1},
        {"id", id},
        {"method", method},
        {"params", params}
    };

    const QByteArray payload =
        QJsonDocument(request)
            .toJson(QJsonDocument::Compact);

    if (payload.isEmpty() ||
        payload.size() > MaxMessageSize) {
        fail("INVALID REQUEST SIZE");
        return;
    }

    const quint32 size =
        static_cast<quint32>(payload.size());

    QByteArray frame;
    frame.reserve(4 + payload.size());

    frame.append(char((size >> 24) & 0xFF));
    frame.append(char((size >> 16) & 0xFF));
    frame.append(char((size >> 8) & 0xFF));
    frame.append(char(size & 0xFF));
    frame.append(payload);

    if (m_socket.write(frame) != frame.size()) {
        fail("WRITE FAILED");
        return;
    }

    if (m_operation == Operation::Hello)
        setStatus("CORE / WAITING FOR HELLO");
}

void CoreClient::readIncoming()
{
    if (!m_waiting)
        return;

    m_buffer.append(m_socket.readAll());

    if (m_buffer.size() > MaxMessageSize + 4) {
        fail("RESPONSE TOO LARGE");
        return;
    }

    if (m_expectedSize == 0) {
        if (m_buffer.size() < 4)
            return;

        const auto *bytes =
            reinterpret_cast<const unsigned char *>(
                m_buffer.constData()
            );

        m_expectedSize =
            (quint32(bytes[0]) << 24) |
            (quint32(bytes[1]) << 16) |
            (quint32(bytes[2]) << 8) |
            quint32(bytes[3]);

        m_buffer.remove(0, 4);

        if (m_expectedSize == 0 ||
            m_expectedSize > MaxMessageSize) {
            fail("INVALID FRAME SIZE");
            return;
        }
    }

    if (m_buffer.size() <
        static_cast<qsizetype>(m_expectedSize)) {
        return;
    }

    const QByteArray payload =
        m_buffer.left(m_expectedSize);

    QJsonParseError parseError;

    const QJsonDocument document =
        QJsonDocument::fromJson(
            payload,
            &parseError
        );

    if (parseError.error != QJsonParseError::NoError ||
        !document.isObject()) {
        fail("INVALID JSON");
        return;
    }

    processResponse(document.object());
}

void CoreClient::completeExchange()
{
    m_waiting = false;
    m_timeout.stop();
    m_operation = Operation::None;

    m_socket.disconnectFromServer();
}

void CoreClient::processResponse(
    const QJsonObject &response)
{
    QString expectedId;

    switch (m_operation) {
    case Operation::Hello:
        expectedId = "studio-hello-001";
        break;

    case Operation::Probe:
        expectedId = "studio-probe-001";
        break;

    case Operation::CreateProject:
        expectedId = "studio-project-001";
        break;

    case Operation::None:
        return;
    }

    if (response.value("type").toString() != "response" ||
        response.value("protocol").toInt(-1) != 1 ||
        response.value("id").toString() != expectedId) {
        fail("INVALID RESPONSE HEADER");
        return;
    }

    if (response.contains("error")) {
        const QJsonObject error =
            response.value("error").toObject();

        const QString code =
            error.value("code").toString();

        const QString message =
            error.value("message").toString();

        if (m_operation == Operation::CreateProject) {
            fail(message.isEmpty() ? code : message);
        } else {
            fail("IPC ERROR / " + code);
        }

        return;
    }

    if (!response.value("result").isObject()) {
        fail("INVALID RESULT");
        return;
    }

    const QJsonObject result =
        response.value("result").toObject();

    if (m_operation == Operation::Hello) {
        const QString version =
            result.value("version").toString();

        if (result.value("name").toString()
                != "LazyRixa Core" ||
            result.value("protocol").toInt(-1) != 1 ||
            version.isEmpty()) {
            fail("INVALID HELLO RESULT");
            return;
        }

        completeExchange();

        setVersion(version);
        setReady(true);
        setStatus("CORE / READY v" + version);

        QTimer::singleShot(0, this, [this]() {
            if (m_ready && !m_waiting)
                probeSystem();
        });

        return;
    }

    if (m_operation == Operation::Probe) {
        if (result.value("adapter").toString()
                != "hyprland" ||
            result.value("status").toString().isEmpty()) {
            fail("INVALID PROBE RESULT");
            return;
        }

        m_hyprlandVersion =
            result.value("version").toString("—");

        m_configFormat =
            result.value("config_format")
                .toString("unknown");

        m_hyprlandActive =
            result.value("active").toBool(false);

        const QString probeState =
            result.value("status").toString();

        completeExchange();

        setSystemStatus(
            probeState == "detected"
                ? "SYSTEM / DETECTED"
                : "SYSTEM / " + probeState.toUpper()
        );

        emit systemInfoChanged();
        return;
    }

    if (m_operation == Operation::CreateProject) {
        const QString name =
            result.value("name").toString();

        const QString path =
            result.value("path").toString();

        if (result.value("status").toString()
                != "created" ||
            name != m_projectName ||
            path.isEmpty()) {
            fail("INVALID PROJECT RESULT");
            return;
        }

        completeExchange();
        setProjectBusy(false);

        emit riceForged(name, path);
    }
}

void CoreClient::fail(const QString &message)
{
    const Operation failedOperation = m_operation;

    m_waiting = false;
    m_timeout.stop();
    m_operation = Operation::None;

    m_socket.abort();

    switch (failedOperation) {
    case Operation::Hello:
        setReady(false);
        setStatus("CORE / " + message);
        break;

    case Operation::Probe:
        setSystemStatus("SYSTEM / " + message);
        break;

    case Operation::CreateProject:
        setProjectBusy(false);
        emit riceForgeFailed(message);
        break;

    case Operation::None:
        break;
    }
}
