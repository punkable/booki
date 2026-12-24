//! Reaching a server as a browser does. A name has several addresses, and one
//! of them may answer nobody: tried one after the other, everyone waits for it
//! to give up. Here they are all tried, a moment apart, and the first that
//! answers is the one that is used (RFC 8305, "Happy Eyeballs").
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

/// The next one begins when the last has not answered for this long.
const APART: Duration = Duration::from_millis(250);
/// Nobody answered: it is left to who asked.
const MOST: Duration = Duration::from_secs(4);

pub(crate) fn agent(config: Config) -> ureq::Agent {
    ureq::Agent::with_parts(config, DefaultConnector::default(), Nearest::default())
}

#[derive(Debug, Default)]
struct Nearest(DefaultResolver);

impl Resolver for Nearest {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let most = MOST.min(*timeout.after);
        let all = self.0.resolve(uri, config, timeout)?;
        let known: Vec<SocketAddr> = all.iter().copied().collect();
        if known.len() < 2 {
            return Ok(all);
        }
        // The one that answered lately goes first, and nobody else is bothered.
        let host = uri.host().unwrap_or_default().to_string();
        if let Some(first) = lately(&host).filter(|at| known.contains(at)) {
            return Ok(self.sorted(first, known));
        }
        let connect = move |at: SocketAddr| TcpStream::connect_timeout(&at, most).is_ok();
        let Some(first) = race(&known, most, connect) else {
            return Ok(all);
        };
        let mut all = LATELY.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|(name, ..)| *name != host);
        all.push((host, first, Instant::now()));
        Ok(self.sorted(first, known))
    }
}
impl Nearest {
    fn sorted(&self, first: SocketAddr, known: Vec<SocketAddr>) -> ResolvedSocketAddrs {
        let mut sorted = self.empty();
        sorted.push(first);
        for at in known.into_iter().filter(|at| *at != first) {
            sorted.push(at);
        }
        sorted
    }
}

/// Who answered for each server, and when.
static LATELY: Mutex<Vec<(String, SocketAddr, Instant)>> = Mutex::new(Vec::new());
fn lately(host: &str) -> Option<SocketAddr> {
    let all = LATELY.lock().unwrap_or_else(|e| e.into_inner());
    let one = all.iter().find(|(name, ..)| name == host)?;
    (one.2.elapsed() < Duration::from_secs(300)).then_some(one.1)
}

/// One of each family in turn, as they were told.
fn mixed(all: &[SocketAddr]) -> Vec<SocketAddr> {
    let (mut six, mut four): (Vec<SocketAddr>, Vec<SocketAddr>) =
        all.iter().copied().partition(SocketAddr::is_ipv6);
    if all.first().is_some_and(SocketAddr::is_ipv4) {
        std::mem::swap(&mut six, &mut four);
    }
    let mut mixed = Vec::new();
    for at in 0..six.len().max(four.len()) {
        mixed.extend(six.get(at).into_iter().chain(four.get(at)).copied());
    }
    mixed
}

/// The first that answers.
fn race(
    all: &[SocketAddr],
    most: Duration,
    connect: impl Fn(SocketAddr) -> bool + Clone + Send + 'static,
) -> Option<SocketAddr> {
    let began = Instant::now();
    let (tell, told) = channel();
    let mut waiting = mixed(all).into_iter();
    let mut out = 0;
    loop {
        let next = waiting.next();
        if let Some(at) = next {
            let (tell, connect) = (tell.clone(), connect.clone());
            std::thread::spawn(move || {
                let there = connect(at);
                let _ = tell.send((at, there));
            });
            out += 1;
        } else if out == 0 {
            return None;
        }
        let left = most.saturating_sub(began.elapsed());
        let wait = if next.is_some() {
            APART.min(left)
        } else {
            left
        };
        match told.recv_timeout(wait) {
            Ok((at, true)) => return Some(at),
            Ok((_, false)) => out -= 1,
            Err(RecvTimeoutError::Timeout) if began.elapsed() < most => {}
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> SocketAddr {
        text.parse().unwrap()
    }

    #[test]
    fn one_that_answers_nobody_is_not_waited_for() {
        let all = [at("10.0.0.1:1"), at("10.0.0.2:1"), at("[::1]:1")];
        let slow = |one: SocketAddr| {
            if one == at("10.0.0.1:1") {
                std::thread::sleep(Duration::from_secs(3));
            }
            one == at("10.0.0.2:1")
        };
        let began = Instant::now();
        assert_eq!(race(&all, MOST, slow), Some(all[1]));
        assert!(began.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn when_none_answers_it_says_so_at_once() {
        let began = Instant::now();
        assert_eq!(
            race(&[at("10.0.0.1:1"), at("10.0.0.2:1")], MOST, |_| false),
            None
        );
        assert_eq!(race(&[], MOST, |_| true), None);
        assert!(began.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn both_families_have_their_turn() {
        let all = [at("[::1]:1"), at("[::2]:1"), at("1.1.1.1:1")];
        assert_eq!(mixed(&all), [all[0], all[2], all[1]]);
        let all = [at("1.1.1.1:1"), at("[::1]:1")];
        assert_eq!(mixed(&all), all);
    }
}
