// The map server's save on request (NostalreMap.framework only): iOS may end a backgrounded app without a word, so
// when the app leaves the screen the host asks the map server to send every online character to the char server
// now, as its autosave (pc.cpp pc_autosave) does one at a time. The request is a counter the host bumps from its
// thread; the save itself runs on the map server's thread (ra_embedded_tick, upstream core.cpp under RA_EMBEDDED),
// as all of rAthena must. Compiled with the map server's own flags (build-servers.sh: its CMake flags.make), so its
// structures are laid out as the server's.
#include <atomic>

#include <common/core.hpp>
#include <common/showmsg.hpp>
#include <common/socket.hpp>
#include <common/timer.hpp>
#include <map/chrif.hpp>
#include <map/map.hpp>
#include <map/pc.hpp>

#define RA_EXPORT extern "C" __attribute__((visibility("default")))

// d26: the gear comparison's requests are carried out on the same turns (map_compare.cpp)
void nostalre_compare_tick(void);
// d36: the move lab's direction-stream walk (map_walk.cpp) adds its timer from here
void nostalre_walk_tick(void);

static std::atomic<unsigned> save_requested{0};
static std::atomic<unsigned> save_done{0};
static std::atomic<int> save_count{0};

static void nostalre_save_tick(void) {
	unsigned wanted = save_requested.load();
	if (wanted == save_done.load())
		return;
	int count = 0;
	s_mapiterator* iter = mapit_getallusers();
	for (map_session_data* sd = (map_session_data*)mapit_first(iter); mapit_exists(iter); sd = (map_session_data*)mapit_next(iter)) {
		if (!sd->state.pc_loaded) // its data is not all loaded yet: nothing to save
			continue;
		chrif_save(sd, CSAVE_INVENTORY | CSAVE_CART);
		count++;
	}
	mapit_free(iter);
	flush_fifos(); // to the char server now, not at the next turn of the loop
	ShowStatus("nostalRE: saved %d online character(s) (request %u)\n", count, wanted);
	save_count.store(count);
	save_done.store(wanted);
}

// The map server's loop waits in select() until its next timer is due (up to a second): a request could wait that
// long, while iOS may suspend a backgrounded app within it. A timer every 100 ms keeps the loop turning that
// often; it also looks for a request itself.
static TIMER_FUNC(nostalre_save_timer) {
	nostalre_save_tick();
	nostalre_compare_tick();
	return 0;
}

static void nostalre_tick(void) {
	static bool timer_added = false;
	if (!timer_added && global_core != nullptr && global_core->is_running()) {
		add_timer_func_list(nostalre_save_timer, "nostalre_save_timer");
		add_timer_interval(gettick() + 100, nostalre_save_timer, 0, 0, 100);
		timer_added = true;
	}
	nostalre_save_tick();
	nostalre_compare_tick();
	nostalre_walk_tick();
}

// installed before the server starts: the pointer is zero-initialized, this runs at the library's load
static const bool nostalre_save_installed = (ra_embedded_tick = nostalre_tick, true);

/// Asks the map server to save every online character; returns the request's number (see nostalre_map_saved)
RA_EXPORT unsigned nostalre_map_save_all(void) {
	return save_requested.fetch_add(1) + 1;
}

/// The last request the map server carried out (its characters sent to the char server); how many in *count
RA_EXPORT unsigned nostalre_map_saved(int* count) {
	if (count != nullptr)
		*count = save_count.load();
	return save_done.load();
}
