// Taps a booted iOS simulator, holds a finger on it, or presses its home or
// lock button. A simulator that was booted from the command line has no window
// to click in, and `simctl` has no command for it. With this the lock screen,
// the Dynamic Island and the system's own questions can be reached too.
//
// Build:  clang -fobjc-arc -framework Foundation -framework CoreGraphics scripts/tap-simulator.m -o /tmp/tap
// Use:    /tmp/tap <udid> tap <x> <y>
//         /tmp/tap <udid> hold <x> <y>     more than a second: opens the Dynamic Island
//         /tmp/tap <udid> home
//         /tmp/tap <udid> lock             again: the lock screen lights up
//
// `x` and `y` are parts of the screen, from 0 to 1, from the top left. Take a
// screenshot with `xcrun simctl io <udid> screenshot --mask=black <file>`:
// without the mask the Dynamic Island is not in it.
//
// It sends what the Simulator app sends, through CoreSimulator and
// SimulatorKit. Those are private frameworks of Xcode, so this can stop working
// with a new Xcode. Checked with Xcode 27.3 and iOS 27.2.

#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <dlfcn.h>
#import <objc/message.h>

enum { down = 1, up = 2 };

static int usage(void) {
  fprintf(stderr, "usage: tap <udid> tap <x> <y> | hold <x> <y> | home | lock\n");
  return 2;
}

int main(int argc, char **argv) {
  @autoreleasepool {
    if (argc < 3) return usage();
    NSString *what = @(argv[2]);
    BOOL touch = [what isEqual:@"tap"] || [what isEqual:@"hold"];
    BOOL press = [what isEqual:@"home"] || [what isEqual:@"lock"];
    if (!(touch && argc == 5) && !(press && argc == 3)) return usage();

    dlopen("/Library/Developer/PrivateFrameworks/CoreSimulator.framework/CoreSimulator", RTLD_NOW);
    void *kit = dlopen("/Applications/Xcode.app/Contents/SharedFrameworks/SimulatorKit.framework/SimulatorKit", RTLD_NOW);
    Class Context = NSClassFromString(@"SimServiceContext");
    Class Client = NSClassFromString(@"SimulatorKit.SimDeviceLegacyHIDClient");
    void *(*button)(int, int, int) = kit ? dlsym(kit, "IndigoHIDMessageForButton") : NULL;
    void *(*finger)(CGPoint *, CGPoint *, int, int, double, double, int) =
        kit ? dlsym(kit, "IndigoHIDMessageForMouseNSEvent") : NULL;
    if (Context == nil || Client == nil || button == NULL || finger == NULL) {
      fprintf(stderr, "this Xcode has no SimulatorKit that this knows\n");
      return 1;
    }

    NSError *error = nil;
    id context = ((id (*)(id, SEL, id, NSError **))objc_msgSend)(
        Context, NSSelectorFromString(@"sharedServiceContextForDeveloperDir:error:"),
        @"/Applications/Xcode.app/Contents/Developer", &error);
    id set = ((id (*)(id, SEL, NSError **))objc_msgSend)(context, NSSelectorFromString(@"defaultDeviceSetWithError:"), &error);
    NSDictionary *devices = ((id (*)(id, SEL))objc_msgSend)(set, NSSelectorFromString(@"devicesByUDID"));
    NSUUID *udid = [[NSUUID alloc] initWithUUIDString:@(argv[1])];
    id device = udid == nil ? nil : devices[udid];
    if (device == nil) {
      fprintf(stderr, "no simulator %s\n", argv[1]);
      return 1;
    }
    id client = ((id (*)(id, SEL, id, NSError **))objc_msgSend)(
        [Client alloc], NSSelectorFromString(@"initWithDevice:error:"), device, &error);
    if (client == nil) {
      fprintf(stderr, "the simulator is not booted: %s\n", error.localizedDescription.UTF8String);
      return 1;
    }
    void (^send)(void *) = ^(void *message) {
      ((void (*)(id, SEL, void *, BOOL, id, id))objc_msgSend)(
          client, NSSelectorFromString(@"sendWithMessage:freeWhenDone:completionQueue:completion:"), message, YES, nil, nil);
    };

    if (touch) {
      CGPoint at = {atof(argv[3]), atof(argv[4])};
      // The screen is 1 by 1, so a point is a part of it.
      send(finger(&at, NULL, 0x32, down, 1.0, 1.0, 0));
      usleep([what isEqual:@"hold"] ? 1200000 : 80000);
      send(finger(&at, NULL, 0x32, up, 1.0, 1.0, 0));
    } else {
      int which = [what isEqual:@"lock"] ? 1 : 0;
      send(button(which, down, 0x33));
      usleep(100000);
      send(button(which, up, 0x33));
    }
    // It is sent on another thread. Leave it the time.
    usleep(500000);
  }
  return 0;
}
