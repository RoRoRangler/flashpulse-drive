#import <Foundation/Foundation.h>
extern "C" void start_app(void);
int main(int argc, char *argv[]) {
    @autoreleasepool {
        start_app();
        return 0;
    }
}
