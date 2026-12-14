//! `fetch`, as a JS writer knows it: each request on a thread of its own, its promise settled on the UI thread
//! (design/js-bindings.md §3.6). Text bodies only; no streams, no `AbortController`.

use rquickjs::{Array, Ctx, Exception, Function, Object, Value};

use crate::{handles::Handle, runtime};

/// The `Response` and `fetch` JS sees, over the native request.
const FETCH: &str = r#"
(request) => {
  class Headers {
    constructor(entries) { this.entries_ = entries.map(([name, value]) => [name.toLowerCase(), value]) }
    get(name) {
      const found = this.entries_.filter(([key]) => key === String(name).toLowerCase())
      return found.length ? found.map(([, value]) => value).join(", ") : null
    }
    has(name) { return this.get(name) !== null }
    forEach(f) { for (const [name, value] of this.entries_) f(value, name, this) }
    *entries() { yield* this.entries_ }
    [Symbol.iterator]() { return this.entries() }
  }
  class Response {
    constructor(raw) {
      this.status = raw.status
      this.statusText = raw.statusText
      this.ok = raw.status >= 200 && raw.status < 300
      this.url = raw.url
      this.headers = new Headers(raw.headers)
      this.body_ = raw.body
      this.bodyUsed = false
    }
    text() {
      if (this.bodyUsed) return Promise.reject(new TypeError("the body of this response was read already"))
      this.bodyUsed = true
      return Promise.resolve(this.body_)
    }
    json() { return this.text().then((text) => JSON.parse(text)) }
  }
  const headerList = (headers) => {
    if (!headers) return []
    if (typeof headers.entries === "function" && !(headers instanceof Array)) return [...headers.entries()]
    if (Array.isArray(headers)) return headers.map(([name, value]) => [String(name), String(value)])
    return Object.entries(headers).map(([name, value]) => [name, String(value)])
  }
  return function fetch(input, init = {}) {
    const url = typeof input === "string" ? input : String(input?.url ?? input)
    const method = String(init.method ?? "GET").toUpperCase()
    const body = init.body === undefined || init.body === null ? null : String(init.body)
    return request(url, method, headerList(init.headers), body).then((raw) => new Response(raw))
  }
}
"#;

struct Answer {
  url: String,
  status: u16,
  status_text: String,
  headers: Vec<(String, String)>,
  body: String,
}

fn send(url: &str, method: &str, headers: &[(String, String)], body: Option<String>) -> Result<Answer, String> {
  let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
  let mut request = ureq::http::Request::builder().method(method).uri(url);
  for (name, value) in headers {
    request = request.header(name, value);
  }
  let request = request
    .body(body.unwrap_or_default())
    .map_err(|error| error.to_string())?;
  let mut response = agent.run(request).map_err(|error| error.to_string())?;
  let status = response.status();
  let headers = response
    .headers()
    .iter()
    .map(|(name, value)| (name.to_string(), String::from_utf8_lossy(value.as_bytes()).into_owned()))
    .collect();
  let bytes = response
    .body_mut()
    .with_config()
    .limit(64 * 1024 * 1024)
    .read_to_vec()
    .map_err(|error| error.to_string())?;
  Ok(Answer {
    url: url.to_owned(),
    status: status.as_u16(),
    status_text: status.canonical_reason().unwrap_or_default().to_owned(),
    headers,
    body: String::from_utf8_lossy(&bytes).into_owned(),
  })
}

fn answer_to_js<'js>(ctx: &Ctx<'js>, answer: Answer) -> rquickjs::Result<Value<'js>> {
  let raw = Object::new(ctx.clone())?;
  raw.set("url", answer.url)?;
  raw.set("status", answer.status)?;
  raw.set("statusText", answer.status_text)?;
  let headers = Array::new(ctx.clone())?;
  for (index, (name, value)) in answer.headers.into_iter().enumerate() {
    let pair = Array::new(ctx.clone())?;
    pair.set(0, name)?;
    pair.set(1, value)?;
    headers.set(index, pair)?;
  }
  raw.set("headers", headers)?;
  raw.set("body", answer.body)?;
  Ok(raw.into_value())
}

fn settle(resolve: Handle, reject: Handle, outcome: Result<Answer, String>) {
  let settled = runtime::with(|engine, ctx| {
    let result = match outcome {
      Ok(answer) => answer_to_js(&ctx, answer).and_then(|raw| {
        let resolve: Function = engine.handles.get(&ctx, &resolve).get()?;
        resolve.call::<_, ()>((raw,))
      }),
      Err(why) => (|| {
        let reject: Function = engine.handles.get(&ctx, &reject).get()?;
        let error = Exception::from_message(ctx.clone(), &format!("fetch failed: {why}"))?;
        reject.call::<_, ()>((error,))
      })(),
    };
    if let Err(error) = result {
      tracing::error!(target: "lurq_js", "fetch: {}", crate::errors::describe(&ctx, error));
    }
  });
  if let Err(unavailable) = settled {
    tracing::warn!(target: "lurq_js", "a fetch was not settled: {unavailable}");
  }
}

pub(crate) fn install<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<()> {
  let request = Function::new(
    ctx.clone(),
    |js: Ctx<'js>, url: String, method: String, headers: Vec<Vec<String>>, body: Option<String>| {
      let engine = runtime::running().ok_or_else(|| Exception::throw_internal(&js, "lurq_js is not running"))?;
      let (promise, resolve, reject) = js.promise()?;
      let resolve = engine.handles.save(resolve.into_value());
      let reject = engine.handles.save(reject.into_value());
      let headers: Vec<(String, String)> = headers
        .into_iter()
        .filter_map(|pair| {
          let mut pair = pair.into_iter();
          Some((pair.next()?, pair.next()?))
        })
        .collect();
      let inbox = engine.scheduler.inbox.clone();
      std::thread::Builder::new()
        .name("lurq_js fetch".into())
        .spawn(move || {
          let outcome = send(&url, &method, &headers, body);
          inbox.post(Box::new(move || settle(resolve, reject, outcome)));
        })
        .map_err(|error| Exception::throw_internal(&js, &format!("fetch could not start a thread: {error}")))?;
      Ok::<_, rquickjs::Error>(promise.into_value())
    },
  )?;
  let make: Function = ctx.eval(FETCH)?;
  let fetch: Value = make.call((request,))?;
  ctx.globals().set("fetch", fetch)
}
