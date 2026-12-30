#pragma once

#include <QElapsedTimer>
#include <QMainWindow>
#include <QString>

#include <optional>

#include "mqtt_client.h"

class QLabel;
class QProgressBar;
class QStackedWidget;

class DashboardWindow : public QMainWindow {
    Q_OBJECT
public:
    DashboardWindow(QString host, quint16 port, QString topic, QWidget* parent = nullptr);

    MqttClient& mqtt() { return m_mqtt; }

private:
    struct MetricRow {
        QLabel* value = nullptr;
        QProgressBar* bar = nullptr;
    };
    struct PhaseCard {
        MetricRow current;
        MetricRow power;
    };

    QWidget* buildHeader();
    QWidget* buildWaitingPage();
    QWidget* buildDataPage();
    static MetricRow addMetricRow(QWidget* card, const QString& icon, const QString& label);

    void onConnected();
    void onDisconnected(const QString& error);
    void onError(const QString& error);
    void onData(const Reading& r);
    void refreshStatus();

    MqttClient m_mqtt;
    QString m_host;
    quint16 m_port;
    QString m_topic;

    bool m_connected = false;
    std::optional<QString> m_lastError;
    QElapsedTimer m_sinceUpdate;

    // header
    QLabel* m_deviceLabel = nullptr;
    QLabel* m_updatedLabel = nullptr;
    QLabel* m_statusLabel = nullptr;

    // pages
    QStackedWidget* m_pages = nullptr;
    QLabel* m_waitTitle = nullptr;
    QLabel* m_waitDetail = nullptr;
    QLabel* m_waitError = nullptr;

    QLabel* m_voltageValue = nullptr;
    PhaseCard m_phases[3];
    QLabel* m_totalValue = nullptr;
    QProgressBar* m_balance[3] = {};
};
