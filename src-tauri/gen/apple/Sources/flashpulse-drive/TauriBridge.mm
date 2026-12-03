#import <UIKit/UIKit.h>
#import <WebKit/WebKit.h>
#include <stdint.h>

extern "C" void log_stdout(void) {}

extern "C" void on_webview_created(void *rawWebView, void *rawViewController) {
    WKWebView *wv = (__bridge WKWebView *)rawWebView;
    UIViewController *vc = (__bridge UIViewController *)rawViewController;
    UIColor *bg = [UIColor colorWithRed:13.0 / 255.0
                                  green:17.0 / 255.0
                                   blue:26.0 / 255.0
                                  alpha:1.0];
    if (vc.view) {
        vc.view.backgroundColor = bg;
    }
    if (wv) {
        wv.opaque = NO;
        wv.backgroundColor = bg;
        wv.scrollView.backgroundColor = bg;
    }
}

extern "C" void register_plugin(void *, void *, void *, void *) {}

// Match the locked Tauri iOS callback ABI.
extern "C" void run_plugin_command(int32_t id, void *, void *, void *,
                                   void (*callback)(int32_t, int32_t, const char *),
                                   void (*)(uint64_t, const char *)) {
    if (callback) {
        callback(id, 0, "\"Plugin unavailable in offline iOS edition\"");
    }
}
