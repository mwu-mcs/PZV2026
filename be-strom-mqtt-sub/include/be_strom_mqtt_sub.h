/*
 * be_strom_mqtt_sub.h — C API for the be-strom-mqtt-sub Rust crate.
 *
 * Link against be_strom_mqtt_sub.lib (static; on Windows also link
 * bcrypt advapi32 kernel32 ntdll userenv ws2_32 dbghelp synchronization) or be_strom_mqtt_sub.dll.lib (dynamic).
 *
 * The callback is invoked on a background thread owned by the subscriber.
 * All pointers inside a bestrom_event are only valid for the duration of
 * the callback — copy what you need.
 */
#ifndef BE_STROM_MQTT_SUB_H
#define BE_STROM_MQTT_SUB_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum bestrom_event_kind {
    BESTROM_EVENT_CONNECTED    = 0, /* connected and subscribed            */
    BESTROM_EVENT_DISCONNECTED = 1, /* connection lost, will retry; message set */
    BESTROM_EVENT_DATA         = 2, /* data set                            */
    BESTROM_EVENT_ERROR        = 3  /* non-fatal error; message set        */
} bestrom_event_kind;

typedef struct bestrom_qty {
    double      value;
    const char* unit;
} bestrom_qty;

typedef struct bestrom_device_data {
    const char* device;
    bestrom_qty voltage;
    bestrom_qty current_1;
    bestrom_qty current_2;
    bestrom_qty current_3;
    bestrom_qty power_1;
    bestrom_qty power_2;
    bestrom_qty power_3;
} bestrom_device_data;

typedef struct bestrom_event {
    bestrom_event_kind          kind;
    const bestrom_device_data*  data;    /* non-NULL only for DATA               */
    const char*                 message; /* non-NULL for DISCONNECTED and ERROR  */
} bestrom_event;

typedef void (*bestrom_callback)(const bestrom_event* event, void* user_data);

typedef struct bestrom_subscriber bestrom_subscriber;

/*
 * Start a subscriber. NULL strings / port 0 select defaults
 * ("localhost", 1883, "be-strom/data", "be-strom-mqtt-sub").
 * Returns NULL on failure (e.g. callback is NULL).
 */
bestrom_subscriber* bestrom_subscriber_start(const char* host,
                                             uint16_t port,
                                             const char* topic,
                                             const char* client_id,
                                             bestrom_callback callback,
                                             void* user_data);

/*
 * Stop the subscriber, join its thread and free the handle.
 * After return, the callback will not be called again.
 * Must NOT be called from inside the callback. NULL is ignored.
 */
void bestrom_subscriber_stop(bestrom_subscriber* sub);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* BE_STROM_MQTT_SUB_H */
