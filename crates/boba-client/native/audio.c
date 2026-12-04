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
    ma_device device;
    boba_audio_cb cb;
    void* user;
} boba_audio;

static void boba_audio_data(ma_device* device, void* out, const void* in, ma_uint32 frames) {
    boba_audio* a = (boba_audio*)device->pUserData;
    a->cb(a->user, (int16_t*)out, (const int16_t*)in, frames);
}

/* Opens (without starting) the default microphone or speaker. Returns NULL on failure. */
boba_audio* boba_audio_open(int capture, uint32_t sample_rate, boba_audio_cb cb, void* user) {
    boba_audio* a = (boba_audio*)calloc(1, sizeof(*a));
    if (a == NULL) {
        return NULL;
    }
    a->cb = cb;
    a->user = user;
    ma_device_config cfg = ma_device_config_init(capture ? ma_device_type_capture : ma_device_type_playback);
    cfg.capture.format = ma_format_s16;
    cfg.capture.channels = 1;
    cfg.playback.format = ma_format_s16;
    cfg.playback.channels = 1;
    cfg.sampleRate = sample_rate;
    cfg.periodSizeInMilliseconds = 20;
    cfg.dataCallback = boba_audio_data;
    cfg.pUserData = a;
    if (ma_device_init(NULL, &cfg, &a->device) != MA_SUCCESS) {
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
    free(a);
}
