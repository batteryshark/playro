/* Forced into every C file the cc crate builds for iOS (TARGET_CFLAGS in ios/scripts/build-client.sh).
 * mlua's vendored Lua 5.1 (lua-src) calls system() for os.execute, which iOS's SDK marks unavailable: there it
 * reports "no shell" (os.execute() == 0), as C allows, and runs nothing. */
#ifndef NOSTALRE_IOS_C_COMPAT_H
#define NOSTALRE_IOS_C_COMPAT_H
/* d31: not in assembly (ring's .S files get TARGET_CFLAGS too) */
#ifndef __ASSEMBLER__
#include <stdlib.h>
#define system(command) ((command) == NULL ? 0 : -1)
#endif
#endif
