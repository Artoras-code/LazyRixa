
#pragma once

#include <QObject>
#include <QString>
#include <QByteArray>
#include <QLocalSocket>

class CoreClient final : public QObject
{
    Q_OBJECT

    Q_PROPERTY(QString status READ status
               NOTIFY statusChanged)

    Q_PROPERTY(QString version READ version
               NOTIFY versionChanged)

    Q_PROPERTY(bool ready READ ready
               NOTIFY readyChanged)

public:
    explicit CoreClient(QObject *parent = nullptr);

    QString status() const { return m_status; }
    QString version() const { return m_version; }
    bool ready() const { return m_ready; }

    Q_INVOKABLE void connectToCore();

signals:
    void statusChanged();
    void versionChanged();
    void readyChanged();

private:
    void sendHello();
    void readIncoming();
    void fail(const QString &message);

    void setStatus(const QString &value);
    void setVersion(const QString &value);
    void setReady(bool value);

    QLocalSocket m_socket;
    QByteArray m_buffer;

    quint32 m_expectedSize = 0;
    bool m_waiting = false;
    bool m_ready = false;

    QString m_status = "CORE / OFFLINE";
    QString m_version;
};
