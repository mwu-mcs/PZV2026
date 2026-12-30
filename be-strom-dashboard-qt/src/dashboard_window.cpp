#include "dashboard_window.h"

#include <QFrame>
#include <QHBoxLayout>
#include <QLabel>
#include <QProgressBar>
#include <QStackedWidget>
#include <QTimer>
#include <QVBoxLayout>

#include <algorithm>

namespace {

// ── Scale maxima for progress bars ───────────────────────────────────────────
constexpr double kMaxCurrentA = 16.0;
constexpr double kMaxPowerW = 7500.0;
constexpr int kBarRange = 1000;

// ── Colour palette (same as the egui dashboard) ──────────────────────────────
constexpr auto kBg = "#121624";
constexpr auto kCard = "#1c2132";
constexpr auto kCardBorder = "#373e58";
constexpr auto kLabel = "#8c96b4";
constexpr auto kAccentBlue = "#5abeff";
constexpr auto kGood = "#32d278";
constexpr auto kWarn = "#ffb932";
constexpr auto kCrit = "#e63c3c";
constexpr auto kDisconnected = "#c83c3c";

const QString kStyle = QStringLiteral(R"(
    QMainWindow, QWidget#page { background: %1; }
    QWidget { color: #dde3f5; font-size: 10pt; }
    QFrame#card, QFrame#header { background: %2; border: 1px solid %3; border-radius: 10px; }
    QFrame#header { border-radius: 0; border-width: 0 0 1px 0; }
    QFrame#card QLabel, QFrame#header QLabel { background: transparent; border: none; }
    QFrame#separator { background: %3; max-height: 1px; border: none; }
    QProgressBar { background: #262c42; border: none; border-radius: 4px;
                   min-height: 10px; max-height: 10px; text-align: center; }
    QProgressBar#balance { min-height: 18px; max-height: 18px; font-size: 8pt; color: #dde3f5; }
)").arg(kBg, kCard, kCardBorder);

const char* loadColor(double fraction) {
    if (fraction < 0.5) return kGood;
    if (fraction < 0.8) return kWarn;
    return kCrit;
}

double fractionOf(double value, double max) { return std::clamp(value / max, 0.0, 1.0); }

void setBar(QProgressBar* bar, double fraction, const char* color) {
    bar->setValue(static_cast<int>(fraction * kBarRange));
    bar->setStyleSheet(QStringLiteral("QProgressBar::chunk { background: %1; border-radius: 4px; }").arg(color));
}

QLabel* makeLabel(const QString& text, const char* color, double pt, bool bold = false) {
    auto* l = new QLabel(text);
    l->setStyleSheet(QStringLiteral("color: %1; font-size: %2pt; font-weight: %3;")
                         .arg(color)
                         .arg(pt)
                         .arg(bold ? 600 : 400));
    return l;
}

void setLabelColor(QLabel* l, const char* color, double pt) {
    l->setStyleSheet(QStringLiteral("color: %1; font-size: %2pt; font-weight: 600;").arg(color).arg(pt));
}

QFrame* makeCard() {
    auto* f = new QFrame;
    f->setObjectName("card");
    auto* v = new QVBoxLayout(f);
    v->setContentsMargins(16, 14, 16, 14);
    v->setSpacing(4);
    return f;
}

QFrame* makeSeparator() {
    auto* f = new QFrame;
    f->setObjectName("separator");
    f->setFrameShape(QFrame::NoFrame);
    f->setFixedHeight(1);
    return f;
}

QProgressBar* makeBar() {
    auto* b = new QProgressBar;
    b->setRange(0, kBarRange);
    b->setTextVisible(false);
    return b;
}

/// "Info card": icon + label on the left, big value on the right.
QFrame* makeInfoCard(const QString& icon, const QString& label, QLabel*& valueOut) {
    auto* card = makeCard();
    auto* row = new QHBoxLayout;
    row->addWidget(makeLabel(icon, kAccentBlue, 16));
    row->addWidget(makeLabel(label, kLabel, 11));
    row->addStretch();
    valueOut = makeLabel("—", kAccentBlue, 18, true);
    row->addWidget(valueOut);
    static_cast<QVBoxLayout*>(card->layout())->addLayout(row);
    return card;
}

QString fmt(double value, int precision, const QString& unit) {
    return QStringLiteral("%1 %2").arg(value, 0, 'f', precision).arg(unit);
}

} // namespace

// ─────────────────────────────────────────────────────────────────────────────

DashboardWindow::DashboardWindow(QString host, quint16 port, QString topic, QWidget* parent)
    : QMainWindow(parent), m_host(std::move(host)), m_port(port), m_topic(std::move(topic)) {
    setWindowTitle("BE-Strom Dashboard");
    resize(780, 480);
    setMinimumSize(640, 400);
    setStyleSheet(kStyle);

    auto* central = new QWidget;
    central->setObjectName("page");
    auto* v = new QVBoxLayout(central);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(0);
    v->addWidget(buildHeader());

    m_pages = new QStackedWidget;
    m_pages->addWidget(buildWaitingPage());
    m_pages->addWidget(buildDataPage());
    v->addWidget(m_pages, 1);
    setCentralWidget(central);

    connect(&m_mqtt, &MqttClient::connected, this, &DashboardWindow::onConnected);
    connect(&m_mqtt, &MqttClient::disconnected, this, &DashboardWindow::onDisconnected);
    connect(&m_mqtt, &MqttClient::errorOccurred, this, &DashboardWindow::onError);
    connect(&m_mqtt, &MqttClient::dataReceived, this, &DashboardWindow::onData);

    // Refresh every 500 ms so the "last update" timer stays accurate.
    auto* timer = new QTimer(this);
    connect(timer, &QTimer::timeout, this, &DashboardWindow::refreshStatus);
    timer->start(500);

    refreshStatus();
}

QWidget* DashboardWindow::buildHeader() {
    auto* header = new QFrame;
    header->setObjectName("header");
    auto* h = new QHBoxLayout(header);
    h->setContentsMargins(16, 10, 16, 10);

    h->addWidget(makeLabel(QString::fromUtf8("⚡  BE-Strom Dashboard"), kAccentBlue, 15, true));
    h->addStretch();
    m_deviceLabel = makeLabel("", kLabel, 9.5);
    m_updatedLabel = makeLabel("", kLabel, 9);
    m_statusLabel = makeLabel("", kDisconnected, 10);
    h->addWidget(m_deviceLabel);
    h->addSpacing(8);
    h->addWidget(m_updatedLabel);
    h->addSpacing(12);
    h->addWidget(m_statusLabel);
    return header;
}

QWidget* DashboardWindow::buildWaitingPage() {
    auto* page = new QWidget;
    page->setObjectName("page");
    auto* v = new QVBoxLayout(page);
    v->addStretch();
    m_waitTitle = makeLabel("", kLabel, 13);
    m_waitDetail = makeLabel("", "#505a78", 10);
    m_waitError = makeLabel("", kWarn, 9);
    m_waitError->setWordWrap(true);
    for (QLabel* l : {m_waitTitle, m_waitDetail, m_waitError}) {
        l->setAlignment(Qt::AlignCenter);
        v->addWidget(l);
    }
    v->addStretch();
    return page;
}

DashboardWindow::MetricRow DashboardWindow::addMetricRow(QWidget* card, const QString& icon, const QString& label) {
    auto* layout = static_cast<QVBoxLayout*>(card->layout());
    auto* row = new QHBoxLayout;
    row->addWidget(makeLabel(icon + " " + label, kLabel, 9.5));
    row->addStretch();
    MetricRow m;
    m.value = makeLabel("—", kGood, 11, true);
    row->addWidget(m.value);
    layout->addLayout(row);
    m.bar = makeBar();
    layout->addWidget(m.bar);
    layout->addSpacing(6);
    return m;
}

QWidget* DashboardWindow::buildDataPage() {
    auto* page = new QWidget;
    page->setObjectName("page");
    auto* v = new QVBoxLayout(page);
    v->setContentsMargins(16, 16, 16, 16);
    v->setSpacing(14);

    // Voltage
    v->addWidget(makeInfoCard(QString::fromUtf8("🔌"), "Mains Voltage", m_voltageValue));

    // Three phase cards
    auto* phases = new QHBoxLayout;
    phases->setSpacing(10);
    for (int i = 0; i < 3; ++i) {
        auto* card = makeCard();
        auto* layout = static_cast<QVBoxLayout*>(card->layout());
        auto* title = new QHBoxLayout;
        title->addWidget(makeLabel(QString::fromUtf8("⚡"), kAccentBlue, 13));
        title->addWidget(makeLabel(QStringLiteral("Phase %1").arg(i + 1), kAccentBlue, 12, true));
        title->addStretch();
        layout->addLayout(title);
        layout->addSpacing(4);
        layout->addWidget(makeSeparator());
        layout->addSpacing(6);
        m_phases[i].current = addMetricRow(card, QString::fromUtf8("〜"), "Current");
        m_phases[i].power = addMetricRow(card, QString::fromUtf8("⚡"), "Power");
        phases->addWidget(card, 1);
    }
    v->addLayout(phases);

    // Total power
    v->addWidget(makeInfoCard(QString::fromUtf8("⚡"), "Total Power (all phases)", m_totalValue));

    // Load balance
    auto* balance = new QVBoxLayout;
    balance->setSpacing(6);
    auto* bars = new QHBoxLayout;
    for (auto& b : m_balance) {
        b = new QProgressBar;
        b->setObjectName("balance");
        b->setRange(0, kBarRange);
        b->setTextVisible(true);
        bars->addWidget(b, 1);
    }
    balance->addLayout(bars);
    balance->addWidget(makeLabel("Load balance across phases", kLabel, 8.5));
    v->addLayout(balance);
    v->addStretch();
    return page;
}

// ── Event handlers ───────────────────────────────────────────────────────────

void DashboardWindow::onConnected() {
    m_connected = true;
    m_lastError.reset();
    refreshStatus();
}

void DashboardWindow::onDisconnected(const QString& error) {
    qWarning("[mqtt] disconnected (%s) — retrying…", qUtf8Printable(error));
    m_connected = false;
    m_lastError = error;
    refreshStatus();
}

void DashboardWindow::onError(const QString& error) {
    qWarning("[mqtt] %s", qUtf8Printable(error));
}

void DashboardWindow::onData(const Reading& r) {
    m_sinceUpdate.start();
    m_pages->setCurrentIndex(1);

    m_deviceLabel->setText(r.device.isEmpty() ? QString() : QString::fromUtf8("🖥  ") + r.device);
    m_voltageValue->setText(fmt(r.voltage.value, 1, r.voltage.unit));

    for (int i = 0; i < 3; ++i) {
        const double fc = fractionOf(r.current[i].value, kMaxCurrentA);
        const double fp = fractionOf(r.power[i].value, kMaxPowerW);
        auto& card = m_phases[i];
        card.current.value->setText(fmt(r.current[i].value, 2, r.current[i].unit));
        setLabelColor(card.current.value, loadColor(fc), 11);
        setBar(card.current.bar, fc, loadColor(fc));
        card.power.value->setText(fmt(r.power[i].value, 2, r.power[i].unit));
        setLabelColor(card.power.value, loadColor(fp), 11);
        setBar(card.power.bar, fp, loadColor(fp));
    }

    const double total = r.power[0].value + r.power[1].value + r.power[2].value;
    m_totalValue->setText(fmt(total, 2, r.power[0].unit));
    setLabelColor(m_totalValue, loadColor(fractionOf(total, kMaxPowerW * 3)), 18);

    const double denom = std::max(total, 1.0);
    for (int i = 0; i < 3; ++i) {
        const double share = r.power[i].value / denom;
        setBar(m_balance[i], std::clamp(share, 0.0, 1.0), loadColor(fractionOf(r.power[i].value, kMaxPowerW)));
        m_balance[i]->setFormat(QStringLiteral("L%1 %2%").arg(i + 1).arg(share * 100.0, 0, 'f', 0));
    }

    refreshStatus();
}

void DashboardWindow::refreshStatus() {
    m_statusLabel->setText(m_connected ? QString::fromUtf8("● Connected") : QString::fromUtf8("● Disconnected"));
    setLabelColor(m_statusLabel, m_connected ? kGood : kDisconnected, 10);

    if (m_sinceUpdate.isValid()) {
        const qint64 secs = m_sinceUpdate.elapsed() / 1000;
        m_updatedLabel->setText(secs == 0 ? QStringLiteral("Updated just now")
                                          : QStringLiteral("Updated %1s ago").arg(secs));
    }

    if (m_connected) {
        m_waitTitle->setText(QString::fromUtf8("⏳  Waiting for data…"));
        m_waitDetail->setText(QStringLiteral("Subscribed to '%1'").arg(m_topic));
    } else {
        m_waitTitle->setText(QString::fromUtf8("🔌  Connecting to MQTT broker…"));
        m_waitDetail->setText(QStringLiteral("%1:%2").arg(m_host).arg(m_port));
    }
    m_waitError->setText(m_lastError ? QString::fromUtf8("⚠  ") + *m_lastError : QString());
}
