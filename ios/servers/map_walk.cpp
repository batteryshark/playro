// d36 (TODO 22, movement spike, mode B): a direction-stream walk. The client says "walk direction d until stopped"
// (nostalre_map_walk, from the host's thread, in-process: no packet), and the map server keeps the character walking
// that way itself: on its own 25 ms timer, whenever the unit's walk target is a cell or less ahead it is moved on to
// AHEAD cells further in the direction, so the walk never stops between targets and the client never asks for a path.
// A diagonal into a wall slides along it (the straight part that is free); a straight wall stops it. -1 stops: the walk
// ends at the cell ahead. Everything runs on the map server's thread, as all of rAthena must. Behind the client's
// NOSTALRE_MOVE_PROTO (the move lab); nothing calls it otherwise.

#include <atomic>

#include <common/core.hpp>
#include <common/showmsg.hpp>
#include <common/timer.hpp>
#include <map/map.hpp>
#include <map/pc.hpp>
#include <map/unit.hpp>

#define RA_EXPORT extern "C" __attribute__((visibility("default")))

// rAthena's directions: 0 north (+y), counter-clockwise
static const int16 WALK_DX[8] = {0, -1, -1, -1, 0, 1, 1, 1};
static const int16 WALK_DY[8] = {1, 1, 0, -1, -1, -1, 0, 1};
// cells the target is kept ahead of the unit
static const int AHEAD = 3;

static std::atomic<int> walk_requested_dir{-2}; // -2 nothing asked yet, -1 stop, -3 end only, 0-7 a direction
static std::atomic<unsigned> walk_seq{0};
static unsigned walk_seen = 0;
static int walk_dir = -1;
static int16 walk_map = -1;
// the client refreshes the direction twice a second; without it for this long the walk stops (a dialog, a lost stop)
static const t_tick WALK_KEEPALIVE = 1500;
static t_tick walk_heard = 0;
static std::atomic<unsigned> walk_retargets{0};

static map_session_data* walk_player() {
	map_session_data* found = nullptr;
	s_mapiterator* iter = mapit_getallusers();
	for (map_session_data* sd = (map_session_data*)mapit_first(iter); mapit_exists(iter); sd = (map_session_data*)mapit_next(iter)) {
		if (sd->state.pc_loaded) {
			found = sd;
			break;
		}
	}
	mapit_free(iter);
	return found;
}

static bool walk_free(int16 m, int16 x, int16 y) {
	return map_getcell(m, x, y, CELL_CHKPASS) != 0;
}

/// The cell up to AHEAD steps from (x, y) in `dir` (sliding a diagonal along a wall); false when not even one step
static bool walk_target(map_session_data* sd, int dir, int16* tx, int16* ty) {
	int16 m = sd->m, x = sd->x, y = sd->y;
	int16 dx = WALK_DX[dir], dy = WALK_DY[dir];
	int steps = 0;
	for (int i = 0; i < AHEAD; i++) {
		int16 nx = x + dx, ny = y + dy;
		bool ok = walk_free(m, nx, ny) && (dx == 0 || dy == 0 || (walk_free(m, nx, y) && walk_free(m, x, ny)));
		if (!ok && dx != 0 && dy != 0) {
			// a diagonal against a wall: the free straight part
			if (walk_free(m, x + dx, y)) {
				nx = x + dx;
				ny = y;
				ok = true;
			} else if (walk_free(m, x, y + dy)) {
				nx = x;
				ny = y + dy;
				ok = true;
			}
		}
		if (!ok)
			break;
		x = nx;
		y = ny;
		steps++;
	}
	*tx = x;
	*ty = y;
	return steps > 0;
}

static void nostalre_walk_step(void) {
	unsigned seq = walk_seq.load();
	map_session_data* sd = nullptr;
	if (seq != walk_seen) {
		walk_seen = seq;
		int dir = walk_requested_dir.load();
		sd = walk_player();
		if (sd == nullptr)
			return;
		if (dir < 0) {
			walk_dir = -1;
			// d37: end only: the client's own move request (its stop cell) ends the walk. Stopping here as well raced
			// it: when this ran after the request, the unit stopped a cell short of where the client drew it
			if (dir == -3)
				return;
			// stop: the walk ends at the cell it is entering (or here)
			unit_data* ud = unit_bl2ud(sd);
			if (ud != nullptr && ud->walktimer != INVALID_TIMER && ud->walkpath.path_pos < ud->walkpath.path_len) {
				int d = ud->walkpath.path[ud->walkpath.path_pos];
				unit_walktoxy(sd, sd->x + WALK_DX[d & 7], sd->y + WALK_DY[d & 7], 0);
			}
			return;
		}
		walk_heard = gettick();
		if (dir == walk_dir && sd->m == walk_map)
			return; // the same direction again: only the keep-alive
		walk_dir = dir;
		walk_map = sd->m;
		// d37: the held direction wins over a repeat attack or its chase (as the client's lock-on cancel does), so
		// an attack target the client let go of can't walk the character back
		unit_stop_attack(sd);
		sd->ud.state.attack_continue = 0;
		int16 tx, ty;
		if (walk_target(sd, dir, &tx, &ty))
			unit_walktoxy(sd, tx, ty, 0);
		walk_retargets++;
		return;
	}
	if (walk_dir < 0)
		return;
	sd = walk_player();
	if (sd == nullptr)
		return;
	// a warp (another map) or no word from the client: the walk ends
	if (sd->m != walk_map || DIFF_TICK(gettick(), walk_heard) > WALK_KEEPALIVE) {
		ShowInfo("nostalRE: direction walk ended (%s)\n", sd->m != walk_map ? "another map" : "no keep-alive");
		walk_dir = -1;
		return;
	}
	unit_data* ud = unit_bl2ud(sd);
	if (ud == nullptr)
		return;
	int16 left = (int16)std::max(abs(ud->to_x - sd->x), abs(ud->to_y - sd->y));
	bool walking = ud->walktimer != INVALID_TIMER;
	if (left <= 1 || !walking) {
		int16 tx, ty;
		if (walk_target(sd, walk_dir, &tx, &ty) && (tx != ud->to_x || ty != ud->to_y || !walking)) {
			unit_walktoxy(sd, tx, ty, 0);
			walk_retargets++;
		}
	}
}

static TIMER_FUNC(nostalre_walk_timer) {
	nostalre_walk_step();
	return 0;
}

static bool walk_timer_added = false;

/// map_save.cpp's tick calls this each loop turn: the timer is added once the server runs
void nostalre_walk_tick(void) {
	// only once the lab asked for a direction walk: a build without the lab never runs the timer
	if (!walk_timer_added && walk_seq.load() != 0 && global_core != nullptr && global_core->is_running()) {
		add_timer_func_list(nostalre_walk_timer, "nostalre_walk_timer");
		add_timer_interval(gettick() + 25, nostalre_walk_timer, 0, 0, 25);
		walk_timer_added = true;
	}
}

/// From the host's thread: walk `dir` (rAthena's 0-7) until told otherwise; -1 stops at the cell ahead, -3 only ends
/// the direction walk (the client sends its stop cell itself). `account_id` is unused (the
/// first online character: the host plays one)
RA_EXPORT void nostalre_map_walk(unsigned account_id, int dir) {
	(void)account_id;
	walk_requested_dir.store(dir == -3 ? -3 : dir < 0 ? -1 : (dir & 7));
	walk_seq++;
}

/// How many times the walk was moved on (the lab's numbers)
RA_EXPORT unsigned nostalre_map_walk_retargets(void) {
	return walk_retargets.load();
}
