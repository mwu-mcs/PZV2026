#include "mqtt_client.h"

#include <memory>

namespace {

QString toQString(rust::Str s) { return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size())); }
QString toQString(const rust::String& s) { return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size())); }

Measurement toMeasurement(const bestrom::Qty& q) { return {q.value, toQString(q.unit)}; }

// Runs on the subscriber thread. MqttClient::stop() joins that thread before
// the client is destroyed, so `m_client` is always valid here.
class Handler final : public bestrom::EventHandler {
public:
    explicit Handler(MqttClient* client) : m_client(client) {}

    void on_connected() override { emit m_client->connected(); }
    void on_disconnected(rust::Str error) override { emit m_client->disconnected(toQString(error)); }
    void on_error(rust::Str error) override { emit m_client->errorOccurred(toQString(error)); }

    void on_data(const bestrom::DeviceData& d) override {
        Reading r;
        r.device = toQString(d.device);
        r.voltage = toMeasurement(d.voltage);
        r.current[0] = toMeasurement(d.current_1);
        r.current[1] = toMeasurement(d.current_2);
        r.current[2] = toMeasurement(d.current_3);
        r.power[0] = toMeasurement(d.power_1);
        r.power[1] = toMeasurement(d.power_2);
        r.power[2] = toMeasurement(d.power_3);
        emit m_client->dataReceived(r);
    }

private:
    MqttClient* m_client;
};

} // namespace

MqttClient::MqttClient(QObject* parent) : QObject(parent) {
    qRegisterMetaType<Reading>();
}

MqttClient::~MqttClient() { stop(); }

void MqttClient::start(const QString& host, quint16 port, const QString& topic) {
    stop();

    bestrom::Config cfg = bestrom::default_config();
    cfg.host = host.toStdString();
    cfg.port = port;
    cfg.topic = topic.toStdString();
    cfg.client_id = "be-strom-dashboard-qt";

    m_sub.emplace(bestrom::subscribe(std::move(cfg), std::make_unique<Handler>(this)));
}

void MqttClient::stop() {
    if (m_sub) {
        (*m_sub)->stop();
        m_sub.reset();
    }
}
