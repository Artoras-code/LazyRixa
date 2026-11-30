
#include "RiceVaultClient.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonParseError>
#include <QtGlobal>

namespace {
constexpr quint32 MaxMessageSize = 1024 * 1024;
constexpr int TimeoutMs = 5000;
}

RiceVaultClient::RiceVaultClient(QObject *parent)
    : QObject(parent)
{
    m_timeout.setSingleShot(true);
    m_timeout.setInterval(TimeoutMs);

    connect(&m_timeout, &QTimer::timeout,
            this, [this]() {
        if (m_busy)
            rejectVaultQuery("TIMEOUT");
    });

    connect(&m_socket, &QLocalSocket::connected,
            this, &RiceVaultClient::transmitVaultRequest);

    connect(&m_socket, &QLocalSocket::readyRead,
            this, &RiceVaultClient::collectVaultResponse);

    connect(&m_socket, &QLocalSocket::disconnected,
            this, [this]() {
        if (!m_busy)
            return;

        if (m_socket.bytesAvailable() > 0)
            collectVaultResponse();

        if (m_busy)
            rejectVaultQuery("CONNECTION CLOSED");
    });

    connect(&m_socket, &QLocalSocket::errorOccurred,
            this, [this](QLocalSocket::LocalSocketError) {
        if (m_busy)
            rejectVaultQuery(m_socket.errorString());
    });
}

void RiceVaultClient::setVaultStatus(const QString &value)
{
    if (m_status == value)
        return;

    m_status = value;
    emit statusChanged();
}

void RiceVaultClient::setVaultBusy(bool value)
{
    if (m_busy == value)
        return;

    m_busy = value;
    emit busyChanged();
}

void RiceVaultClient::unearthRices()
{
    if (m_busy)
        return;

    setVaultStatus("VAULT / SCANNING");
    dispatchVaultQuery(Query::Survey);
}

void RiceVaultClient::awakenRice(const QString &id)
{
    if (m_busy)
        return;

    if (id.isEmpty()) {
        setVaultStatus("ERROR / INVALID PROJECT ID");
        return;
    }

    m_requestedId = id;
    setVaultStatus("VAULT / OPENING");
    dispatchVaultQuery(Query::Awaken);
}

void RiceVaultClient::dispatchVaultQuery(Query query)
{
    m_timeout.stop();
    m_socket.abort();

    m_buffer.clear();
    m_expectedSize = 0;
    m_query = query;

    const QString runtime =
        qEnvironmentVariable("XDG_RUNTIME_DIR");

    if (runtime.isEmpty()) {
        rejectVaultQuery("RUNTIME DIR MISSING");
        return;
    }

    const QString socketPath =
        runtime + "/lazyrixa/core.sock";

    setVaultBusy(true);
    m_timeout.start();

    m_socket.connectToServer(socketPath);
}

void RiceVaultClient::transmitVaultRequest()
{
    if (!m_busy)
        return;

    const bool surveying = m_query == Query::Survey;

    const QString method = surveying
        ? "project.list"
        : "project.open";

    const QString id = surveying
        ? "studio-vault-list-001"
        : "studio-vault-open-001";

    QJsonObject params;

    if (!surveying)
        params.insert("id", m_requestedId);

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
        rejectVaultQuery("INVALID REQUEST SIZE");
        return;
    }

    const quint32 length =
        static_cast<quint32>(payload.size());

    QByteArray frame;
    frame.reserve(4 + payload.size());

    frame.append(char((length >> 24) & 0xFF));
    frame.append(char((length >> 16) & 0xFF));
    frame.append(char((length >> 8) & 0xFF));
    frame.append(char(length & 0xFF));
    frame.append(payload);

    if (m_socket.write(frame) != frame.size()) {
        rejectVaultQuery("WRITE FAILED");
    }
}

void RiceVaultClient::collectVaultResponse()
{
    if (!m_busy)
        return;

    m_buffer.append(m_socket.readAll());

    if (m_buffer.size() > MaxMessageSize + 4) {
        rejectVaultQuery("RESPONSE TOO LARGE");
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
            rejectVaultQuery("INVALID FRAME SIZE");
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
        rejectVaultQuery("INVALID JSON");
        return;
    }

    interpretVaultResponse(document.object());
}

void RiceVaultClient::settleVaultQuery()
{
    m_timeout.stop();
    m_query = Query::None;
    setVaultBusy(false);

    m_socket.disconnectFromServer();
}

void RiceVaultClient::rejectVaultQuery(const QString &message)
{
    m_timeout.stop();
    m_query = Query::None;
    setVaultBusy(false);

    m_socket.abort();

    setVaultStatus("ERROR / " + message);
}

void RiceVaultClient::interpretVaultResponse(
    const QJsonObject &response)
{
    const bool surveying = m_query == Query::Survey;

    const QString expectedId = surveying
        ? "studio-vault-list-001"
        : "studio-vault-open-001";

    if (response.value("type").toString() != "response" ||
        response.value("protocol").toInt(-1) != 1 ||
        response.value("id").toString() != expectedId) {
        rejectVaultQuery("INVALID RESPONSE HEADER");
        return;
    }

    if (response.contains("error")) {
        const QJsonObject error =
            response.value("error").toObject();

        const QString message =
            error.value("message").toString();

        const QString code =
            error.value("code").toString();

        rejectVaultQuery(
            message.isEmpty() ? code : message
        );
        return;
    }

    if (!response.value("result").isObject()) {
        rejectVaultQuery("INVALID RESULT");
        return;
    }

    const QJsonObject result =
        response.value("result").toObject();

    if (surveying) {
        const QJsonValue projectsValue =
            result.value("projects");

        if (!projectsValue.isArray()) {
            rejectVaultQuery("INVALID PROJECT CATALOG");
            return;
        }

        const QJsonArray entries =
            projectsValue.toArray();

        if (result.value("count").toInt(-1)
                != entries.size()) {
            rejectVaultQuery("INVALID PROJECT COUNT");
            return;
        }

        QVariantList discovered;

        for (const QJsonValue &entry : entries) {
            if (!entry.isObject()) {
                rejectVaultQuery("INVALID PROJECT ENTRY");
                return;
            }

            const QJsonObject project =
                entry.toObject();

            if (project.value("id").toString().isEmpty() ||
                project.value("name").toString().isEmpty() ||
                project.value("path").toString().isEmpty()) {
                rejectVaultQuery("INVALID PROJECT ENTRY");
                return;
            }

            discovered.append(project.toVariantMap());
        }

        const int skipped =
            result.value("skipped").toInt(0);

        m_rices = discovered;
        emit ricesChanged();

        settleVaultQuery();

        QString message = QString("VAULT / %1 RICES")
            .arg(m_rices.size());

        if (skipped > 0) {
            message += QString(" / %1 SKIPPED")
                .arg(skipped);
        }

        setVaultStatus(message);
        return;
    }

    const QString id =
        result.value("id").toString();

    const QString name =
        result.value("name").toString();

    const QString path =
        result.value("path").toString();

    if (result.value("status").toString() != "opened" ||
        id != m_requestedId ||
        name.isEmpty() ||
        path.isEmpty()) {
        rejectVaultQuery("INVALID PROJECT RESULT");
        return;
    }

    settleVaultQuery();
    setVaultStatus("VAULT / OPENED " + name);

    emit riceAwakened(name, path);
}
