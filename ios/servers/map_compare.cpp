// d26 (TODO 14, gear comparison, part b): the character's totals with an item hypothetically equipped, worked
// out by rAthena's own status calculation (status_calc_pc) and nothing changed. NostalreMap.framework only,
// compiled with the map server's flags like map_save.cpp.
//
// The host hands a request from its thread (nostalre_map_compare); the map server's thread carries it out on its
// next loop turn (nostalre_compare_tick, called from map_save.cpp's tick and its 100 ms timer):
//   1. the item goes into a free inventory slot (or its own slot when it is in the bag), the items in the slots
//      it takes are marked unworn, the equip index and weapon types are set as pc_equipitem would set them;
//   2. status_calc_pc, then the totals the status window shows (clif_updatestatus's values) are read;
//   3. everything is put back as it was and status_calc_pc runs again; HP/SP/AP are restored.
// While it runs the character's socket is fd 0 (rAthena's null session, which drops what is written to it), so no
// packet reaches the client; nothing is saved (no dirty flag is set, no chrif call). The totals after step 3 are
// checked against the ones before step 1 and any difference is logged.
#include <array>
#include <atomic>
#include <cstring>
#include <mutex>

#include <common/core.hpp>
#include <common/showmsg.hpp>
#include <common/socket.hpp>
#include <map/clif.hpp>
#include <map/itemdb.hpp>
#include <map/map.hpp>
#include <map/mob.hpp>
#include <map/battle.hpp>
#include <map/pc.hpp>
#include <map/status.hpp>

#define RA_EXPORT extern "C" __attribute__((visibility("default")))

// pc.cpp's, not in pc.hpp
void pc_calcweapontype(map_session_data* sd);

extern "C" {
struct nostalre_compare_req {
	uint32_t char_id;  // 0: the first online character
	uint32_t nameid;
	int32_t refine;
	uint32_t cards[4];
	int32_t inv_index; // the inventory index as the client numbers it (server index + 2), -1: not in the bag
	uint32_t req_pos;  // 0: where the game would put it
};

struct nostalre_totals {
	int32_t atk1, atk2, matk1, matk2, def1, def2, mdef1, mdef2;
	int32_t hit, flee1, flee2, cri, amotion, max_hp, max_sp;
	int32_t stats[6];
};

// d27 (TODO 15b): what the targeted monster is and how the character's attack meets it
struct nostalre_matchup_res {
	int32_t status; // 0 done, 1 no character, 2 no such monster
	int32_t mob_id, level, def_ele, ele_lv, race, size, boss;
	int32_t atk_ele;   // the attack's element (the weapon's, an endow's, the arrow's)
	int32_t attr_rate; // attr_fix (elemental_attribute_db) for atk_ele against def_ele at ele_lv, percent
	int32_t size_rate; // the weapon's size modifier against its size, percent
	int32_t weapon;    // weapon_type (W_*)
	int32_t hp, max_hp; // d27c: its HP now (the frame's numbers before a ZC_HP_INFO came)
};

// d27 (TODO 15c): the totals with a stat raised
struct nostalre_stat_res {
	int32_t status; // 0 done, 1 no character, 2 past the stat's cap
	int32_t cost;   // status points it would take
};

struct nostalre_compare_res {
	int32_t status; // 0 done, 1 no character, 2 not equipment, 3 no free inventory slot, 4 unknown item
	uint32_t pos;
	int32_t equip_ok;
	uint32_t why; // 1 level, 2 gender, 4 job/class, 8 other
	uint32_t replaced[4];
	nostalre_totals before;
	nostalre_totals after;
};
}

static std::mutex lock;
static nostalre_compare_req request{};
static unsigned requested = 0; // the latest request's ticket
static unsigned done = 0;      // the latest ticket carried out
static nostalre_compare_res answer{};
static int32_t matchup_gid = 0;
static unsigned matchup_requested = 0, matchup_done = 0;
static nostalre_matchup_res matchup_answer{};
static int32_t stat_index = 0, stat_n = 0;
static unsigned stat_requested = 0, stat_done = 0;
static nostalre_stat_res stat_answer{};
static nostalre_totals stat_before{}, stat_after{};
// d28: the Auto-loot setting: the autoloot rate (1/100 %) the character should have; -1 none asked
static std::atomic<int32_t> want_autoloot{-1};
/// mG: auto-loot's filter: rAthena's autoloottype bits and @alootid list, kept on the character like the rate
static std::mutex aloot_lock;
static bool aloot_set = false;
static uint16 aloot_types = 0;
static t_itemid aloot_ids[AUTOLOOTITEM_SIZE] = {};

static nostalre_totals totals_of(map_session_data* sd) {
	nostalre_totals t{};
	status_data* st = &sd->battle_status;
	t.atk1 = pc_leftside_atk(sd);
	t.atk2 = pc_rightside_atk(sd);
	t.matk1 = pc_rightside_matk(sd);
	t.matk2 = pc_leftside_matk(sd);
	t.def1 = pc_leftside_def(sd);
	t.def2 = pc_rightside_def(sd);
	t.mdef1 = pc_leftside_mdef(sd);
	t.mdef2 = pc_rightside_mdef(sd);
	t.hit = st->hit;
	t.flee1 = st->flee;
	t.flee2 = st->flee2 / 10;
	t.cri = st->cri / 10;
	t.amotion = st->amotion;
	t.max_hp = (int32_t)st->max_hp;
	t.max_sp = (int32_t)st->max_sp;
	t.stats[0] = st->str;
	t.stats[1] = st->agi;
	t.stats[2] = st->vit;
	t.stats[3] = st->int_;
	t.stats[4] = st->dex;
	t.stats[5] = st->luk;
	return t;
}

static map_session_data* find_character(uint32_t char_id) {
	if (char_id != 0) {
		map_session_data* sd = map_charid2sd(char_id);
		return sd != nullptr && sd->state.pc_loaded ? sd : nullptr;
	}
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

/// pc_equipitem's choice of slots for an item that may go in either of two
static int32_t place(map_session_data* sd, const item_data* id, int32_t n, int32_t pos, uint32_t req_pos) {
	int32_t req = req_pos != 0 ? (int32_t)req_pos : pos;
	if (pos == EQP_ACC) {
		int32_t p = req & EQP_ACC;
		if (p == 0 || p == EQP_ACC)
			p = (sd->equip_index[EQI_ACC_R] >= 0 && sd->equip_index[EQI_ACC_L] < 0) ? EQP_ACC_L : EQP_ACC_R;
		for (int32_t i = 0; i < id->slots && i < MAX_SLOTS; i++) {
			t_itemid card = sd->inventory.u.items_inventory[n].card[i];
			if (card == 0)
				continue;
			std::shared_ptr<item_data> cd = item_db.find(card);
			if (cd && (cd->equip == EQP_ACC_L || cd->equip == EQP_ACC_R)) {
				p = cd->equip;
				break;
			}
		}
		return p;
	}
	if (pos == EQP_ARMS && id->equip == EQP_HAND_R) {
		int32_t p = req & EQP_ARMS;
		if (p == 0 || p == EQP_ARMS)
			p = (sd->equip_index[EQI_HAND_R] >= 0 && sd->equip_index[EQI_HAND_L] < 0) ? EQP_HAND_L : EQP_HAND_R;
		return p;
	}
	if (pos == EQP_SHADOW_ACC) {
		int32_t p = req & EQP_SHADOW_ACC;
		if (p == 0 || p == EQP_SHADOW_ACC)
			p = (sd->equip_index[EQI_SHADOW_ACC_L] >= 0 && sd->equip_index[EQI_SHADOW_ACC_R] < 0) ? EQP_SHADOW_ACC_R : EQP_SHADOW_ACC_L;
		return p;
	}
	if (pos == EQP_SHADOW_ARMS && id->equip == EQP_SHADOW_WEAPON) {
		int32_t p = req & EQP_SHADOW_ARMS;
		if (p == 0 || p == EQP_SHADOW_ARMS)
			p = sd->equip_index[EQI_SHADOW_WEAPON] >= 0 ? EQP_SHADOW_SHIELD : EQP_SHADOW_WEAPON;
		return p;
	}
	return pos;
}

static void compare(const nostalre_compare_req& rq, nostalre_compare_res& res) {
	res = {};
	map_session_data* sd = find_character(rq.char_id);
	if (sd == nullptr) {
		res.status = 1;
		return;
	}
	if (!item_db.exists(rq.nameid)) {
		res.status = 4;
		return;
	}
	res.before = totals_of(sd);

	// the slot it is looked at in: its own in the bag, else a free one
	int32_t n = -1;
	bool temp = false;
	int32_t own = rq.inv_index >= 2 ? rq.inv_index - 2 : -1;
	if (own >= 0 && own < MAX_INVENTORY && sd->inventory.u.items_inventory[own].nameid == rq.nameid
		&& sd->inventory.u.items_inventory[own].equip == 0) {
		n = own;
	} else {
		for (int32_t i = 0; i < MAX_INVENTORY; i++) {
			if (sd->inventory.u.items_inventory[i].nameid == 0) {
				n = i;
				break;
			}
		}
		if (n < 0) {
			res.status = 3;
			return;
		}
		temp = true;
		item& it = sd->inventory.u.items_inventory[n];
		memset(&it, 0, sizeof(it));
		it.nameid = rq.nameid;
		it.amount = 1;
		it.identify = 1;
		it.refine = (char)rq.refine;
		for (int32_t i = 0; i < MAX_SLOTS && i < 4; i++)
			it.card[i] = rq.cards[i];
		sd->inventory_data[n] = itemdb_search(rq.nameid);
	}
	item_data* id = sd->inventory_data[n];
	int32_t fd = sd->fd;
	sd->fd = 0; // the null session: nothing reaches the client from here on

	int32_t pos = pc_equippoint(sd, n);
	if (pos == 0) {
		res.status = 2;
	} else {
		uint8 ok = pc_isequip(sd, n);
		res.equip_ok = ok == ITEM_EQUIP_ACK_OK;
		if (!res.equip_ok) {
			if ((id->elv && sd->status.base_level < (uint32)id->elv) || (id->elvmax && sd->status.base_level > (uint32)id->elvmax))
				res.why |= 1;
			if (id->sex != SEX_BOTH && sd->status.sex != id->sex)
				res.why |= 2;
			// the job (or the map): asked again with the level and gender it wants, put back at once
			auto level = sd->status.base_level;
			auto sex = sd->status.sex;
			if (id->elv && sd->status.base_level < (uint32)id->elv)
				sd->status.base_level = id->elv;
			if (id->elvmax && sd->status.base_level > (uint32)id->elvmax)
				sd->status.base_level = id->elvmax;
			if (id->sex != SEX_BOTH)
				sd->status.sex = id->sex;
			if (pc_isequip(sd, n) != ITEM_EQUIP_ACK_OK)
				res.why |= itemdb_isNoEquip(id, sd->m) ? 8 : 4;
			sd->status.base_level = level;
			sd->status.sex = sex;
		}
		pos = place(sd, id, n, pos, rq.req_pos);
		res.pos = (uint32_t)pos;

		// what changes, to put back
		int16 equip_index[EQI_MAX];
		memcpy(equip_index, sd->equip_index, sizeof(equip_index));
		int32_t weapontype1 = sd->weapontype1, weapontype2 = sd->weapontype2;
		int32_t weapon = sd->status.weapon, shield = sd->status.shield;
		struct { int32_t index; uint32 equip; } off[EQI_MAX];
		int32_t offs = 0;

		// 1. what is worn in those slots comes off (all of each item, as pc_unequipitem does)
		for (int32_t i = 0; i < EQI_MAX; i++) {
			if (!(pos & equip_bitmask[i]) || sd->equip_index[i] < 0)
				continue;
			int32_t k = sd->equip_index[i];
			if (k == n)
				continue;
			bool seen = false;
			for (int32_t j = 0; j < offs; j++)
				seen |= off[j].index == k;
			if (seen)
				continue;
			uint32 worn = sd->inventory.u.items_inventory[k].equip;
			off[offs].index = k;
			off[offs].equip = worn;
			if (offs < 4)
				res.replaced[offs] = sd->inventory.u.items_inventory[k].nameid;
			offs++;
			for (int32_t j = 0; j < EQI_MAX; j++)
				if (sd->equip_index[j] == k)
					sd->equip_index[j] = -1;
			if (worn & EQP_HAND_R)
				sd->weapontype1 = W_FIST;
			if (worn & EQP_HAND_L) {
				sd->weapontype2 = W_FIST;
				sd->status.shield = 0;
			}
			sd->inventory.u.items_inventory[k].equip = 0;
		}
		// ... and it goes on
		for (int32_t i = 0; i < EQI_MAX; i++)
			if (pos & equip_bitmask[i])
				sd->equip_index[i] = n;
		sd->inventory.u.items_inventory[n].equip = pos;
		if (pos & EQP_HAND_R)
			sd->weapontype1 = id->subtype;
		if (pos & EQP_HAND_L) {
			if (id->type == IT_WEAPON) {
				sd->status.shield = W_FIST;
				sd->weapontype2 = id->subtype;
			} else if (id->type == IT_ARMOR) {
				sd->status.shield = id->look;
				sd->weapontype2 = W_FIST;
			}
		}
		pc_calcweapontype(sd);

		// 2. the server's own calculation
		status_calc_pc(sd, SCO_FORCE);
		res.after = totals_of(sd);

		// 3. all back
		sd->inventory.u.items_inventory[n].equip = 0;
		for (int32_t j = 0; j < offs; j++)
			sd->inventory.u.items_inventory[off[j].index].equip = off[j].equip;
		memcpy(sd->equip_index, equip_index, sizeof(equip_index));
		sd->weapontype1 = weapontype1;
		sd->weapontype2 = weapontype2;
		sd->status.weapon = weapon;
		sd->status.shield = shield;
	}
	if (temp) {
		memset(&sd->inventory.u.items_inventory[n], 0, sizeof(item));
		sd->inventory_data[n] = nullptr;
	}
	status_calc_pc(sd, SCO_FORCE);
	sd->fd = fd;
	nostalre_totals back = totals_of(sd);
	if (memcmp(&back, &res.before, sizeof(back)) != 0)
		ShowWarning("nostalRE: compare %u: the totals after putting back differ from before (ATK %d+%d vs %d+%d, MaxHP %d vs %d)\n",
			rq.nameid, back.atk1, back.atk2, res.before.atk1, res.before.atk2, back.max_hp, res.before.max_hp);
}

// HP/SP are kept outside compare() so the early returns stay simple
static void compare_keeping_hp(const nostalre_compare_req& rq, nostalre_compare_res& res) {
	map_session_data* sd = find_character(rq.char_id);
	uint32 hp = 0, sp = 0, ap = 0, shp = 0, ssp = 0;
	if (sd != nullptr) {
		hp = sd->battle_status.hp;
		sp = sd->battle_status.sp;
		ap = sd->battle_status.ap;
		shp = sd->status.hp;
		ssp = sd->status.sp;
	}
	compare(rq, res);
	if (sd != nullptr) {
		sd->battle_status.hp = hp;
		sd->battle_status.sp = sp;
		sd->battle_status.ap = ap;
		sd->status.hp = shp;
		sd->status.sp = ssp;
	}
}

static void matchup(int32_t gid, nostalre_matchup_res& res) {
	res = {};
	map_session_data* sd = find_character(0);
	if (sd == nullptr) {
		res.status = 1;
		return;
	}
	mob_data* md = map_id2md(gid);
	if (md == nullptr) {
		res.status = 2;
		return;
	}
	status_data* ms = status_get_status_data(*md);
	res.mob_id = md->mob_id;
	res.level = md->level;
	res.def_ele = ms->def_ele;
	res.ele_lv = ms->ele_lv;
	res.race = ms->race;
	res.size = ms->size;
	res.boss = ms->class_ == CLASS_BOSS;
	status_data* st = &sd->battle_status;
	int32_t ele = st->rhw.ele;
	res.weapon = sd->weapontype1;
	bool ranged = sd->weapontype1 == W_BOW || (sd->weapontype1 >= W_REVOLVER && sd->weapontype1 <= W_GRENADE);
	if (ranged && sd->bonus.arrow_ele)
		ele = sd->bonus.arrow_ele;
	res.atk_ele = ele;
	res.attr_rate = (CHK_ELEMENT(ele) && CHK_ELEMENT(ms->def_ele) && CHK_ELEMENT_LEVEL(ms->ele_lv))
		? elemental_attribute_db.getAttribute(ms->ele_lv, ele, ms->def_ele) : 100;
	res.size_rate = sd->special_state.no_sizefix || ms->size >= SZ_ALL ? 100 : sd->right_weapon.atkmods[ms->size];
	res.hp = (int32_t)ms->hp;
	res.max_hp = (int32_t)ms->max_hp;
}

/// The character's totals with stat `i` (STR to LUK) raised by `n`, rAthena's calculation, all put back
static void stat_preview(int32_t i, int32_t n, nostalre_stat_res& res, nostalre_totals& before, nostalre_totals& after) {
	res = {};
	map_session_data* sd = find_character(0);
	if (sd == nullptr || i < 0 || i > 5) {
		res.status = 1;
		return;
	}
	std::array<decltype(&sd->status.str), 6> stats{&sd->status.str, &sd->status.agi, &sd->status.vit, &sd->status.int_, &sd->status.dex, &sd->status.luk};
	auto* v = stats[i];
	before = totals_of(sd);
	int32_t cost = pc_need_status_point(sd, SP_STR + i, n);
	if (cost < 0 || *v + n > pc_maxparameter(sd, (e_params)i)) {
		res.status = 2;
		after = before;
		return;
	}
	res.cost = cost;
	uint32 hp = sd->battle_status.hp, sp = sd->battle_status.sp, ap = sd->battle_status.ap;
	uint32 shp = sd->status.hp, ssp = sd->status.sp;
	auto old = *v;
	int32_t fd = sd->fd;
	sd->fd = 0; // the null session: nothing reaches the client
	*v = old + n;
	status_calc_pc(sd, SCO_FORCE);
	after = totals_of(sd);
	*v = old;
	status_calc_pc(sd, SCO_FORCE);
	sd->fd = fd;
	sd->battle_status.hp = hp;
	sd->battle_status.sp = sp;
	sd->battle_status.ap = ap;
	sd->status.hp = shp;
	sd->status.sp = ssp;
	nostalre_totals back = totals_of(sd);
	if (memcmp(&back, &before, sizeof(back)) != 0)
		ShowWarning("nostalRE: stat preview %d+%d: the totals after putting back differ from before\n", i, n);
}

/// On the map server's thread (map_save.cpp's tick and timer)
void nostalre_compare_tick(void) {
	// d28: the Auto-loot setting, kept on the character (rAthena resets it at each login)
	if (int32_t want = want_autoloot.load(); want >= 0) {
		if (map_session_data* sd = find_character(0); sd != nullptr && sd->state.autoloot != (uint16)want) {
			sd->state.autoloot = (uint16)want;
			ShowStatus("nostalRE: autoloot %s (%d)\n", want > 0 ? "on" : "off", want);
		}
	}
	// mG: what autoloot takes beyond its rate: item types, a list
	{
		std::lock_guard<std::mutex> g(aloot_lock);
		if (aloot_set) {
			if (map_session_data* sd = find_character(0); sd != nullptr) {
				bool any = false;
				for (auto id : aloot_ids)
					any = any || id != 0;
				if (sd->state.autoloottype != aloot_types || (bool)sd->state.autolooting != any
					|| memcmp(sd->state.autolootid, aloot_ids, sizeof(aloot_ids)) != 0) {
					sd->state.autoloottype = aloot_types;
					memcpy(sd->state.autolootid, aloot_ids, sizeof(aloot_ids));
					sd->state.autolooting = any ? 1 : 0;
					ShowStatus("nostalRE: autoloot types %#x, list %s\n", aloot_types, any ? "set" : "empty");
				}
			}
		}
	}
	// d27: a matchup, a stat preview
	{
		int32_t gid = 0;
		unsigned ticket = 0;
		{
			std::lock_guard<std::mutex> g(lock);
			if (matchup_requested != matchup_done) {
				gid = matchup_gid;
				ticket = matchup_requested;
			}
		}
		if (ticket != 0) {
			nostalre_matchup_res res;
			matchup(gid, res);
			ShowStatus("nostalRE: matchup %d: status %d, mob %d lv %d, element %d/%d, race %d, size %d; attack element %d: %d%%, size %d%% (ticket %u)\n",
				gid, res.status, res.mob_id, res.level, res.def_ele, res.ele_lv, res.race, res.size, res.atk_ele, res.attr_rate, res.size_rate, ticket);
			std::lock_guard<std::mutex> g(lock);
			matchup_answer = res;
			matchup_done = ticket;
		}
	}
	{
		int32_t i = 0, n = 0;
		unsigned ticket = 0;
		{
			std::lock_guard<std::mutex> g(lock);
			if (stat_requested != stat_done) {
				i = stat_index;
				n = stat_n;
				ticket = stat_requested;
			}
		}
		if (ticket != 0) {
			nostalre_stat_res res;
			nostalre_totals before{}, after{};
			stat_preview(i, n, res, before, after);
			ShowStatus("nostalRE: stat preview %d +%d: status %d, cost %d, ATK %d+%d -> %d+%d, MaxHP %d -> %d (ticket %u)\n",
				i, n, res.status, res.cost, before.atk1, before.atk2, after.atk1, after.atk2, before.max_hp, after.max_hp, ticket);
			std::lock_guard<std::mutex> g(lock);
			stat_answer = res;
			stat_before = before;
			stat_after = after;
			stat_done = ticket;
		}
	}
	nostalre_compare_req rq;
	unsigned ticket;
	{
		std::lock_guard<std::mutex> g(lock);
		if (requested == done)
			return;
		rq = request;
		ticket = requested;
	}
	nostalre_compare_res res;
	compare_keeping_hp(rq, res);
	ShowStatus("nostalRE: compare %u +%d (bag %d, pos %#x): status %d, pos %#x, equip %d (why %u), ATK %d+%d -> %d+%d, MaxHP %d -> %d (ticket %u)\n",
		rq.nameid, rq.refine, rq.inv_index, rq.req_pos, res.status, res.pos, res.equip_ok, res.why,
		res.before.atk1, res.before.atk2, res.after.atk1, res.after.atk2, res.before.max_hp, res.after.max_hp, ticket);
	std::lock_guard<std::mutex> g(lock);
	answer = res;
	done = ticket;
}

/// Asks for one comparison (a newer request replaces one not carried out yet); returns its ticket
RA_EXPORT unsigned nostalre_map_compare(const nostalre_compare_req* rq) {
	std::lock_guard<std::mutex> g(lock);
	request = *rq;
	return ++requested;
}

/// 1 and the answer once request `ticket` was carried out (only the latest request's answer is kept)
RA_EXPORT int nostalre_map_compared(unsigned ticket, nostalre_compare_res* out) {
	std::lock_guard<std::mutex> g(lock);
	if (done != ticket)
		return 0;
	*out = answer;
	return 1;
}

/// d27: asks what monster `gid` is and how the character's attack meets it; returns its ticket
RA_EXPORT unsigned nostalre_map_matchup(int32_t gid) {
	std::lock_guard<std::mutex> g(lock);
	matchup_gid = gid;
	return ++matchup_requested;
}

RA_EXPORT int nostalre_map_matchedup(unsigned ticket, nostalre_matchup_res* out) {
	std::lock_guard<std::mutex> g(lock);
	if (matchup_done != ticket)
		return 0;
	*out = matchup_answer;
	return 1;
}

/// d27: asks for the totals with stat `index` (0 STR .. 5 LUK) raised by `n`; returns its ticket
RA_EXPORT unsigned nostalre_map_stat_preview(int32_t index, int32_t n) {
	std::lock_guard<std::mutex> g(lock);
	stat_index = index;
	stat_n = n;
	return ++stat_requested;
}

RA_EXPORT int nostalre_map_stat_previewed(unsigned ticket, nostalre_stat_res* out, nostalre_totals* before, nostalre_totals* after) {
	std::lock_guard<std::mutex> g(lock);
	if (stat_done != ticket)
		return 0;
	*out = stat_answer;
	*before = stat_before;
	*after = stat_after;
	return 1;
}

/// d28: the character's autoloot (rate in 1/100 %: 10000 every drop, 0 off), kept on it while the game runs
RA_EXPORT void nostalre_map_set_autoloot(int32_t rate) {
	want_autoloot.store(rate);
}

/// mG: auto-loot's filter: the rate (as nostalre_map_set_autoloot), rAthena's autoloottype bits (1 << IT_CARD...) and
/// up to AUTOLOOTITEM_SIZE item ids (@alootid), kept on the character while the game runs
RA_EXPORT void nostalre_map_set_autoloot_filter(int32_t rate, uint16_t types, const uint32_t* ids, int32_t n) {
	want_autoloot.store(rate);
	std::lock_guard<std::mutex> g(aloot_lock);
	aloot_set = true;
	aloot_types = types;
	for (int32_t i = 0; i < AUTOLOOTITEM_SIZE; i++)
		aloot_ids[i] = (ids != nullptr && i < n) ? ids[i] : 0;
}
