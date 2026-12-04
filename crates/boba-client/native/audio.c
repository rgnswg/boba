/* Minimal mono 16-bit audio device shim over vendored miniaudio 0.11.24 (public domain / MIT-0).
 * Everything is static so it never clashes with the miniaudio copy inside static raylib. */
#define MA_API static
#define MA_NO_DECODING
#define MA_NO_ENCODING
#define MA_NO_GENERATION
#define MA_NO_RESOURCE_MANAGER
#define MA_NO_NODE_GRAPH
#define MA_NO_ENGINE
/* The one global miniaudio does not mark MA_API. */
#define ma_atomic_global_lock boba_ma_atomic_global_lock
#define MINIAUDIO_IMPLEMENTATION
#include "miniaudio.h"

typedef void (*boba_audio_cb)(void* user, int16_t* out, const int16_t* in, uint32_t frames);

typedef struct {
    ma_context context;
    ma_device device;
    boba_audio_cb cb;
    void* user;
} boba_audio;

static void boba_audio_data(ma_device* device, void* out, const void* in, ma_uint32 frames) {
    boba_audio* a = (boba_audio*)device->pUserData;
    a->cb(a->user, (int16_t*)out, (const int16_t*)in, frames);
}

/* Writes up to `max` device names (256 bytes each, NUL-terminated). Returns the count. */
int boba_audio_list(int capture, char (*names)[256], int max) {
    ma_context context;
    ma_device_info *playback, *cap;
    ma_uint32 playback_count, capture_count;
    int n = 0;
    if (ma_context_init(NULL, 0, NULL, &context) != MA_SUCCESS) {
        return 0;
    }
    if (ma_context_get_devices(&context, &playback, &playback_count, &cap, &capture_count) == MA_SUCCESS) {
        ma_device_info* list = capture ? cap : playback;
        ma_uint32 count = capture ? capture_count : playback_count;
        for (ma_uint32 i = 0; i < count && n < max; i++) {
            ma_strncpy_s(names[n++], 256, list[i].name, (size_t)-1);
        }
    }
    ma_context_uninit(&context);
    return n;
}

/* Opens (without starting) a microphone or speaker by name. NULL or an unknown name means the
 * system default. Returns NULL on failure. */
boba_audio* boba_audio_open(int capture, const char* name, uint32_t sample_rate, boba_audio_cb cb, void* user) {
    boba_audio* a = (boba_audio*)calloc(1, sizeof(*a));
    if (a == NULL) {
        return NULL;
    }
    if (ma_context_init(NULL, 0, NULL, &a->context) != MA_SUCCESS) {
        free(a);
        return NULL;
    }
    a->cb = cb;
    a->user = user;
    ma_device_config cfg = ma_device_config_init(capture ? ma_device_type_capture : ma_device_type_playback);
    ma_device_info *playback, *cap;
    ma_uint32 playback_count, capture_count;
    ma_device_id id;
    if (name != NULL &&
        ma_context_get_devices(&a->context, &playback, &playback_count, &cap, &capture_count) == MA_SUCCESS) {
        ma_device_info* list = capture ? cap : playback;
        ma_uint32 count = capture ? capture_count : playback_count;
        for (ma_uint32 i = 0; i < count; i++) {
            if (strcmp(list[i].name, name) == 0) {
                id = list[i].id;
                cfg.capture.pDeviceID = capture ? &id : NULL;
                cfg.playback.pDeviceID = capture ? NULL : &id;
                break;
            }
        }
    }
    cfg.capture.format = ma_format_s16;
    cfg.capture.channels = 1;
    cfg.playback.format = ma_format_s16;
    cfg.playback.channels = 1;
    cfg.sampleRate = sample_rate;
    cfg.periodSizeInMilliseconds = 20;
    cfg.dataCallback = boba_audio_data;
    cfg.pUserData = a;
    if (ma_device_init(&a->context, &cfg, &a->device) != MA_SUCCESS) {
        ma_context_uninit(&a->context);
        free(a);
        return NULL;
    }
    return a;
}

int boba_audio_start(boba_audio* a) {
    return ma_device_start(&a->device) == MA_SUCCESS;
}

void boba_audio_stop(boba_audio* a) {
    ma_device_stop(&a->device);
}

void boba_audio_close(boba_audio* a) {
    ma_device_uninit(&a->device);
    ma_context_uninit(&a->context);
    free(a);
}
