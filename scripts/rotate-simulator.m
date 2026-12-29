// Turns a booted iOS simulator upright or on its side. A simulator that was
// booted from the command line has no window to turn it in, and `simctl` has
// no command for it.
//
// Build:  clang -fobjc-arc -framework Foundation scripts/rotate-simulator.m -o /tmp/rotate
// Use:    /tmp/rotate <udid> <1 upright | 2 upside down | 3 on its right side | 4 on its left side>
//
// It sends the event that the Simulator app sends: a GSEvent "orientation
// changed" to the device's PurpleWorkspacePort, through CoreSimulator. That is
// a private framework of Xcode, so this can stop working with a new Xcode.
// Checked with Xcode 27.3 and iOS 27.2.

#import <Foundation/Foundation.h>
#import <dlfcn.h>
#import <mach/mach.h>
#import <objc/message.h>

int main(int argc, char **argv) {
  @autoreleasepool {
    if (argc != 3) {
      fprintf(stderr, "usage: rotate <udid> <1|2|3|4>\n");
      return 2;
    }
    dlopen("/Library/Developer/PrivateFrameworks/CoreSimulator.framework/CoreSimulator", RTLD_NOW);
    Class Context = NSClassFromString(@"SimServiceContext");
    if (Context == nil) {
      fprintf(stderr, "CoreSimulator is not installed\n");
      return 1;
    }
    NSError *error = nil;
    id context = ((id (*)(id, SEL, id, NSError **))objc_msgSend)(
        Context, NSSelectorFromString(@"sharedServiceContextForDeveloperDir:error:"),
        @"/Applications/Xcode.app/Contents/Developer", &error);
    id set = ((id (*)(id, SEL, NSError **))objc_msgSend)(context, NSSelectorFromString(@"defaultDeviceSetWithError:"), &error);
    NSDictionary *devices = ((id (*)(id, SEL))objc_msgSend)(set, NSSelectorFromString(@"devicesByUDID"));
    id device = devices[[[NSUUID alloc] initWithUUIDString:@(argv[1])]];
    if (device == nil) {
      fprintf(stderr, "no simulator %s\n", argv[1]);
      return 1;
    }
    mach_port_t port = ((mach_port_t (*)(id, SEL, id, NSError **))objc_msgSend)(
        device, NSSelectorFromString(@"lookup:error:"), @"PurpleWorkspacePort", &error);
    if (port == MACH_PORT_NULL) {
      fprintf(stderr, "the simulator is not booted: %s\n", error.localizedDescription.UTF8String);
      return 1;
    }

    // A mach message of 108 bytes, in words of 4.
    uint32_t message[28] = {0};
    message[0] = MACH_MSGH_BITS(MACH_MSG_TYPE_COPY_SEND, 0);
    message[1] = 108;                           // msgh_size
    message[2] = port;                          // msgh_remote_port
    message[5] = 0x7B;                          // msgh_id: a GSEvent
    message[6] = 50 | 0x20000;                  // the event: orientation changed, sent by the host
    message[18] = 4;                            // the size of what follows
    message[19] = (uint32_t)atoi(argv[2]);      // the orientation
    kern_return_t sent = mach_msg((mach_msg_header_t *)message, MACH_SEND_MSG | MACH_SEND_TIMEOUT, 108, 0,
                                  MACH_PORT_NULL, 2000, MACH_PORT_NULL);
    if (sent != KERN_SUCCESS) {
      fprintf(stderr, "not sent: %s\n", mach_error_string(sent));
      return 1;
    }
  }
  return 0;
}
