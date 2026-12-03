#include <stdint.h>

extern "C" void log_stdout(void) {}

extern "C" void on_webview_created(void *, void *) {}

extern "C" void register_plugin(void *, void *, void *, void *) {}

// Match the locked Tauri iOS callback ABI.
extern "C" void run_plugin_command(int32_t id, void *, void *, void *,
                                   void (*callback)(int32_t, int32_t, const char *),
                                   void (*)(uint64_t, const char *)) {
    if (callback) {
        callback(id, 0, "\"Plugin unavailable in offline iOS edition\"");
    }
}
