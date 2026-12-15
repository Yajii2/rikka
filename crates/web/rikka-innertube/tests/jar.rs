use std::sync::{Arc, Mutex};

use rikka_innertube::{Cookies, Error, Jar, Keep, Keeping};

#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<Cookies>>>);

impl Keep for Kept {
    fn keep(&self, cookies: Cookies) -> Keeping {
        self.0.lock().unwrap().push(cookies);
        Box::pin(async {})
    }
}

fn signed_in() -> Cookies {
    Cookies::from([
        ("SAPISID".to_owned(), "secret".to_owned()),
        ("SID".to_owned(), "session".to_owned()),
    ])
}

fn block_on(future: impl std::future::Future<Output = ()>) {
    let waker = std::task::Waker::noop();
    let mut context = std::task::Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    assert!(future.as_mut().poll(&mut context).is_ready());
}

#[test]
fn jar_refuses_cookies_without_proof() {
    let cookies = Cookies::from([("SID".to_owned(), "session".to_owned())]);
    let refused = Jar::new(cookies, Kept::default());
    assert!(matches!(refused, Err(Error::Refused(_))));
}

#[test]
fn authorization_hashes_secret_with_origin() {
    let jar = Jar::new(signed_in(), Kept::default()).unwrap();
    let authorization = jar.authorization("https://www.youtube.com").unwrap();
    let (scheme, value) = authorization.split_once(' ').unwrap();
    let (time, digest) = value.split_once('_').unwrap();
    assert_eq!(scheme, "SAPISIDHASH");
    assert!(time.parse::<u64>().is_ok());
    assert_eq!(digest.len(), 40);
}

#[test]
fn absorb_keeps_changes_and_drops_expired() {
    let kept = Kept::default();
    let jar = Jar::new(signed_in(), kept.clone()).unwrap();
    block_on(jar.absorb(&[
        "SID=renewed; Path=/; Secure".to_owned(),
        "PREF=f6=40; Max-Age=0".to_owned(),
    ]));
    block_on(jar.absorb(&["SID=renewed; Path=/".to_owned()]));
    let saved = kept.0.lock().unwrap().clone();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].get("SID").map(String::as_str), Some("renewed"));
    assert!(!saved[0].contains_key("PREF"));
    assert_eq!(jar.header(), "SAPISID=secret; SID=renewed");
}
