# The Android toolchain (sourced by android/*.sh): BUILDING.md "Android".
# Supports macOS (darwin-x86_64 / arm64) and Windows (MINGW64 / MSYS / windows-x86_64).
to_posix_path() {
        local p="$1"
        if command -v cygpath >/dev/null 2>&1; then
                cygpath -u "$p"
        else
                printf '%s\n' "$p"
        fi
}

DEFAULT_SDK="$HOME/AppData/Local/Android/Sdk"
[ -d "$DEFAULT_SDK" ] || DEFAULT_SDK="$HOME/Library/Android/sdk"
ANDROID_HOME_RAW="${ANDROID_HOME:-$DEFAULT_SDK}"
export ANDROID_HOME="$(to_posix_path "$ANDROID_HOME_RAW")"
export ANDROID_API="${ANDROID_API:-31}"          # minSdk: Android 12
export ANDROID_COMPILE_SDK="${ANDROID_COMPILE_SDK:-36}"   # android.jar the Java side compiles against

if [ -z "${ANDROID_NDK_HOME:-}" ]; then
        ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1)"
else
        ANDROID_NDK_HOME="$(to_posix_path "$ANDROID_NDK_HOME")"
fi
export ANDROID_NDK_HOME
[ -d "$ANDROID_NDK_HOME" ] || { echo "no NDK under $ANDROID_HOME/ndk (BUILDING.md, Android)" >&2; exit 1; }

if [ -z "${JAVA_HOME:-}" ]; then
        if [ -d "$HOME/AppData/Local/Java/jdk-21" ]; then
                export JAVA_HOME="$HOME/AppData/Local/Java/jdk-21"
        elif [ -d /opt/homebrew/opt/openjdk@21 ]; then
                export JAVA_HOME=/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home
        fi
else
        export JAVA_HOME="$(to_posix_path "$JAVA_HOME")"
fi

case "$(uname -s)" in
        MINGW*|MSYS*|CYGWIN*) HOST_TAG="windows-x86_64"; EXE=".exe" ;;
        Darwin*)
                if [ "$(uname -m)" = "arm64" ] && [ -d "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-arm64" ]; then
                        HOST_TAG="darwin-arm64"
                else
                        HOST_TAG="darwin-x86_64"
                fi
                EXE="" ;;
        *) HOST_TAG="linux-x86_64"; EXE="" ;;
esac

BUILD_TOOLS="${ANDROID_BUILD_TOOLS:-$(ls -d "$ANDROID_HOME"/build-tools/* 2>/dev/null | sort -V | tail -1)}"
BUILD_TOOLS="$(to_posix_path "$BUILD_TOOLS")"
ANDROID_JAR="$(to_posix_path "$ANDROID_HOME/platforms/android-$ANDROID_COMPILE_SDK/android.jar")"
NDK_BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin"
ANDROID_SYSROOT="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/sysroot"
if [ -f "$NDK_BIN/aarch64-linux-android$ANDROID_API-clang.cmd" ]; then
        CC_ANDROID="$NDK_BIN/aarch64-linux-android$ANDROID_API-clang.cmd"
        CXX_ANDROID="$NDK_BIN/aarch64-linux-android$ANDROID_API-clang++.cmd"
elif [ -f "$NDK_BIN/aarch64-linux-android$ANDROID_API-clang$EXE" ]; then
        CC_ANDROID="$NDK_BIN/aarch64-linux-android$ANDROID_API-clang$EXE"
        CXX_ANDROID="$NDK_BIN/aarch64-linux-android$ANDROID_API-clang++$EXE"
else
        CC_ANDROID="$NDK_BIN/clang$EXE --target=aarch64-linux-android$ANDROID_API"
        CXX_ANDROID="$NDK_BIN/clang++$EXE --target=aarch64-linux-android$ANDROID_API"
fi
NM_ANDROID="$NDK_BIN/llvm-nm$EXE"
STRIP_ANDROID="$NDK_BIN/llvm-strip$EXE"
