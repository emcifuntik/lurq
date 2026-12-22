//! A resource asked for at every pass until it arrives is loaded once.

use std::{
  io::{Read, Write},
  sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
  },
};

use lurq::resources::{LoadResourceResult, ResourceLoader};

#[test]
fn a_resource_asked_for_while_it_is_loaded_is_not_loaded_again() {
  // A server on this machine that counts who asks, and answers once it is let.
  let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
  let path: Arc<str> = format!("http://{}/words.txt", listener.local_addr().unwrap()).into();
  let asked = Arc::new(AtomicUsize::new(0));
  let counted = asked.clone();
  let hold = Arc::new(Mutex::new(()));
  let held = hold.clone();
  let closed = hold.lock().unwrap();
  std::thread::spawn(move || {
    for stream in listener.incoming() {
      let Ok(mut stream) = stream else {
        return;
      };
      counted.fetch_add(1, Ordering::SeqCst);
      let held = held.clone();
      std::thread::spawn(move || {
        let (mut request, mut chunk) = (Vec::new(), [0_u8; 1024]);
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
          match stream.read(&mut chunk) {
            Ok(read) if read > 0 => request.extend_from_slice(&chunk[..read]),
            _ => break,
          }
        }
        drop(held.lock());
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nwords");
      });
    }
  });

  let loader = ResourceLoader::new();
  for _ in 0..30 {
    assert!(matches!(loader.load_resource(&path, None), LoadResourceResult::Pending));
    std::thread::sleep(std::time::Duration::from_millis(10));
  }
  drop(closed);
  let LoadResourceResult::Loaded(bytes) = super::poll_get(&loader, &path) else {
    panic!("the resource is loaded");
  };
  assert_eq!(bytes.as_slice(), b"words");
  // What was asked for in vain has been by now: the loader's threads are joined as it is dropped.
  drop(loader);
  assert_eq!(asked.load(Ordering::SeqCst), 1);
}
