#pragma once

#include <QMetaType>
#include <QObject>
#include <QString>

#include <optional>

#include "be-strom-mqtt-sub-cpp/src/bridge.rs.h"

struct Measurement {
    double value = 0.0;
    QString unit;
};

/// Qt-friendly copy of bestrom::DeviceData (safe to pass across threads).
struct Reading {
    QString device;
    Measurement voltage;
    Measurement current[3];
    Measurement power[3];
};
Q_DECLARE_METATYPE(Reading)

/// Wraps the Rust MQTT subscriber. Signals are emitted from the subscriber
/// thread; Qt delivers them queued to receivers living in the GUI thread.
class MqttClient : public QObject {
    Q_OBJECT
public:
    explicit MqttClient(QObject* parent = nullptr);
    ~MqttClient() override;

    /// Throws std::exception (rust::Error) if the subscriber can't be started.
    void start(const QString& host, quint16 port, const QString& topic);
    void stop();

signals:
    void connected();
    void disconnected(const QString& error);
    void dataReceived(const Reading& reading);
    void errorOccurred(const QString& error);

private:
    std::optional<rust::Box<bestrom::Subscriber>> m_sub;
};
