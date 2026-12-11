//! d26 (TODO 14, gear comparison): the client's requests for hypothetical totals, handed to the embedded map
//! server (ios/servers/map_compare.cpp: nostalre_map_compare / nostalre_map_compared). The map server's thread
//! carries a request out on its next loop turn (within 100 ms); the client polls each frame.

use nostalre_client::{CompareHook, CompareResult, CompareSpec, StatusTotals};

#[repr(C)]
#[derive(Default)]
struct Req {
    char_id: u32,
    nameid: u32,
    refine: i32,
    cards: [u32; 4],
    inv_index: i32,
    req_pos: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Totals {
    atk1: i32,
    atk2: i32,
    matk1: i32,
    matk2: i32,
    def1: i32,
    def2: i32,
    mdef1: i32,
    mdef2: i32,
    hit: i32,
    flee1: i32,
    flee2: i32,
    cri: i32,
    amotion: i32,
    max_hp: i32,
    max_sp: i32,
    stats: [i32; 6],
}

#[repr(C)]
#[derive(Default)]
struct Res {
    status: i32,
    pos: u32,
    equip_ok: i32,
    why: u32,
    replaced: [u32; 4],
    before: Totals,
    after: Totals,
}

unsafe extern "C" {
    fn nostalre_map_compare(rq: *const Req) -> u32;
    fn nostalre_map_compared(ticket: u32, out: *mut Res) -> i32;
}

fn totals(t: Totals) -> StatusTotals {
    StatusTotals {
        atk1: t.atk1,
        atk2: t.atk2,
        matk1: t.matk1,
        matk2: t.matk2,
        def1: t.def1,
        def2: t.def2,
        mdef1: t.mdef1,
        mdef2: t.mdef2,
        hit: t.hit,
        flee1: t.flee1,
        flee2: t.flee2,
        cri: t.cri,
        amotion: t.amotion,
        max_hp: t.max_hp,
        max_sp: t.max_sp,
        stats: t.stats,
    }
}

fn submit(spec: &CompareSpec) -> u32 {
    let rq = Req {
        char_id: 0,
        nameid: spec.item_id,
        refine: spec.refine as i32,
        cards: spec.cards,
        inv_index: spec.inv_index,
        req_pos: spec.req_pos,
    };
    unsafe { nostalre_map_compare(&rq) }
}

fn poll(ticket: u32) -> Option<CompareResult> {
    let mut res = Res::default();
    if unsafe { nostalre_map_compared(ticket, &mut res) } == 0 {
        return None;
    }
    Some(CompareResult {
        status: res.status,
        pos: res.pos,
        equip_ok: res.equip_ok != 0,
        why: res.why,
        replaced: res.replaced,
        before: totals(res.before),
        after: totals(res.after),
    })
}

pub fn hook() -> CompareHook {
    CompareHook { submit, poll }
}
