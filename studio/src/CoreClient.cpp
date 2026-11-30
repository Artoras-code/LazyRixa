
#include "CoreClient.h"

#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonParseError>
#include <QtGlobal>

namespace {
constexpr quint32 MaxMessageSize = 1024 * 1024;
}

// ==========================================
// CONSTRUCTOR
// ==========================================

CoreClient::CoreClient(QObject *parent)
    : QObject(parent)
{
    connect(&m_socket, &QLocalSocket::connected,
            this, &CoreClient::sendHello);

    connect(&m_socket, &QLocalSocket::readyRead,
            this, &CoreClient::readIncoming);

    connect(&m_socket, &QLocalSocket::disconnected,
            this, [this]() {
        if (m_waiting) {
            fail("CORE / CONNECTION CLOSED");
        }
    });

    connect(&m_socket, &QLocalSocket::errorOccurred,
            this, [this](QLocalSocket::LocalSocketError) {
        if (m_waiting) {
            fail("CORE / " + m_socket.errorString());
        }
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

// ==========================================
// CONECTAR CON RUST
// ==========================================

void CoreClient::connectToCore()
{
    m_waiting = false;
    m_socket.abort();

    m_buffer.clear();
    m_expectedSize = 0;

    setReady(false);
    setVersion("");

    const QString runtime =
        qEnvironmentVariable("XDG_RUNTIME_DIR");

    if (runtime.isEmpty()) {
        setStatus("CORE / RUNTIME DIR MISSING");
        return;
    }

    const QString socketPath =
        runtime + "/lazyrixa/core.sock";

    m_waiting = true;
    setStatus("CORE / CONNECTING");

    m_socket.connectToServer(socketPath);
}

// ==========================================
// ENVIAR HANDSHAKE
// ==========================================

void CoreClient::sendHello()
{
    const QJsonObject request{
        {"type", "request"},
        {"protocol", 1},
        {"id", "studio-hello-001"},
        {"method", "core.hello"},
        {"params", QJsonObject{}}
    };

    const QByteArray payload =
        QJsonDocument(request)
            .toJson(QJsonDocument::Compact);

    if (payload.isEmpty() ||
        payload.size() > MaxMessageSize) {
        fail("CORE / INVALID REQUEST SIZE");
        return;
    }

    const quint32 length =
        static_cast<quint32>(payload.size());

    // Cabecera big-endian de 4 bytes.
    QByteArray frame;
    frame.reserve(4 + payload.size());

    frame.append(static_cast<char>((length >> 24) & 0xFF));
    frame.append(static_cast<char>((length >> 16) & 0xFF));
    frame.append(static_cast<char>((length >> 8) & 0xFF));
    frame.append(static_cast<char>(length & 0xFF));

    frame.append(payload);

    if (m_socket.write(frame) < 0) {
        fail("CORE / WRITE FAILED");
        return;
    }

    setStatus("CORE / WAITING FOR HELLO");
}

// ==========================================
// RECIBIR RESPUESTA
// ==========================================

void CoreClient::readIncoming()
{
    if (!m_waiting)
        return;

    m_buffer.append(m_socket.readAll());

    if (m_buffer.size() > MaxMessageSize + 4) {
        fail("CORE / RESPONSE TOO LARGE");
        return;
    }

    // Leer la cabecera cuando haya 4 bytes.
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
            fail("CORE / INVALID FRAME SIZE");
            return;
        }
    }

    // Esperar hasta recibir el JSON completo.
    if (m_buffer.size() <
        static_cast<qsizetype>(m_expectedSize)) {
        return;
    }

    const QByteArray payload =
        m_buffer.left(m_expectedSize);

    QJsonParseError parseError;

    const QJsonDocument document =
        QJsonDocument::fromJson(
            payload, &parseError
        );

    if (parseError.error != QJsonParseError::NoError ||
        !document.isObject()) {
        fail("CORE / INVALID JSON RESPONSE");
        return;
    }

    const QJsonObject response = document.object();

    if (response.value("type").toString() != "response" ||
        response.value("protocol").toInt(-1) != 1 ||
        response.value("id").toString() != "studio-hello-001") {
        fail("CORE / INVALID RESPONSE HEADER");
        return;
    }

    if (response.contains("error")) {
        const QJsonObject error =
            response.value("error").toObject();

        fail("CORE / ERROR " +
             error.value("code").toString());
        return;
    }

    const QJsonObject result =
        response.value("result").toObject();

    const QString version =
        result.value("version").toString();

    if (result.value("name").toString() != "LazyRixa Core" ||
        result.value("protocol").toInt(-1) != 1 ||
        version.isEmpty()) {
        fail("CORE / INVALID HELLO RESULT");
        return;
    }

    // Handshake validado.
    m_waiting = false;

    setVersion(version);
    setReady(true);
    setStatus("CORE / READY v" + version);

    // Core v0.1 procesa una petición por conexión.
    m_socket.disconnectFromServer();
}

// ==========================================
// MANEJO DE ERRORES
// ==========================================

void CoreClient::fail(const QString &message)
{
    m_waiting = false;

    setReady(false);
    setStatus(message);

    m_socket.abort();
}
