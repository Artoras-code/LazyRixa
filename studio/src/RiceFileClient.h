
#pragma once

#include <QObject>
#include <QString>
#include <QByteArray>
#include <QVariant>
#include <QTimer>
#include <QLocalSocket>
#include <QJsonObject>

class RiceFileClient final : public QObject
{
    Q_OBJECT

    Q_PROPERTY(QString projectId READ projectId NOTIFY projectIdChanged)
    Q_PROPERTY(QVariantList files READ files NOTIFY filesChanged)
    Q_PROPERTY(QString content READ content NOTIFY contentChanged)
    Q_PROPERTY(QString selectedFile READ selectedFile NOTIFY selectedFileChanged)
    Q_PROPERTY(QString status READ status NOTIFY statusChanged)
    Q_PROPERTY(QString exportPath READ exportPath NOTIFY exportPathChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)

public:
    explicit RiceFileClient(QObject *parent = nullptr);

    QString projectId() const { return m_projectId; }
    QVariantList files() const { return m_files; }
    QString content() const { return m_content; }
    QString selectedFile() const { return m_selectedFile; }
    QString status() const { return m_status; }
    QString exportPath() const { return m_exportPath; }
    bool busy() const { return m_busy; }

    Q_INVOKABLE void enterRice(const QString &id);
    Q_INVOKABLE void refreshShelf();
    Q_INVOKABLE void harvestConfig();
    Q_INVOKABLE void unfoldFile(const QString &filename);
    Q_INVOKABLE void sealRiceChanges(const QString &edited);
    Q_INVOKABLE void shipRiceSnapshot();

signals:
    void projectIdChanged();
    void filesChanged();
    void contentChanged();
    void selectedFileChanged();
    void statusChanged();
    void exportPathChanged();
    void busyChanged();

    void riceSaved(const QString &filename);
    void riceExported(const QString &path);

private:
    enum class Operation {
        None,
        Inventory,
        Import,
        Read,
        Save,
        Export
    };

    void sparkShelfQuery(Operation operation);
    void encodeShelfRequest();
    void gatherShelfFrame();
    void decodeShelfReply(const QJsonObject &response);
    void finishShelfQuery();
    void signalShelfFault(const QString &message);

    void setShelfStatus(const QString &value);
    void setShelfBusy(bool value);
    void setSelectedFile(const QString &value);
    void setContent(const QString &value);
    void setExportPath(const QString &value);

    QLocalSocket m_socket;
    QTimer m_timeout;
    QByteArray m_buffer;

    QString m_projectId;
    QString m_content;
    QString m_selectedFile;
    QString m_requestedFile;
    QString m_afterInventory;
    QString m_pendingRevision;
    QString m_pendingContent;
    QString m_exportPath;
    QString m_status = "FILES / NOT LOADED";

    QVariantList m_files;

    quint32 m_expectedSize = 0;
    Operation m_operation = Operation::None;
    bool m_busy = false;
};
