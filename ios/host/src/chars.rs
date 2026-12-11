//! The player's first character, made on first launch through the login and char servers as the game client does
//! (Android's CharServer.kt, ported): the char server checks the name and slot and writes the character itself, so
//! a fresh install enters a map without a keyboard. The game's own New Character window still makes more.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::time::Duration;

const LOGIN_PORT: u16 = 6900;
const CHAR_PORT: u16 = 6121;
const TIMEOUT: Duration = Duration::from_secs(10);

/// mac/host runs its servers on other ports (an iOS simulator app on the same Mac holds 6900/6121): it sets these
fn port(var: &str, default: u16) -> u16 {
    std::env::var(var).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Fixed size packets the char server may send before the one waited for (the others carry their length)
const FIXED: [(u16, usize); 9] = [
    (0x09a0, 6),
    (0x08b9, 12),
    (0x0828, 14),
    (0x082a, 10),
    (0x006c, 3),
    (0x0081, 3),
    (0x006d, 157),
    (0x0b6f, 177),
    (0x006e, 3),
];

struct Connection(TcpStream);

impl Connection {
    fn open(port: u16) -> Result<Self, String> {
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port).into();
        let stream = TcpStream::connect_timeout(&addr, TIMEOUT).map_err(|e| format!("connect {port}: {e}"))?;
        stream.set_read_timeout(Some(TIMEOUT)).ok();
        stream.set_write_timeout(Some(TIMEOUT)).ok();
        Ok(Connection(stream))
    }

    fn send(&mut self, packet: &[u8]) -> Result<(), String> {
        self.0.write_all(packet).map_err(|e| format!("send: {e}"))
    }

    fn raw(&mut self, size: usize) -> Result<Vec<u8>, String> {
        let mut buffer = vec![0; size];
        self.0.read_exact(&mut buffer).map_err(|e| format!("receive: {e}"))?;
        Ok(buffer)
    }

    /// Skips other packets until one of `types` arrives: the whole packet
    fn receive(&mut self, types: &[u16]) -> Result<Vec<u8>, String> {
        loop {
            let mut packet = self.raw(2)?;
            let header = u16::from_le_bytes([packet[0], packet[1]]);
            match header {
                0x006a | 0x083e => return Err("the login server refused the account".into()),
                0x006c => return Err("the char server refused the account".into()),
                0x0081 => return Err("disconnected by the server".into()),
                _ => {}
            }
            match FIXED.iter().find(|(h, _)| *h == header) {
                Some((_, size)) => packet.extend(self.raw(size - 2)?),
                None => {
                    let length = self.raw(2)?;
                    let size = u16::from_le_bytes([length[0], length[1]]) as usize;
                    packet.extend(&length);
                    packet.extend(self.raw(size.saturating_sub(4))?);
                }
            }
            if types.contains(&header) {
                return Ok(packet);
            }
        }
    }
}

/// `text` zero padded to `size`, cut to leave the terminator (ASCII names: the game's encoding is EUC-KR)
fn fixed(text: &str, size: usize) -> Vec<u8> {
    let mut bytes = vec![0; size];
    let n = text.len().min(size - 1);
    bytes[..n].copy_from_slice(&text.as_bytes()[..n]);
    bytes
}

fn i32_at(packet: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(packet[at..at + 4].try_into().expect("4 bytes"))
}

/// Logs in and enters the char server, which lists the account's characters (it acts only on listed ones)
fn session(account: &str, password: &str) -> Result<Connection, String> {
    let mut login = Connection::open(port("NOSTALRE_LOGIN_PORT", LOGIN_PORT))?;
    let mut request = vec![0x64, 0x00, 0, 0, 0, 0];
    request.extend(fixed(account, 24));
    request.extend(fixed(password, 24));
    request.push(0);
    login.send(&request)?;
    // login_id1, account id, login_id2 after type and length; sex after last_ip and the 26 byte date
    let accepted = login.receive(&[0x0ac4])?;
    let (id1, aid, id2, sex) = (i32_at(&accepted, 4), i32_at(&accepted, 8), i32_at(&accepted, 12), accepted[46]);
    drop(login);

    let mut char = Connection::open(port("NOSTALRE_CHAR_PORT", CHAR_PORT))?;
    let mut enter = vec![0x65, 0x00];
    enter.extend(aid.to_le_bytes());
    enter.extend(id1.to_le_bytes());
    enter.extend(id2.to_le_bytes());
    enter.extend([0, 0, sex]);
    char.send(&enter)?;
    char.raw(4)?; // the account id, unframed
    char.receive(&[0x006b])?;
    Ok(char)
}

/// Makes a male Novice called `name` (hair 1, colour 0) in slot 0; its char_id
pub fn create(account: &str, password: &str, name: &str) -> Result<u32, String> {
    let mut char = session(account, password)?;
    let mut make = vec![0x39, 0x0a];
    make.extend(fixed(name, 24));
    make.push(0); // slot
    make.extend(0u16.to_le_bytes()); // hair colour
    make.extend(1u16.to_le_bytes()); // hair style
    make.extend(0u32.to_le_bytes()); // job: Novice
    make.push(1); // male
    char.send(&make)?;
    // the new character: 0x0b6f from packet version 20211103 (this build's 20250716), else 0x006d
    let reply = char.receive(&[0x006d, 0x0b6f, 0x006e])?;
    if u16::from_le_bytes([reply[0], reply[1]]) == 0x006e {
        return Err(match reply[2] {
            0x00 => format!("the name {name} is taken"),
            0x03 => "no free character slot".into(),
            code => format!("the char server refused the name {name} (code {code})"),
        });
    }
    Ok(i32_at(&reply, 2) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cut_to_leave_the_terminator() {
        assert_eq!(fixed("abc", 5), b"abc\0\0");
        assert_eq!(fixed("abcdef", 4), b"abc\0");
    }
}
