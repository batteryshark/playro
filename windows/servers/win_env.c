// Linked into libnostalre-sqlite.dll (windows/servers/build-servers.sh). rAthena reads RA_SQLITE_DIR and RA_KEEP_CWD
// with the C runtime's getenv(), which on Windows reads the UCRT's own copy of the environment, taken when the process
// started: Rust's std::env::set_var (SetEnvironmentVariableW) never reaches it. The host sets them through this, in
// the same UCRT (ucrtbase.dll) the server DLLs use.
#include <stdlib.h>

__declspec(dllexport) int nostalre_setenv(const char* name, const char* value) {
	return _putenv_s(name, value);
}
