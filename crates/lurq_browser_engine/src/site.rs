use std::fmt;

use url::{Origin, Url};

use crate::Error;

/// A scheme, a host and a port: what a browser keeps apart from every other.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Site(String);

impl Site {
  /// The site of an address; an error where it has none, as `data:` and `about:blank`.
  pub fn of(address: &str) -> Result<Self, Error> {
    let origin = Url::parse(address)
      .map_err(|error| Error::Wrong(format!("{address}: {error}")))?
      .origin();
    match origin {
      Origin::Tuple(..) => Ok(Self(origin.ascii_serialization())),
      Origin::Opaque(_) => Err(Error::Wrong(format!("{address} is of no site"))),
    }
  }

  /// As `https://example.com`, with the port where it is not the scheme's own.
  pub fn as_str(&self) -> &str {
    &self.0
  }

  pub fn host(&self) -> &str {
    let rest = self.0.split_once("://").map_or("", |(_, rest)| rest);
    match rest.rsplit_once(':') {
      Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
      _ => rest,
    }
  }
}

impl fmt::Display for Site {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

impl fmt::Debug for Site {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_site_is_where_the_browser_would_go() {
    let of = |address: &str| Site::of(address).map(|site| site.as_str().to_owned());
    assert_eq!(of("https://Example.com:443/a?b#c").unwrap(), "https://example.com");
    assert_eq!(
      of("https://good.example@evil.example/").unwrap(),
      "https://evil.example"
    );
    assert_eq!(of("http://localhost:3000/").unwrap(), "http://localhost:3000");
    assert!(of("about:blank").is_err() && of("data:text/html,x").is_err() && of("example.com").is_err());
    assert_eq!(Site::of("http://[::1]:80/").unwrap().host(), "[::1]");
    assert_eq!(Site::of("http://a.example:81/").unwrap().host(), "a.example");
  }
}
