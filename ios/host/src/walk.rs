//! d36 (TODO 22, the move lab's mode B): the client's "walk this direction until stopped", handed to the map server
//! in-process (ios/servers/map_walk.cpp: nostalre_map_walk). Shared by path with deck/host and mac/host.

unsafe extern "C" {
    fn nostalre_map_walk(account_id: u32, dir: i32);
}

/// The client's hook: rAthena's direction 0-7, or -1 to stop
pub fn hook(dir: i8) {
    unsafe { nostalre_map_walk(0, i32::from(dir)) }
}
