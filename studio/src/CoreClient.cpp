
#include "CoreClient.h"

#include <QJsonDocument>
#include <QJsonParseError>
#include <QtGlobal>

namespace {
constexpr quint32 MaxMessageSize = 1024 * 1024;
constexpr int TimeoutMs = 5000;
}

// ==========================================
// CONSTRUCTOR
// ==========================================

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
        if (m_waiting) {
            if (m_socket.bytesAvailable() > 0)
                readIncoming();

            if (m_waiting)
                fail("CONNECTION CLOSED");
        }
    });

    connect(&m_socket, &QLocalSocket::errorOccurred,
            this, [this](QLocalSocket::LocalSocketError) {
        if (m_waiting)
            fail(m_socket.errorString());
    });
}

// ==========================================
// PROPIEDADES
// ==========================================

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

// ==========================================
// INICIAR CONEXION CON CORE
// ==========================================

void CoreClient::connectToCore()
{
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

// ==========================================
// SOLICITAR INFORMACION DE HYPRLAND
// ==========================================

void CoreClient::probeSystem()
{
    if (!m_ready) {
        setSystemStatus("SYSTEM / CORE OFFLINE");
        return;
    }

    setSystemStatus("SYSTEM / DETECTING");
    startOperation(Operation::Probe);
}

// ==========================================
// PREPARAR UNA OPERACION IPC
// ==========================================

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

// ==========================================
// ENVIAR SOLICITUD JSON
// ==========================================

void CoreClient::sendRequest()
{
    if (!m_waiting)
        return;

    const bool isHello =
        m_operation == Operation::Hello;

    QJsonObject params;

    if (!isHello)
        params.insert("adapter", "hyprland");

    const QJsonObject request{
        {"type", "request"},
        {"protocol", 1},
        {"id", isHello
            ? "studio-hello-001"
            : "studio-probe-001"},
        {"method", isHello
            ? "core.hello"
            : "system.probe"},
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

    // Cabecera de longitud big-endian
    frame.append(char((size >> 24) & 0xFF));
    frame.append(char((size >> 16) & 0xFF));
    frame.append(char((size >> 8) & 0xFF));
    frame.append(char(size & 0xFF));

    frame.append(payload);

    if (m_socket.write(frame) < 0) {
        fail("WRITE FAILED");
        return;
    }

    if (isHello)
        setStatus("CORE / WAITING FOR HELLO");
}

// ==========================================
// LEER RESPUESTA IPC
// ==========================================

void CoreClient::readIncoming()
{
    if (!m_waiting)
        return;

    m_buffer.append(m_socket.readAll());

    if (m_buffer.size() > MaxMessageSize + 4) {
        fail("RESPONSE TOO LARGE");
        return;
    }

    // Primero recibimos 4 bytes de cabecera.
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

// ==========================================
// INTERPRETAR RESPUESTA
// ==========================================

void CoreClient::processResponse(
    const QJsonObject &response)
{
    const bool isHello =
        m_operation == Operation::Hello;

    const QString expectedId = isHello
        ? "studio-hello-001"
        : "studio-probe-001";

    if (response.value("type").toString() != "response" ||
        response.value("protocol").toInt(-1) != 1 ||
        response.value("id").toString() != expectedId) {
        fail("INVALID RESPONSE HEADER");
        return;
    }

    if (response.contains("error")) {
        const QString code =
            response.value("error")
                .toObject()
                .value("code")
                .toString();

        fail("IPC ERROR / " + code);
        return;
    }

    const QJsonObject result =
        response.value("result").toObject();

    if (isHello) {
        const QString version =
            result.value("version").toString();

        if (result.value("name").toString()
                != "LazyRixa Core" ||
            result.value("protocol").toInt(-1) != 1 ||
            version.isEmpty()) {
            fail("INVALID HELLO RESULT");
            return;
        }

        m_waiting = false;
        m_timeout.stop();
        m_operation = Operation::None;

        setVersion(version);
        setReady(true);
        setStatus("CORE / READY v" + version);

        m_socket.disconnectFromServer();

        // Core admite una solicitud por conexión.
        // Abrimos otra para consultar Hyprland.
        QTimer::singleShot(0, this, [this]() {
            if (m_ready)
                probeSystem();
        });

        return;
    }

    // Resultado de system.probe
    if (result.value("adapter").toString() != "hyprland" ||
        result.value("status").toString().isEmpty()) {
        fail("INVALID PROBE RESULT");
        return;
    }

    m_hyprlandVersion =
        result.value("version").toString("—");

    m_configFormat =
        result.value("config_format").toString("unknown");

    m_hyprlandActive =
        result.value("active").toBool(false);

    const QString probeState =
        result.value("status").toString();

    m_waiting = false;
    m_timeout.stop();
    m_operation = Operation::None;

    setSystemStatus(
        probeState == "detected"
            ? "SYSTEM / DETECTED"
            : "SYSTEM / " + probeState.toUpper()
    );

    emit systemInfoChanged();

    m_socket.disconnectFromServer();
}

// ==========================================
// ERRORES IPC
// ==========================================

void CoreClient::fail(const QString &message)
{
    const Operation failedOperation = m_operation;

    m_waiting = false;
    m_timeout.stop();
    m_operation = Operation::None;

    m_socket.abort();

    if (failedOperation == Operation::Hello) {
        setReady(false);
        setStatus("CORE / " + message);
    } else {
        setSystemStatus("SYSTEM / " + message);
    }
}
