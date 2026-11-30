
#pragma once

#include <QObject>
#include <QString>
#include <QByteArray>
#include <QLocalSocket>
#include <QTimer>
#include <QJsonObject>

class CoreClient final : public QObject
{
    Q_OBJECT

    Q_PROPERTY(QString status READ status NOTIFY statusChanged)
    Q_PROPERTY(QString version READ version NOTIFY versionChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY readyChanged)

    Q_PROPERTY(QString systemStatus READ systemStatus
               NOTIFY systemInfoChanged)
    Q_PROPERTY(QString hyprlandVersion READ hyprlandVersion
               NOTIFY systemInfoChanged)
    Q_PROPERTY(QString configFormat READ configFormat
               NOTIFY systemInfoChanged)
    Q_PROPERTY(bool hyprlandActive READ hyprlandActive
               NOTIFY systemInfoChanged)

    Q_PROPERTY(bool projectBusy READ projectBusy
               NOTIFY projectBusyChanged)

public:
    explicit CoreClient(QObject *parent = nullptr);

    QString status() const { return m_status; }
    QString version() const { return m_version; }
    bool ready() const { return m_ready; }

    QString systemStatus() const { return m_systemStatus; }
    QString hyprlandVersion() const { return m_hyprlandVersion; }
    QString configFormat() const { return m_configFormat; }
    bool hyprlandActive() const { return m_hyprlandActive; }

    bool projectBusy() const { return m_projectBusy; }

    Q_INVOKABLE void connectToCore();
    Q_INVOKABLE void probeSystem();
    Q_INVOKABLE void forgeRiceProject(const QString &name);

signals:
    void statusChanged();
    void versionChanged();
    void readyChanged();
    void systemInfoChanged();
    void projectBusyChanged();

    void riceForged(const QString &name, const QString &path);
    void riceForgeFailed(const QString &message);

private:
    enum class Operation {
        None,
        Hello,
        Probe,
        CreateProject
    };

    void startOperation(Operation operation);
    void sendRequest();
    void readIncoming();
    void processResponse(const QJsonObject &response);
    void completeExchange();
    void fail(const QString &message);

    void setStatus(const QString &value);
    void setVersion(const QString &value);
    void setReady(bool value);
    void setSystemStatus(const QString &value);
    void setProjectBusy(bool value);

    QLocalSocket m_socket;
    QTimer m_timeout;
    QByteArray m_buffer;

    quint32 m_expectedSize = 0;
    Operation m_operation = Operation::None;
    bool m_waiting = false;

    bool m_ready = false;
    QString m_status = "CORE / OFFLINE";
    QString m_version;

    QString m_systemStatus = "SYSTEM / NOT CHECKED";
    QString m_hyprlandVersion = "—";
    QString m_configFormat = "unknown";
    bool m_hyprlandActive = false;

    bool m_projectBusy = false;
    QString m_projectName;
};
