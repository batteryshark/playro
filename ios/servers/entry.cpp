// The entry points of one rAthena server built as an iOS framework (RA_EMBEDDED). Compiled once per server with
// RA_ENTRY_NAME=login|char|map; every other symbol of the library stays hidden (exported-symbols list), so the three
// servers' globals (sessions, timers, databases, showmsg) never meet even inside one process.
#include <cstdio>

#include <common/core.hpp>
#include <common/showmsg.hpp>

extern "C" int ra_embedded_call_main(int argc, char** argv);

#define RA_CAT2(a, b, c) a##b##c
#define RA_CAT(a, b, c) RA_CAT2(a, b, c)
#define RA_EXPORT extern "C" __attribute__((visibility("default")))

/// Runs the server on the calling thread until it stops; returns its exit status. log_path (optional): the file
/// its messages are appended to instead of stdout/stderr.
RA_EXPORT int RA_CAT(nostalre_, RA_ENTRY_NAME, _main)(int argc, char** argv, const char* log_path) {
	if (log_path != nullptr && *log_path != '\0') {
		FILE* log = fopen(log_path, "a");
		if (log != nullptr) {
			setvbuf(log, nullptr, _IOLBF, 0);
			ra_embedded_log = log;
		}
	}
	int status = ra_embedded_call_main(argc, argv);
	if (ra_embedded_log != nullptr) {
		fflush(ra_embedded_log);
	}
	return status;
}

/// Asks the running server to stop (as SIGTERM would): its main loop ends, it saves and returns from _main.
RA_EXPORT void RA_CAT(nostalre_, RA_ENTRY_NAME, _shutdown)(void) {
	if (global_core != nullptr) {
		global_core->signal_shutdown();
	}
}

/// Whether the server's main loop is running (initialization done).
RA_EXPORT int RA_CAT(nostalre_, RA_ENTRY_NAME, _running)(void) {
	return global_core != nullptr && global_core->is_running() ? 1 : 0;
}
