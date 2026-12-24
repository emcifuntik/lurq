use std::{
  collections::HashMap,
  fmt,
  str::FromStr,
  sync::{Arc, Mutex},
};

use serde_json::{Value, json};

use crate::{Error, OnRequest, Opens, Permission, Reply, Request, Site};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Right {
  Navigate,
  Window,
  Download,
  /// An address of another program is opened.
  OutsideApp,
  Permission(Permission),
  /// An agent's tool, by its name.
  Agent(String),
}

impl fmt::Display for Right {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Navigate => f.write_str("navigate"),
      Self::Window => f.write_str("window"),
      Self::Download => f.write_str("download"),
      Self::OutsideApp => f.write_str("outside-app"),
      Self::Permission(permission) => write!(f, "permission:{}", permission.name()),
      Self::Agent(tool) => write!(f, "agent:{tool}"),
    }
  }
}

impl FromStr for Right {
  type Err = Error;

  fn from_str(text: &str) -> Result<Self, Error> {
    Ok(match text.split_once(':') {
      None if text == "navigate" => Self::Navigate,
      None if text == "window" => Self::Window,
      None if text == "download" => Self::Download,
      None if text == "outside-app" => Self::OutsideApp,
      Some(("agent", tool)) => Self::Agent(tool.to_owned()),
      Some(("permission", name)) => {
        let known = Permission::ALL.into_iter().find(|permission| permission.name() == name);
        Self::Permission(known.ok_or_else(|| Error::Wrong(format!("no permission {name}")))?)
      }
      _ => return Err(Error::Wrong(format!("no right {text}"))),
    })
  }
}

/// Which sites a rule is for. The nearest one is the one that counts: a site, then a domain, then all.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sites {
  Site(Site),
  /// The domain and those under it, by `https` alone: anyone on the way may answer for a site of `http`.
  Domain(String),
  All,
}

impl Sites {
  /// How near the rule is to the site; `None` where it is not for it. An address of no site is reached by `All` alone.
  fn near(&self, site: Option<&Site>) -> Option<usize> {
    match self {
      Self::All => Some(0),
      Self::Site(of) => (site == Some(of)).then_some(usize::MAX),
      Self::Domain(domain) => {
        let site = site.filter(|site| site.as_str().starts_with("https://"))?;
        let under = site.host().strip_suffix(domain.as_str())?;
        (under.is_empty() || under.ends_with('.')).then_some(1 + domain.len())
      }
    }
  }
}

impl fmt::Display for Sites {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Site(site) => site.fmt(f),
      Self::Domain(domain) => write!(f, "*.{domain}"),
      Self::All => f.write_str("*"),
    }
  }
}

impl FromStr for Sites {
  type Err = Error;

  /// `https://example.com`, `*.example.com` or `*`.
  fn from_str(text: &str) -> Result<Self, Error> {
    if text == "*" {
      return Ok(Self::All);
    }
    match text.strip_prefix("*.") {
      Some(domain) => {
        let site = Site::of(&format!("https://{domain}"))?;
        match site.host() == domain.to_lowercase() || !domain.is_ascii() {
          true => Ok(Self::Domain(site.host().to_owned())),
          false => Err(Error::Wrong(format!("{domain} is no domain"))),
        }
      }
      None => Site::of(text).map(Self::Site),
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lasts {
  Once,
  /// Until the app ends.
  Run,
  /// As long as the app keeps what `Rules::to_json` gives.
  Always,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
  pub sites: Sites,
  pub right: Right,
  pub allowed: bool,
  pub always: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Otherwise {
  Allow,
  Refuse,
  Ask,
}

/// For the app to put to the person. Dropped, it is refused this once.
pub struct Question {
  pub address: String,
  pub right: Right,
  rules: Rules,
  answered: bool,
}

impl Question {
  /// The site the answer is for; `None` for an address of no site, whose answer lasts for once.
  pub fn site(&self) -> Option<Site> {
    Site::of(&self.address).ok()
  }

  pub fn allow(self, lasts: Lasts) {
    self.answer(true, lasts);
  }

  pub fn refuse(self, lasts: Lasts) {
    self.answer(false, lasts);
  }

  fn answer(mut self, allowed: bool, lasts: Lasts) {
    if let (Some(site), true) = (self.site(), lasts != Lasts::Once) {
      self.rules.set(Rule {
        sites: Sites::Site(site),
        right: self.right.clone(),
        allowed,
        always: lasts == Lasts::Always,
      });
    }
    self.answered = true;
    self.rules.answer(&self.address, &self.right, allowed);
  }
}

impl Drop for Question {
  fn drop(&mut self) {
    if !self.answered {
      self.rules.answer(&self.address, &self.right, false);
    }
  }
}

type Changed = Arc<dyn Fn(&Rules) + Send + Sync>;

#[derive(Default)]
struct Kept {
  rules: Vec<Rule>,
  otherwise: HashMap<Right, Otherwise>,
  asked: HashMap<(String, Right), Vec<Reply<()>>>,
  changed: Option<Changed>,
}

/// What was decided for a site, of its own wishes and of an agent's. Its clones are the same rules.
#[derive(Clone, Default)]
pub struct Rules(Arc<Mutex<Kept>>);

impl Rules {
  /// In place of one for the same sites and right.
  pub fn set(&self, rule: Rule) {
    let changed = {
      let mut kept = self.0.lock().unwrap();
      kept
        .rules
        .retain(|other| (&other.sites, &other.right) != (&rule.sites, &rule.right));
      kept.rules.push(rule);
      kept.changed.clone()
    };
    if let Some(changed) = changed {
      changed(self);
    }
  }

  pub fn forget(&self, sites: &Sites, right: &Right) {
    let changed = {
      let mut kept = self.0.lock().unwrap();
      kept.rules.retain(|rule| (&rule.sites, &rule.right) != (sites, right));
      kept.changed.clone()
    };
    if let Some(changed) = changed {
      changed(self);
    }
  }

  pub fn list(&self) -> Vec<Rule> {
    self.0.lock().unwrap().rules.clone()
  }

  /// For what no rule says. Unless told, a page navigates freely and all else is asked.
  pub fn otherwise(&self, right: Right, what: Otherwise) {
    self.0.lock().unwrap().otherwise.insert(right, what);
  }

  /// Called after each change, for the app to keep [`to_json`](Self::to_json).
  pub fn on_change(&self, changed: impl Fn(&Rules) + Send + Sync + 'static) {
    self.0.lock().unwrap().changed = Some(Arc::new(changed));
  }

  /// `None` where a person is to be asked.
  pub fn decide(&self, address: &str, right: &Right) -> Option<bool> {
    let site = Site::of(address).ok();
    let kept = self.0.lock().unwrap();
    let nearest = kept
      .rules
      .iter()
      .filter(|rule| rule.right == *right)
      .filter_map(|rule| Some((rule.sites.near(site.as_ref())?, rule.allowed)))
      .max_by_key(|(near, _)| *near);
    if let Some((_, allowed)) = nearest {
      return Some(allowed);
    }
    let unless_told = if *right == Right::Navigate {
      Otherwise::Allow
    } else {
      Otherwise::Ask
    };
    match kept.otherwise.get(right).copied().unwrap_or(unless_told) {
      Otherwise::Allow => Some(true),
      Otherwise::Refuse => Some(false),
      Otherwise::Ask => None,
    }
  }

  /// Answers by the rules. What they do not know is one question, however often the same is wanted meanwhile.
  pub fn settle(&self, address: &str, right: Right, reply: Reply<()>) -> Option<Question> {
    match self.decide(address, &right) {
      Some(true) => reply.allow(),
      Some(false) => reply.refuse(),
      None => {
        let first = {
          let mut kept = self.0.lock().unwrap();
          let waiting = kept.asked.entry(Self::key(address, &right)).or_default();
          waiting.push(reply);
          waiting.len() == 1
        };
        return first.then(|| Question {
          address: address.to_owned(),
          right,
          rules: self.clone(),
          answered: false,
        });
      }
    }
    None
  }

  fn question(&self, address: &str, right: Right, reply: Reply<()>) -> Option<Request> {
    self.settle(address, right, reply).map(Request::Question)
  }

  fn key(address: &str, right: &Right) -> (String, Right) {
    let of = Site::of(address).map_or_else(|_| address.to_owned(), |site| site.to_string());
    (of, right.clone())
  }

  fn answer(&self, address: &str, right: &Right, allowed: bool) {
    let waiting = self.0.lock().unwrap().asked.remove(&Self::key(address, right));
    for reply in waiting.into_iter().flatten() {
      if allowed { reply.allow() } else { reply.refuse() }
    }
  }

  /// A page's requests, answered by the rules. An allowed window opens where `opens` says, and an allowed download goes
  /// where the browser suggests. What they do not know is given back as one `Request::Question`, and what no rule can
  /// answer (a dialog, files, a sign-in, a bad certificate) as it came.
  pub fn requests(&self, opens: impl Fn(&str) -> Opens + Send + Sync + 'static) -> OnRequest {
    let (rules, opens) = (self.clone(), Arc::new(opens));
    Arc::new(move |request| match request {
      Request::Navigate { address, reply } => rules.question(&address, Right::Navigate, reply),
      Request::Window { address, reply, .. } => {
        let (opens, there) = (Arc::clone(&opens), address.clone());
        let reply = Reply::new(move |allowed: Option<()>| match allowed {
          Some(()) => reply.give(opens(&there)),
          None => reply.refuse(),
        });
        rules.question(&address, Right::Window, reply)
      }
      Request::Permission { site, what, reply } => rules.question(&site, Right::Permission(what), reply),
      Request::OutsideApp { site, reply, .. } => rules.question(&site, Right::OutsideApp, reply),
      Request::Download {
        address,
        suggested,
        reply,
        ..
      } => {
        let reply = Reply::new(move |allowed: Option<()>| match allowed {
          Some(()) => reply.give(suggested),
          None => reply.refuse(),
        });
        rules.question(&address, Right::Download, reply)
      }
      other => Some(other),
    })
  }

  /// The rules that last.
  pub fn to_json(&self) -> String {
    let rules: Vec<_> = self
      .list()
      .into_iter()
      .filter(|rule| rule.always)
      .map(|rule| json!({ "sites": rule.sites.to_string(), "right": rule.right.to_string(), "allowed": rule.allowed }))
      .collect();
    json!(rules).to_string()
  }

  pub fn from_json(text: &str) -> Result<Self, Error> {
    let said: Value = serde_json::from_str(text).map_err(|error| Error::Wrong(error.to_string()))?;
    let wrong = || Error::Wrong("not rules".into());
    let rules = said
      .as_array()
      .ok_or_else(wrong)?
      .iter()
      .map(|rule| {
        Ok(Rule {
          sites: rule["sites"].as_str().ok_or_else(wrong)?.parse()?,
          right: rule["right"].as_str().ok_or_else(wrong)?.parse()?,
          allowed: rule["allowed"].as_bool().ok_or_else(wrong)?,
          always: true,
        })
      })
      .collect::<Result<_, Error>>()?;
    Ok(Self(Arc::new(Mutex::new(Kept {
      rules,
      ..Default::default()
    }))))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const CAMERA: Right = Right::Permission(Permission::Camera);

  fn rule(sites: &str, right: Right, allowed: bool) -> Rule {
    Rule {
      sites: sites.parse().unwrap(),
      right,
      allowed,
      always: true,
    }
  }

  #[test]
  fn the_nearest_rule_counts() {
    let rules = Rules::default();
    rules.set(rule("*", CAMERA, false));
    rules.set(rule("*.example.com", CAMERA, true));
    rules.set(rule("https://bad.example.com", CAMERA, false));
    let decide = |address: &str| rules.decide(address, &CAMERA);
    assert_eq!(decide("https://example.com/a"), Some(true));
    assert_eq!(decide("https://deep.good.example.com:444/"), Some(true));
    assert_eq!(decide("https://bad.example.com/"), Some(false));
    assert_eq!(decide("https://badexample.com/"), Some(false));
    assert_eq!(decide("http://example.com/"), Some(false));
    assert_eq!(decide("https://example.com@evil.example/"), Some(false));
    assert_eq!(decide("about:blank"), Some(false));
    rules.forget(&Sites::All, &CAMERA);
    assert_eq!(decide("https://other.example/"), None);
  }

  #[test]
  fn what_no_rule_says_is_asked_but_for_navigating() {
    let rules = Rules::default();
    let tool = Right::Agent("click".into());
    assert_eq!(rules.decide("https://a.example", &Right::Navigate), Some(true));
    assert_eq!(rules.decide("https://a.example", &tool), None);
    rules.otherwise(tool.clone(), Otherwise::Refuse);
    assert_eq!(rules.decide("https://a.example", &tool), Some(false));
  }

  fn wanted(rules: &Rules, address: &str, ask: &dyn Fn(Question)) -> Arc<Mutex<Option<bool>>> {
    let said = Arc::new(Mutex::new(None));
    let into = Arc::clone(&said);
    let reply = Reply::new(move |given: Option<()>| *into.lock().unwrap() = Some(given.is_some()));
    if let Some(question) = rules.settle(address, CAMERA, reply) {
      ask(question);
    }
    said
  }

  #[test]
  fn a_person_is_asked_once_and_the_answer_lasts_as_said() {
    let rules = Rules::default();
    let asked = Mutex::new(Vec::new());
    let ask = |question| asked.lock().unwrap().push(question);
    let (first, second) = (
      wanted(&rules, "https://a.example/1", &ask),
      wanted(&rules, "https://a.example/2", &ask),
    );
    assert_eq!((asked.lock().unwrap().len(), *first.lock().unwrap()), (1, None));
    asked.lock().unwrap().pop().unwrap().allow(Lasts::Once);
    assert_eq!(
      (*first.lock().unwrap(), *second.lock().unwrap()),
      (Some(true), Some(true))
    );

    let dropped = wanted(&rules, "https://a.example/", &ask);
    asked.lock().unwrap().clear();
    assert_eq!(*dropped.lock().unwrap(), Some(false));

    wanted(&rules, "https://a.example/", &ask);
    asked.lock().unwrap().pop().unwrap().refuse(Lasts::Run);
    assert_eq!(*wanted(&rules, "https://a.example/", &ask).lock().unwrap(), Some(false));
    assert!(asked.lock().unwrap().is_empty());

    wanted(&rules, "about:blank", &ask);
    asked.lock().unwrap().pop().unwrap().allow(Lasts::Always);
    assert_eq!(rules.decide("about:blank", &CAMERA), None);
  }

  #[test]
  fn the_lasting_rules_are_kept_and_read() {
    let rules = Rules::default();
    let told = Arc::new(Mutex::new(String::new()));
    let into = Arc::clone(&told);
    rules.on_change(move |rules| *into.lock().unwrap() = rules.to_json());
    rules.set(rule("*.example.com", CAMERA, true));
    rules.set(rule("http://localhost:3000", Right::Agent("click".into()), true));
    rules.set(Rule {
      always: false,
      ..rule("*", Right::Download, true)
    });
    let read = Rules::from_json(&told.lock().unwrap()).unwrap();
    assert_eq!(read.list(), rules.list()[..2]);
    assert!(Rules::from_json("[{}]").is_err());
    for wrong in ["example.com", "*.", "*.a b", "*.example.com/path", "*.user@example.com"] {
      assert!(wrong.parse::<Sites>().is_err(), "{wrong}");
    }
  }
}
