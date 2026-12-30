// Minimal C++ consumer of be-strom-mqtt-sub.
//
// Build (MSVC, from be-strom-mqtt-sub/):
//   cargo build --release
//   cl /EHsc /std:c++17 /I include examples\cpp\main.cpp ^
//      target\release\be_strom_mqtt_sub.lib bcrypt.lib advapi32.lib ntdll.lib userenv.lib ws2_32.lib dbghelp.lib synchronization.lib

#include "be_strom_mqtt_sub.h"

#include <chrono>
#include <cstdio>
#include <thread>

static void on_event(const bestrom_event* ev, void* /*user_data*/) {
    switch (ev->kind) {
    case BESTROM_EVENT_CONNECTED:
        std::printf("connected\n");
        break;
    case BESTROM_EVENT_DISCONNECTED:
        std::printf("disconnected: %s\n", ev->message);
        break;
    case BESTROM_EVENT_ERROR:
        std::printf("error: %s\n", ev->message);
        break;
    case BESTROM_EVENT_DATA: {
        const bestrom_device_data* d = ev->data;
        std::printf("%s: U=%.1f %s  P=%.0f/%.0f/%.0f %s\n", d->device,
                    d->voltage.value, d->voltage.unit,
                    d->power_1.value, d->power_2.value, d->power_3.value, d->power_1.unit);
        break;
    }
    }
}

int main() {
    bestrom_subscriber* sub =
        bestrom_subscriber_start(nullptr, 0, nullptr, "be-strom-cpp-example", on_event, nullptr);
    if (!sub) return 1;

    std::this_thread::sleep_for(std::chrono::seconds(30));
    bestrom_subscriber_stop(sub);
    return 0;
}
