
#include "RiceFileClient.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonParseError>
#include <QtGlobal>

namespace {
constexpr quint32 MaxMessageSize = 1024 * 1024;
constexpr int TimeoutMs = 5000;
}

RiceFileClient::RiceFileClient(QObject *parent)
    : QObject(parent)
{
    m_timeout.setSingleShot(true);
    m_timeout.setInterval(TimeoutMs);

    connect(&m_timeout, &QTimer::timeout,
            this, [this]() {
        if (m_busy)
            signalShelfFault("TIMEOUT");
    });

    connect(&m_socket, &QLocalSocket::connected,
            this, &RiceFileClient::encodeShelfRequest);

    connect(&m_socket, &QLocalSocket::readyRead,
            this, &RiceFileClient::gatherShelfFrame);

    connect(&m_socket, &QLocalSocket::disconnected,
            this, [this]() {
        if (!m_busy)
            return;

        if (m_socket.bytesAvailable() > 0)
            gatherShelfFrame();

        if (m_busy)
            signalShelfFault("CONNECTION CLOSED");
    });

    connect(&m_socket, &QLocalSocket::errorOccurred,
            this, [this](QLocalSocket::LocalSocketError) {
        if (m_busy)
            signalShelfFault(m_socket.errorString());
    });
}

void RiceFileClient::setShelfStatus(const QString &value)
{
    if (m_status == value)
        return;

    m_status = value;
    emit statusChanged();
}

void RiceFileClient::setShelfBusy(bool value)
{
    if (m_busy == value)
        return;

    m_busy = value;
    emit busyChanged();
}

void RiceFileClient::setSelectedFile(const QString &value)
{
    if (m_selectedFile == value)
        return;

    m_selectedFile = value;
    emit selectedFileChanged();
}

void RiceFileClient::setContent(const QString &value)
{
    if (m_content == value)
        return;

    m_content = value;
    emit contentChanged();
}

void RiceFileClient::setExportPath(const QString &value)
{
    if (m_exportPath == value)
        return;

    m_exportPath = value;
    emit exportPathChanged();
}

void RiceFileClient::enterRice(const QString &id)
{
    m_timeout.stop();
    setShelfBusy(false);
    m_operation = Operation::None;
    m_socket.abort();

    m_buffer.clear();
    m_expectedSize = 0;
    m_requestedFile.clear();
    m_afterInventory.clear();
    m_pendingRevision.clear();
    m_pendingContent.clear();

    setExportPath("");

    if (m_projectId != id) {
        m_projectId = id;
        emit projectIdChanged();
    }

    m_files.clear();
    emit filesChanged();

    setSelectedFile("");
    setContent("");

    if (id.isEmpty()) {
        setShelfStatus("ERROR / MISSING PROJECT ID");
        return;
    }

    refreshShelf();
}

void RiceFileClient::refreshShelf()
{
    if (m_busy)
        return;

    if (m_projectId.isEmpty()) {
        setShelfStatus("ERROR / NO PROJECT");
        return;
    }

    setShelfStatus("FILES / SCANNING");
    sparkShelfQuery(Operation::Inventory);
}

void RiceFileClient::harvestConfig()
{
    if (m_busy)
        return;

    if (m_projectId.isEmpty()) {
        setShelfStatus("ERROR / NO PROJECT");
        return;
    }

    setShelfStatus("IMPORT / COPYING CONFIG");
    sparkShelfQuery(Operation::Import);
}

void RiceFileClient::unfoldFile(const QString &filename)
{
    if (m_busy)
        return;

    if (m_projectId.isEmpty() || filename.isEmpty()) {
        setShelfStatus("ERROR / INVALID FILE REQUEST");
        return;
    }

    m_requestedFile = filename;

    setShelfStatus("FILE / LOADING " + filename);
    sparkShelfQuery(Operation::Read);
}

void RiceFileClient::sealRiceChanges(const QString &edited)
{
    if (m_busy)
        return;

    if (m_projectId.isEmpty() || m_selectedFile.isEmpty()) {
        setShelfStatus("ERROR / NO FILE SELECTED");
        return;
    }

    if (edited == m_content) {
        setShelfStatus("FILE / NO CHANGES");
        return;
    }

    if (edited.toUtf8().size() > 256 * 1024) {
        setShelfStatus("ERROR / FILE TOO LARGE");
        return;
    }

    m_requestedFile = m_selectedFile;
    m_pendingRevision = m_content;
    m_pendingContent = edited;

    setShelfStatus("FILE / SAVING");
    sparkShelfQuery(Operation::Save);
}

void RiceFileClient::shipRiceSnapshot()
{
    if (m_busy)
        return;

    if (m_projectId.isEmpty()) {
        setShelfStatus("ERROR / NO PROJECT");
        return;
    }

    if (m_files.isEmpty()) {
        setShelfStatus("ERROR / NO FILES TO EXPORT");
        return;
    }

    setShelfStatus("EXPORT / CREATING SNAPSHOT");
    sparkShelfQuery(Operation::Export);
}

void RiceFileClient::sparkShelfQuery(Operation operation)
{
    m_timeout.stop();
    m_socket.abort();

    m_buffer.clear();
    m_expectedSize = 0;
    m_operation = operation;

    const QString runtime =
        qEnvironmentVariable("XDG_RUNTIME_DIR");

    if (runtime.isEmpty()) {
        signalShelfFault("RUNTIME DIR MISSING");
        return;
    }

    setShelfBusy(true);
    m_timeout.start();

    m_socket.connectToServer(
        runtime + "/lazyrixa/core.sock"
    );
}

void RiceFileClient::encodeShelfRequest()
{
    if (!m_busy)
        return;

    QString method;
    QString id;

    QJsonObject params{
        {"id", m_projectId}
    };

    switch (m_operation) {
    case Operation::Inventory:
        method = "project.files";
        id = "studio-files-001";
        break;

    case Operation::Import:
        method = "project.import";
        id = "studio-import-001";
        break;

    case Operation::Read:
        method = "project.read";
        id = "studio-read-001";
        params.insert("file", m_requestedFile);
        break;

    case Operation::Save:
        method = "project.save";
        id = "studio-save-001";
        params.insert("file", m_requestedFile);
        params.insert("expected", m_pendingRevision);
        params.insert("content", m_pendingContent);
        break;

    case Operation::Export:
        method = "project.export";
        id = "studio-export-001";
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
        signalShelfFault("INVALID REQUEST SIZE");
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

    if (m_socket.write(frame) != frame.size())
        signalShelfFault("WRITE FAILED");
}

void RiceFileClient::gatherShelfFrame()
{
    if (!m_busy)
        return;

    m_buffer.append(m_socket.readAll());

    if (m_buffer.size() > MaxMessageSize + 4) {
        signalShelfFault("RESPONSE TOO LARGE");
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
            signalShelfFault("INVALID FRAME SIZE");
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
        signalShelfFault("INVALID JSON");
        return;
    }

    decodeShelfReply(document.object());
}

void RiceFileClient::finishShelfQuery()
{
    m_timeout.stop();
    m_operation = Operation::None;
    setShelfBusy(false);

    m_socket.disconnectFromServer();
}

void RiceFileClient::signalShelfFault(const QString &message)
{
    m_timeout.stop();
    m_operation = Operation::None;
    setShelfBusy(false);

    m_socket.abort();

    setShelfStatus("ERROR / " + message);
}

void RiceFileClient::decodeShelfReply(
    const QJsonObject &response)
{
    QString expectedId;

    switch (m_operation) {
    case Operation::Inventory:
        expectedId = "studio-files-001";
        break;

    case Operation::Import:
        expectedId = "studio-import-001";
        break;

    case Operation::Read:
        expectedId = "studio-read-001";
        break;

    case Operation::Save:
        expectedId = "studio-save-001";
        break;

    case Operation::Export:
        expectedId = "studio-export-001";
        break;

    case Operation::None:
        return;
    }

    if (response.value("type").toString() != "response" ||
        response.value("protocol").toInt(-1) != 1 ||
        response.value("id").toString() != expectedId) {
        signalShelfFault("INVALID RESPONSE HEADER");
        return;
    }

    if (response.contains("error")) {
        const QJsonObject error =
            response.value("error").toObject();

        const QString message =
            error.value("message").toString();

        const QString code =
            error.value("code").toString();

        signalShelfFault(
            message.isEmpty() ? code : message
        );
        return;
    }

    if (!response.value("result").isObject()) {
        signalShelfFault("INVALID RESULT");
        return;
    }

    const QJsonObject result =
        response.value("result").toObject();

    if (result.value("id").toString() != m_projectId) {
        signalShelfFault("PROJECT ID MISMATCH");
        return;
    }

    if (m_operation == Operation::Inventory) {
        if (!result.value("files").isArray()) {
            signalShelfFault("INVALID FILE LIST");
            return;
        }

        const QJsonArray entries =
            result.value("files").toArray();

        if (result.value("count").toInt(-1)
                != entries.size()) {
            signalShelfFault("INVALID FILE COUNT");
            return;
        }

        QVariantList found;

        for (const QJsonValue &entry : entries) {
            if (!entry.isObject()) {
                signalShelfFault("INVALID FILE ENTRY");
                return;
            }

            const QJsonObject file =
                entry.toObject();

            if (file.value("name").toString().isEmpty() ||
                file.value("bytes").toInt(-1) < 0) {
                signalShelfFault("INVALID FILE ENTRY");
                return;
            }

            found.append(file.toVariantMap());
        }

        m_files = found;
        emit filesChanged();

        const QString preferred = m_afterInventory;
        m_afterInventory.clear();

        finishShelfQuery();

        if (m_files.isEmpty()) {
            setSelectedFile("");
            setContent("");
            setShelfStatus("FILES / EMPTY");
            return;
        }

        QString firstFile = preferred;
        bool matched = false;

        for (const QVariant &entry : m_files) {
            const QString name =
                entry.toMap().value("name").toString();

            if (name == firstFile)
                matched = true;
        }

        if (!matched) {
            firstFile = m_files.first()
                .toMap()
                .value("name")
                .toString();
        }

        setShelfStatus(
            QString("FILES / %1 FOUND").arg(m_files.size())
        );

        const QString riceId = m_projectId;

        QTimer::singleShot(0, this,
            [this, riceId, firstFile]() {
                if (m_projectId == riceId && !m_busy)
                    unfoldFile(firstFile);
            }
        );

        return;
    }

    if (m_operation == Operation::Import) {
        const QString filename =
            result.value("file").toString();

        if (result.value("status").toString()
                != "imported" ||
            filename.isEmpty()) {
            signalShelfFault("INVALID IMPORT RESULT");
            return;
        }

        finishShelfQuery();

        setShelfStatus("IMPORT / " + filename + " COPIED");

        const QString riceId = m_projectId;

        QTimer::singleShot(0, this,
            [this, riceId, filename]() {
                if (m_projectId != riceId || m_busy)
                    return;

                m_afterInventory = filename;
                refreshShelf();
            }
        );

        return;
    }

    if (m_operation == Operation::Read) {
        const QString filename =
            result.value("file").toString();

        const QString contents =
            result.value("content").toString();

        const int bytes =
            result.value("bytes").toInt(-1);

        if (result.value("status").toString() != "read" ||
            filename != m_requestedFile ||
            !result.value("content").isString() ||
            bytes < 0 ||
            contents.toUtf8().size() != bytes) {
            signalShelfFault("INVALID FILE CONTENT");
            return;
        }

        finishShelfQuery();

        setContent(contents);
        setSelectedFile(filename);

        setShelfStatus("FILE / " + filename + " READY");
        return;
    }

    if (m_operation == Operation::Save) {
        const QString filename =
            result.value("file").toString();

        const int bytes =
            result.value("bytes").toInt(-1);

        if (result.value("status").toString() != "saved" ||
            filename != m_requestedFile ||
            bytes != m_pendingContent.toUtf8().size()) {
            signalShelfFault("INVALID SAVE RESULT");
            return;
        }

        const QString savedText = m_pendingContent;

        finishShelfQuery();

        setContent(savedText);
        setShelfStatus("FILE / " + filename + " SAVED");

        m_pendingRevision.clear();
        m_pendingContent.clear();

        emit riceSaved(filename);
        return;
    }

    if (m_operation == Operation::Export) {
        const QString path =
            result.value("path").toString();

        const int count =
            result.value("count").toInt(-1);

        const QJsonValue filenames =
            result.value("files");

        if (result.value("status").toString() != "exported" ||
            path.isEmpty() ||
            !filenames.isArray() ||
            count <= 0 ||
            filenames.toArray().size() != count) {
            signalShelfFault("INVALID EXPORT RESULT");
            return;
        }

        finishShelfQuery();

        setExportPath(path);

        setShelfStatus(
            QString("EXPORT / %1 FILE(S) READY").arg(count)
        );

        emit riceExported(path);
    }
}
