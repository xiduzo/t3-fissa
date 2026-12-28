# Links crates/fissa-mobile into the app. There is no checked-in binary:
# every Xcode build runs cargo for the SDK it builds for.
Pod::Spec.new do |s|
  s.name           = 'FissaNode'
  s.version        = '1.0.0'
  s.summary        = "The app's door to the Fissa node"
  s.description    = 'Links crates/fissa-mobile: the party model, sync between devices and the Spotify player.'
  s.author         = 'Fissa'
  s.homepage       = 'https://github.com/xiduzo/t3-fissa'
  s.license        = { type: 'MIT' }
  s.platforms      = { ios: '15.1' }
  s.source         = { git: '' }
  s.static_framework = true

  s.dependency 'ExpoModulesCore'

  s.source_files = '**/*.{swift,h}'

  # No input or output files on purpose: cargo decides what is stale. With
  # them declared, Xcode can skip the phase and link an old library.
  s.script_phase = {
    :name => 'Build fissa-mobile',
    :execution_position => :before_compile,
    :always_out_of_date => '1',
    :script => <<~SH
      set -euo pipefail
      CRATE="$PODS_TARGET_SRCROOT/../../../../../crates/fissa-mobile"
      [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
      if ! command -v cargo >/dev/null; then
        echo "error: fissa-node needs a Rust toolchain. Install rustup, then:" >&2
        echo "       rustup target add aarch64-apple-ios aarch64-apple-ios-sim" >&2
        exit 1
      fi
      if [ "$PLATFORM_NAME" = "iphonesimulator" ]; then TARGET=aarch64-apple-ios-sim
      else TARGET=aarch64-apple-ios; fi
      if [ "$CONFIGURATION" = "Debug" ]; then PROFILE=""; BUILT=debug
      else PROFILE="--release"; BUILT=release; fi
      # `cargo rustc --crate-type staticlib`, not `cargo build`: the crate is
      # also a cdylib for Android, and that one does not link for iOS.
      cargo rustc --manifest-path "$CRATE/Cargo.toml" --target "$TARGET" $PROFILE \
        --crate-type staticlib
      mkdir -p "$BUILT_PRODUCTS_DIR"
      cp "$CRATE/target/$TARGET/$BUILT/libfissa_mobile.a" "$BUILT_PRODUCTS_DIR/libfissa_mobile.a"
    SH
  }

  s.pod_target_xcconfig = {
    'SWIFT_INCLUDE_PATHS' => '$(PODS_TARGET_SRCROOT)',
  }
  s.user_target_xcconfig = {
    'SWIFT_INCLUDE_PATHS' => '$(inherited) "$(PODS_ROOT)/../../modules/fissa-node/ios"',
    'LIBRARY_SEARCH_PATHS' => '"$(PODS_CONFIGURATION_BUILD_DIR)/FissaNode"',
    # resolv: the network stack looks up names through it.
    # SystemConfiguration: iroh watches the phone's network interfaces with it.
    'OTHER_LDFLAGS' => '-lfissa_mobile -lresolv -framework SystemConfiguration',
  }
end
