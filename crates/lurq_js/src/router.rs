//! lurq's router from JS (design/js-bindings.md §19): routes of JS components, a navigation to push and go back
//! by, and what a route's component reads of where it is.
//!
//! ```tsx
//! const router = ctx.router([
//!   { path: "/", component: Home },
//!   { path: "/notes/:id", component: Note, guard: (route) => signedIn() || "/login" },
//!   { path: "/settings", component: Settings, children: [{ path: "profile", component: Profile }] },
//!   { fallback: true, component: NotFound },
//! ])
//! return () => <Router router={router} />
//! ```

use lurq::{
  app::ctx::Ctx as LurqCtx,
  node::Element,
  router::{GuardAction, Navigator, RouteMatch, RouterHandle, Routes},
};
use rquickjs::{Array, Class, Ctx, Exception, Function, JsLifetime, Object, Value, class::Trace};

use crate::{component::JsProps, handles::Handle, runtime};

/// A navigation as JS holds it: a router's, which `<Router>` draws, or the one a component is under.
#[derive(Clone)]
pub(crate) enum Held {
  Router(RouterHandle),
  Navigator(Navigator),
}

#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "Navigation")]
pub(crate) struct NavigationObject {
  #[qjs(skip_trace)]
  pub(crate) held: Held,
}

#[rquickjs::methods]
impl NavigationObject {
  /// Goes to `path`, after where it is.
  pub fn push(&self, path: String) {
    match &self.held {
      Held::Router(router) => router.push(path),
      Held::Navigator(navigator) => navigator.push(path),
    }
  }

  /// Goes to `path` in place of where it is.
  pub fn replace(&self, path: String) {
    match &self.held {
      Held::Router(router) => router.replace(path),
      Held::Navigator(navigator) => navigator.replace(path),
    }
  }

  /// Goes back: whether there was somewhere to go back to.
  pub fn back(&self) -> bool {
    match &self.held {
      Held::Router(router) => router.back(),
      Held::Navigator(navigator) => {
        let could = navigator.can_back();
        navigator.back();
        could
      }
    }
  }

  /// Goes forward: whether there was somewhere to go forward to.
  pub fn forward(&self) -> bool {
    match &self.held {
      Held::Router(router) => router.forward(),
      Held::Navigator(navigator) => {
        let could = navigator.can_forward();
        navigator.forward();
        could
      }
    }
  }

  #[qjs(rename = "canBack")]
  pub fn can_back(&self) -> bool {
    match &self.held {
      Held::Router(router) => router.can_back(),
      Held::Navigator(navigator) => navigator.can_back(),
    }
  }

  #[qjs(rename = "canForward")]
  pub fn can_forward(&self) -> bool {
    match &self.held {
      Held::Router(router) => router.can_forward(),
      Held::Navigator(navigator) => navigator.can_forward(),
    }
  }
}

pub(crate) fn to_js<'js>(js: &Ctx<'js>, held: Held) -> rquickjs::Result<Value<'js>> {
  Ok(Class::instance(js.clone(), NavigationObject { held })?.into_value())
}

/// The router a JS value is, for `<Router router={..}>`.
pub(crate) fn router_of(value: &Value<'_>) -> Option<RouterHandle> {
  let class = Class::<NavigationObject>::from_value(value).ok()?;
  let held = class.borrow().held.clone();
  match held {
    Held::Router(router) => Some(router),
    Held::Navigator(_) => None,
  }
}

/// What draws a route: its JS component, mounted anew for each route.
fn render(component: Handle, index: usize) -> impl Fn(&mut LurqCtx) -> Element + Send + Sync + 'static {
  move |_ctx| {
    Element::component_keyed::<crate::component::JsComponent>(
      format!("route {index}"),
      JsProps::named(component.clone(), Vec::new()),
    )
  }
}

/// What a guard of JS answers: `true` (or nothing) lets the route be, `false` holds it, a path goes there instead.
fn guard(function: Handle) -> impl Fn(&RouteMatch) -> GuardAction + Send + Sync + 'static {
  move |route| {
    let path = route.path().to_owned();
    let params: Vec<(String, String)> = route
      .params()
      .entries()
      .map(|(name, value)| (name.to_owned(), value.to_owned()))
      .collect();
    runtime::with_handle(&function, |engine, js| {
      let function = engine.handles.get(&js, &function);
      let Some(function) = function.as_function() else {
        return GuardAction::Allow;
      };
      let asked = (|| {
        let route = Object::new(js.clone())?;
        route.set("path", path.as_str())?;
        let given = Object::new(js.clone())?;
        for (name, value) in &params {
          given.set(name.as_str(), value.as_str())?;
        }
        route.set("params", given)?;
        function.call::<_, Value>((route,))
      })();
      match asked {
        Ok(answer) if answer.as_bool() == Some(false) => GuardAction::Deny,
        Ok(answer) => match answer.as_string().and_then(|path| path.to_string().ok()) {
          Some(path) => GuardAction::Redirect(path),
          None => GuardAction::Allow,
        },
        Err(error) => {
          tracing::error!(target: "lurq_js", "a route's guard threw: {}", crate::errors::describe(&js, error));
          GuardAction::Deny
        }
      }
    })
    .unwrap_or(GuardAction::Allow)
  }
}

/// The routes JS gave as a list of `{ path, component, children, guard }` and `{ fallback: true, component }`.
pub(crate) fn routes<'js>(
  js: &Ctx<'js>,
  list: &Array<'js>,
  mut routes: Routes,
  next: &mut usize,
) -> rquickjs::Result<Routes> {
  let engine = runtime::running().ok_or_else(|| Exception::throw_message(js, "no engine runs"))?;
  for route in list.iter::<Object>() {
    let route = route?;
    let component: Function = route
      .get("component")
      .map_err(|_| Exception::throw_type(js, "a route's component is a JS component"))?;
    let component = engine.handles.save(component.into_value());
    *next += 1;
    let index = *next;
    if route.get::<_, Option<bool>>("fallback")?.unwrap_or(false) {
      routes = routes.fallback(render(component, index));
      continue;
    }
    let path: String = route
      .get("path")
      .map_err(|_| Exception::throw_type(js, "a route has a path, or is the fallback"))?;
    let children: Option<Array> = route.get("children")?;
    routes = match children {
      Some(children) => {
        let mut failed = None;
        let made = routes.layout(&path, render(component, index), |inner| {
          match self::routes(js, &children, inner, next) {
            Ok(built) => built,
            Err(error) => {
              failed = Some(error);
              Routes::new()
            }
          }
        });
        if let Some(error) = failed {
          return Err(error);
        }
        made
      }
      None => routes.route(&path, render(component, index)),
    };
    if let Some(check) = route.get::<_, Option<Function>>("guard")? {
      routes = routes.guard(guard(engine.handles.save(check.into_value())));
    }
  }
  Ok(routes)
}
