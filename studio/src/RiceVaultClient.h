
#pragma once

#include <QObject>
#include <QString>
#include <QByteArray>
#include <QVariant>
#include <QTimer>
#include <QLocalSocket>
#include <QJsonObject>

class RiceVaultClient final : public QObject
{
    Q_OBJECT

    Q_PROPERTY(QVariantList rices READ rices NOTIFY ricesChanged)
    Q_PROPERTY(QString status READ status NOTIFY statusChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)

public:
    explicit RiceVaultClient(QObject *parent = nullptr);

    QVariantList rices() const { return m_rices; }
    QString status() const { return m_status; }
    bool busy() const { return m_busy; }

    Q_INVOKABLE void unearthRices();
    Q_INVOKABLE void awakenRice(const QString &id);

signals:
    void ricesChanged();
    void statusChanged();
    void busyChanged();
    void riceAwakened(const QString &name, const QString &path);

private:
    enum class Query {
        None,
        Survey,
        Awaken
    };

    void dispatchVaultQuery(Query query);
    void transmitVaultRequest();
    void collectVaultResponse();
    void interpretVaultResponse(const QJsonObject &response);
    void settleVaultQuery();
    void rejectVaultQuery(const QString &message);

    void setVaultStatus(const QString &value);
    void setVaultBusy(bool value);

    QLocalSocket m_socket;
    QTimer m_timeout;
    QByteArray m_buffer;

    QVariantList m_rices;
    QString m_status = "VAULT / NOT LOADED";
    QString m_requestedId;

    quint32 m_expectedSize = 0;
    Query m_query = Query::None;
    bool m_busy = false;
};
