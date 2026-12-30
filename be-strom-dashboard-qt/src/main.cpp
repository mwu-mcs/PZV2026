#include <QApplication>
#include <QMessageBox>

#include <exception>

#include "dashboard_window.h"

namespace {
QString envOr(const char* name, const QString& fallback) {
    const QString v = qEnvironmentVariable(name);
    return v.isEmpty() ? fallback : v;
}
} // namespace

int main(int argc, char* argv[]) {
    QApplication app(argc, argv);

    // Same environment variables as the egui dashboard.
    const QString host = envOr("MQTT_HOST", "localhost");
    bool ok = false;
    quint16 port = qEnvironmentVariable("MQTT_PORT").toUShort(&ok);
    if (!ok) port = 1883;
    const QString topic = envOr("MQTT_TOPIC", "be-strom/data");

    DashboardWindow window(host, port, topic);
    try {
        window.mqtt().start(host, port, topic);
    } catch (const std::exception& e) {
        QMessageBox::critical(nullptr, "BE-Strom Dashboard",
                              QStringLiteral("Failed to start MQTT subscriber:\n%1").arg(e.what()));
        return 1;
    }

    window.show();
    return app.exec();
}
