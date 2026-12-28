//! OpenRGB when it is open: its own door for other programs, on this PC. A
//! profile is put on at once, and the lights go out, without starting the
//! whole program again as its command line does.
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

const PORT: u16 = 6742;
/// The oldest way of telling a device: what is not needed is not read.
const PLAIN: u32 = 1;
/// From here on it can be told a profile.
const PROFILES: u32 = 2;
const LARGEST: usize = 4 * 1024 * 1024;

const COUNT: u32 = 0;
const DEVICE: u32 = 1;
const VERSION: u32 = 40;
const NAME: u32 = 50;
const LOAD: u32 = 152;
const LEDS: u32 = 1050;
const CUSTOM: u32 = 1100;

struct Lamps {
    line: TcpStream,
    version: u32,
}

impl Lamps {
    fn open(port: u16) -> Result<Self> {
        let place = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let line = TcpStream::connect_timeout(&place, Duration::from_millis(400))?;
        line.set_read_timeout(Some(Duration::from_secs(4)))?;
        line.set_write_timeout(Some(Duration::from_secs(4)))?;
        let mut lamps = Self { line, version: 0 };
        lamps.version = number(&lamps.ask(0, VERSION, &PLAIN.to_le_bytes())?, 0)?;
        lamps.say(0, NAME, b"Booki\0")?;
        Ok(lamps)
    }
    fn say(&mut self, device: u32, what: u32, with: &[u8]) -> Result<()> {
        let mut all = b"ORGB".to_vec();
        for one in [device, what, with.len() as u32] {
            all.extend(one.to_le_bytes());
        }
        all.extend(with);
        self.line.write_all(&all)
    }
    fn ask(&mut self, device: u32, what: u32, with: &[u8]) -> Result<Vec<u8>> {
        self.say(device, what, with)?;
        // It may tell by itself that its devices are others now.
        for _ in 0..8 {
            let mut head = [0; 16];
            self.line.read_exact(&mut head)?;
            let size = number(&head, 12)? as usize;
            if head[..4] != *b"ORGB" || size > LARGEST {
                return Err(ErrorKind::InvalidData.into());
            }
            let mut body = vec![0; size];
            self.line.read_exact(&mut body)?;
            if number(&head, 8)? == what {
                return Ok(body);
            }
        }
        Err(ErrorKind::InvalidData.into())
    }
}

fn number(all: &[u8], at: usize) -> Result<u32> {
    let four = all.get(at..at + 4).and_then(|four| four.try_into().ok());
    let short = || Error::from(ErrorKind::UnexpectedEof);
    four.map(u32::from_le_bytes).ok_or_else(short)
}

/// How many lights a device has, by what is told of it.
fn lights(all: &[u8]) -> Result<u16> {
    let mut at = 8; // its size and its kind
    fn short(all: &[u8], at: &mut usize) -> Result<usize> {
        let two = all.get(*at..*at + 2).and_then(|two| two.try_into().ok());
        *at += 2;
        let two = two.ok_or_else(|| Error::from(ErrorKind::UnexpectedEof))?;
        Ok(usize::from(u16::from_le_bytes(two)))
    }
    let text = |at: &mut usize| -> Result<()> {
        *at += short(all, at)?;
        Ok(())
    };
    for _ in 0..6 {
        text(&mut at)?; // its name, who makes it, and the like
    }
    let modes = short(all, &mut at)?;
    at += 4;
    for _ in 0..modes {
        text(&mut at)?;
        at += 36;
        at += short(all, &mut at)? * 4;
    }
    for _ in 0..short(all, &mut at)? {
        text(&mut at)?;
        at += 16;
        at += short(all, &mut at)?;
    }
    for _ in 0..short(all, &mut at)? {
        text(&mut at)?;
        at += 4;
    }
    Ok(short(all, &mut at)? as u16)
}

/// Put a profile on, or all the lights out. An error when OpenRGB is not there
/// to be told, or is too old for it.
pub(crate) fn put(profile: Option<&str>) -> Result<()> {
    put_at(PORT, profile)
}
fn put_at(port: u16, profile: Option<&str>) -> Result<()> {
    let mut lamps = Lamps::open(port)?;
    if let Some(name) = profile {
        if lamps.version < PROFILES {
            return Err(ErrorKind::Unsupported.into());
        }
        lamps.say(0, LOAD, format!("{name}\0").as_bytes())?;
    } else {
        let many = number(&lamps.ask(0, COUNT, &[])?, 0)?.min(64);
        for device in 0..many {
            let lights = lights(&lamps.ask(device, DEVICE, &PLAIN.to_le_bytes())?)?;
            let size = 6 + u32::from(lights) * 4;
            let mut dark = size.to_le_bytes().to_vec();
            dark.extend(lights.to_le_bytes());
            dark.resize(size as usize, 0);
            lamps.say(device, CUSTOM, &[])?;
            lamps.say(device, LEDS, &dark)?;
        }
    }
    // Its answer to one more thing: by then it has done the rest.
    lamps.ask(0, COUNT, &[]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn device(lights: u16) -> Vec<u8> {
        let text = |all: &mut Vec<u8>, text: &str| {
            all.extend((text.len() as u16 + 1).to_le_bytes());
            all.extend(text.as_bytes());
            all.push(0);
        };
        let mut all = vec![0; 8];
        for one in ["Keyboard", "Maker", "It lights", "1", "", "HID"] {
            text(&mut all, one);
        }
        all.extend(1u16.to_le_bytes()); // a mode
        all.extend([0; 4]);
        text(&mut all, "Direct");
        all.extend([7; 36]);
        all.extend(2u16.to_le_bytes());
        all.extend([9; 8]);
        all.extend(1u16.to_le_bytes()); // a zone, with where its keys are
        text(&mut all, "Keys");
        all.extend([3; 16]);
        all.extend(12u16.to_le_bytes());
        all.extend([5; 12]);
        all.extend(lights.to_le_bytes());
        for nth in 0..lights {
            text(&mut all, &format!("Key {nth}"));
            all.extend([1; 4]);
        }
        all.extend(lights.to_le_bytes());
        all.extend(vec![0xff; usize::from(lights) * 4]);
        all
    }

    /// The device, what of it, and what with.
    type Told = Vec<(u32, u32, Vec<u8>)>;
    /// One that answers as OpenRGB does, and tells what it was told.
    fn feigned(version: u32) -> (u16, std::thread::JoinHandle<Told>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = door.local_addr().unwrap().port();
        let told = std::thread::spawn(move || {
            let (mut line, _) = door.accept().unwrap();
            let mut told = Vec::new();
            let mut head = [0; 16];
            while line.read_exact(&mut head).is_ok() {
                let at = |from| number(&head, from).unwrap();
                let (which, what) = (at(4), at(8));
                let mut body = vec![0; at(12) as usize];
                line.read_exact(&mut body).unwrap();
                let answer = match what {
                    VERSION => version.to_le_bytes().to_vec(),
                    COUNT => 2u32.to_le_bytes().to_vec(),
                    DEVICE => device(3 + which as u16),
                    _ => {
                        told.push((which, what, body));
                        continue;
                    }
                };
                let mut all = b"ORGB".to_vec();
                for one in [which, what, answer.len() as u32] {
                    all.extend(one.to_le_bytes());
                }
                line.write_all(&[all, answer].concat()).unwrap();
            }
            told
        });
        (port, told)
    }

    #[test]
    fn a_profile_is_put_on_by_its_name_and_the_lights_go_out_one_by_one() {
        assert_eq!(lights(&device(104)).unwrap(), 104);
        assert!(lights(&device(104)[..90]).is_err(), "cut short");
        let (port, told) = feigned(4);
        put_at(port, Some("Night")).unwrap();
        let named = (0, NAME, b"Booki\0".to_vec());
        assert_eq!(
            told.join().unwrap(),
            [named.clone(), (0, LOAD, b"Night\0".to_vec())]
        );
        let (port, told) = feigned(4);
        put_at(port, None).unwrap();
        let dark = |lights: u8| {
            let mut all = vec![6 + lights * 4, 0, 0, 0, lights, 0];
            all.resize(6 + usize::from(lights) * 4, 0);
            all
        };
        let all = [
            named,
            (0, CUSTOM, Vec::new()),
            (0, LEDS, dark(3)),
            (1, CUSTOM, Vec::new()),
            (1, LEDS, dark(4)),
        ];
        assert_eq!(told.join().unwrap(), all);
        let (port, _told) = feigned(1);
        assert!(put_at(port, Some("Night")).is_err(), "too old for it");
    }

    #[test]
    fn no_keyboard_can_end_the_dock() {
        crate::util::batter::bytes(&[&device(5)], |all| drop((lights(all), number(all, 3))));
    }
}
