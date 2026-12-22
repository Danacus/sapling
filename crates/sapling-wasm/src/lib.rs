//! `sapling-db` for a JavaScript host, everything as JSON strings. The Worker
//! holds [`WasmCore`]; the window runs the rest, reaching the core through
//! [`JsStore`]. A Rust error is thrown as a string.

use js_sys::Function;
use sapling_captions::innertube;
use sapling_db::{Core, Error, Param, Result, Row, Sql, SqlValue};
use sapling_domain::{LocalDay, Store, StoreError, StoreResult};
use sapling_llm::{Endpoint, HttpRequest, HttpResponse, Llm, Transport};
use serde_json::{json, Map, Value};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

type Thrown<T> = std::result::Result<T, JsValue>;
type Reply<T> = std::result::Result<T, String>;

/// A JavaScript exception, as the message it carried.
fn from_js(error: JsValue) -> Error {
    if let Some(error) = error.dyn_ref::<js_sys::Error>() {
        return Error(String::from(error.message()));
    }
    Error(error.as_string().unwrap_or_else(|| format!("{error:?}")))
}

fn to_js(error: Error) -> JsValue {
    JsValue::from_str(&error.0)
}

fn params_json(params: &[Param]) -> String {
    let values = params
        .iter()
        .map(|param| match param {
            Param::Null => Value::Null,
            Param::Integer(i) => Value::from(*i),
            Param::Real(f) => serde_json::Number::from_f64(*f)
                .map(Value::Number)
                .unwrap_or(Value::Null),
            Param::Text(s) => Value::String(s.clone()),
        })
        .collect();
    Value::Array(values).to_string()
}

/// A cell as sqlite-wasm's `rowMode: 'object'` handed it to `JSON.stringify`.
fn cell(value: Value) -> SqlValue {
    match value {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) => SqlValue::Integer(i),
            None => SqlValue::Real(n.as_f64().unwrap_or(f64::NAN)),
        },
        Value::String(s) => SqlValue::Text(s),
        other => SqlValue::Text(other.to_string()),
    }
}

/// The `Sql` seam over two host callbacks: `exec(sql, paramsJson)` and
/// `query(sql, paramsJson) -> rowsJson`.
struct JsSql {
    exec: Function,
    query: Function,
}

impl Sql for JsSql {
    fn exec(&self, sql: &str, params: &[Param]) -> Result<()> {
        self.exec
            .call2(
                &JsValue::NULL,
                &JsValue::from_str(sql),
                &JsValue::from_str(&params_json(params)),
            )
            .map(|_| ())
            .map_err(from_js)
    }

    fn query(&self, sql: &str, params: &[Param]) -> Result<Vec<Row>> {
        let answer = self
            .query
            .call2(
                &JsValue::NULL,
                &JsValue::from_str(sql),
                &JsValue::from_str(&params_json(params)),
            )
            .map_err(from_js)?;
        let text = answer
            .as_string()
            .ok_or_else(|| Error("query callback did not return a string".into()))?;
        let rows: Vec<Map<String, Value>> = serde_json::from_str(&text)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                Row::new(
                    row.into_iter()
                        .map(|(name, value)| (name, cell(value)))
                        .collect(),
                )
            })
            .collect())
    }
}

/// `localDay(at) -> 'YYYY-MM-DD'` and `localHour(at)`, epoch ms the hour began.
struct JsDay {
    day: Function,
    hour: Function,
}

impl LocalDay for JsDay {
    fn local_day(&self, at: f64) -> String {
        self.day
            .call1(&JsValue::NULL, &JsValue::from_f64(at))
            .ok()
            .and_then(|day| day.as_string())
            .expect("localDay(at) returns a string")
    }

    fn local_hour(&self, at: f64) -> f64 {
        self.hour
            .call1(&JsValue::NULL, &JsValue::from_f64(at))
            .ok()
            .and_then(|hour| hour.as_f64())
            .expect("localHour(at) returns a number")
    }
}

/// The core, as the Worker holds it.
#[wasm_bindgen]
pub struct WasmCore {
    core: Core,
}

#[wasm_bindgen]
impl WasmCore {
    #[wasm_bindgen(constructor)]
    pub fn new(
        device_id: String,
        exec: Function,
        query: Function,
        local_day: Function,
        local_hour: Function,
        now: Function,
        new_id: Function,
    ) -> Thrown<WasmCore> {
        let clock = move || {
            now.call0(&JsValue::NULL)
                .ok()
                .and_then(|value| value.as_f64())
                .expect("now() returns a number")
        };
        let ids = move || {
            new_id
                .call0(&JsValue::NULL)
                .ok()
                .and_then(|value| value.as_string())
                .expect("newId() returns a string")
        };
        let core = Core::open(
            Box::new(JsSql { exec, query }),
            device_id,
            clock,
            ids,
            JsDay {
                day: local_day,
                hour: local_hour,
            },
        )
        .map_err(to_js)?;
        Ok(WasmCore { core })
    }

    /// One `Backend` call; `undefined` where the method answers nothing.
    pub fn dispatch(&self, method: &str, args_json: &str) -> Thrown<Option<String>> {
        sapling_protocol::dispatch_json(&self.core, method, args_json).map_err(to_js)
    }

    /// Appends local facts in one transaction, for a test rig.
    #[wasm_bindgen(js_name = commitAll)]
    pub fn commit_all(&self, facts_json: &str) -> Thrown<()> {
        sapling_protocol::commit_facts_json(&self.core, facts_json).map_err(to_js)
    }

    #[wasm_bindgen(js_name = derivedSchemaVersion)]
    pub fn derived_schema_version() -> u32 {
        sapling_db::schema::DERIVED_SCHEMA_VERSION
    }
}

fn to_text(error: String) -> JsValue {
    JsValue::from_str(&error)
}

/// What a host callback's promise resolved to.
async fn resolved(called: Thrown<JsValue>) -> Reply<JsValue> {
    let message = |error| from_js(error).0;
    let promise: js_sys::Promise = called.map_err(message)?.into();
    JsFuture::from(promise).await.map_err(message)
}

/// The `{status, body}` a host's request resolved to.
async fn answered(called: Thrown<JsValue>) -> Reply<(u16, String)> {
    let answer: Value = resolved(called)
        .await?
        .as_string()
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or("the request did not resolve to {status, body}")?;
    Ok((
        answer["status"].as_u64().unwrap_or(0) as u16,
        answer["body"].as_str().unwrap_or_default().to_owned(),
    ))
}

fn headers_json(headers: impl IntoIterator<Item = (String, String)>) -> Value {
    headers
        .into_iter()
        .map(|(name, value)| (name, Value::String(value)))
        .collect::<Map<String, Value>>()
        .into()
}

/// `post(url, headersJson, body) -> Promise<string>`, resolving to
/// `{status, body}` as JSON.
struct JsTransport(Function);

impl Transport for JsTransport {
    async fn post(&self, request: HttpRequest) -> Reply<HttpResponse> {
        let called = self.0.call3(
            &JsValue::NULL,
            &JsValue::from_str(&request.url),
            &JsValue::from_str(&headers_json(request.headers).to_string()),
            &JsValue::from_str(&request.body),
        );
        let (status, body) = answered(called).await?;
        Ok(HttpResponse { status, body })
    }
}

/// The core, wherever the window reaches it: `call(method, argsJson)` resolves
/// to the answer as JSON, or `undefined`.
struct JsStore(Function);

impl Store for JsStore {
    async fn call(&self, method: &str, args: Value) -> StoreResult<Value> {
        let called = self.0.call2(
            &JsValue::NULL,
            &JsValue::from_str(method),
            &JsValue::from_str(&args.to_string()),
        );
        match resolved(called).await.map_err(StoreError)?.as_string() {
            Some(json) => serde_json::from_str(&json)
                .map_err(|error| StoreError(format!("{method}: {error}"))),
            None => Ok(Value::Null),
        }
    }
}

/// One model call; no endpoint is mock mode. Resolves to `{result, usage?}`;
/// rejects with the `LlmError` as JSON, or plain text for a malformed call or a
/// failing store.
#[wasm_bindgen]
pub async fn llm(
    method: String,
    args_json: String,
    endpoint_json: Option<String>,
    post: Function,
    store: Function,
    progress: Option<Function>,
) -> Thrown<String> {
    let endpoint: Option<Endpoint> = endpoint_json
        .map(|json| serde_json::from_str(&json))
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("endpoint: {e}")))?;
    let mut llm = Llm::new(JsTransport(post), endpoint);
    if let Some(progress) = progress {
        // A throwing callback costs its step, never the call.
        llm = llm.with_progress(move |step| {
            let step = serde_json::to_string(step).unwrap_or_default();
            let _ = progress.call1(&JsValue::NULL, &JsValue::from_str(&step));
        });
    }
    sapling_protocol::dispatch_llm_json(&llm, &JsStore(store), &method, &args_json)
        .await
        .map_err(to_text)
}

/// One challenge decision. The host lends nothing.
#[wasm_bindgen]
pub fn challenges(method: &str, args_json: &str) -> Thrown<String> {
    sapling_protocol::dispatch_challenges_json(method, args_json).map_err(to_text)
}

/// `request(requestJson) -> Promise<string>`: `{method, url, headers?, body?}`
/// in, `{status, body}` out; a rejection is no response at all.
struct JsRequest(Function);

impl JsRequest {
    async fn call(&self, mut request: Value, body: Option<String>) -> Reply<(u16, String)> {
        if let Some(body) = body {
            request["body"] = Value::String(body);
        }
        let request = JsValue::from_str(&request.to_string());
        answered(self.0.call1(&JsValue::NULL, &request)).await
    }
}

impl sapling_sync::Transport for JsRequest {
    async fn send(&self, request: sapling_sync::Request) -> Reply<sapling_sync::Response> {
        let json = json!({
            "method": request.method.as_str(),
            "url": request.url,
            "headers": headers_json(request.headers),
        });
        let (status, body) = self.call(json, request.body).await?;
        Ok(sapling_sync::Response { status, body })
    }
}

/// With no headers, so a POST body goes as `text/plain`.
impl innertube::Transport for JsRequest {
    async fn send(&self, request: innertube::Request) -> Reply<innertube::Response> {
        let method = match request.method {
            innertube::Method::Get => "GET",
            innertube::Method::Post => "POST",
        };
        let json = json!({ "method": method, "url": request.url });
        let (status, body) = self.call(json, request.body).await?;
        Ok(innertube::Response { status, body })
    }
}

impl sapling_taal::Transport for JsRequest {
    async fn send(&self, request: sapling_taal::Request) -> Reply<sapling_taal::Response> {
        let json = json!({
            "method": "POST",
            "url": request.url,
            "headers": headers_json(request.headers),
        });
        let (status, body) = self.call(json, Some(request.body)).await?;
        Ok(sapling_taal::Response { status, body })
    }
}

/// One sync call. A failed cycle is an outcome; it rejects only for a malformed
/// call.
#[wasm_bindgen]
pub async fn sync(
    method: String,
    args_json: String,
    request: Function,
    store: Function,
) -> Thrown<String> {
    sapling_protocol::dispatch_sync_json(&JsRequest(request), &JsStore(store), &method, &args_json)
        .await
        .map_err(to_text)
}

/// One Taal call. A refused or unreachable Taal is an outcome too.
#[wasm_bindgen]
pub async fn taal(
    method: String,
    args_json: String,
    request: Function,
    store: Function,
) -> Thrown<String> {
    sapling_protocol::dispatch_taal_json(&JsRequest(request), &JsStore(store), &method, &args_json)
        .await
        .map_err(to_text)
}

/// Whether a typed or pasted text is a Taal connect code.
#[wasm_bindgen(js_name = isTaalCode)]
pub fn is_taal_code(raw: &str) -> bool {
    sapling_taal::is_code(raw)
}

/// One captions call; rejects with plain text for the learner.
#[wasm_bindgen]
pub async fn captions(method: String, args_json: String, request: Function) -> Thrown<String> {
    sapling_protocol::dispatch_captions_json(&JsRequest(request), &method, &args_json)
        .await
        .map_err(to_text)
}

/// The canonical form of a typed or pasted pairing phrase.
#[wasm_bindgen(js_name = normalizePhrase)]
pub fn normalize_phrase(raw: &str) -> String {
    sapling_sync::phrase::normalize(raw)
}

/// Whether a *normalised* phrase is one this app could have minted.
#[wasm_bindgen(js_name = isValidPhrase)]
pub fn is_valid_phrase(phrase: &str) -> bool {
    sapling_sync::phrase::is_valid(phrase)
}

/// A fresh phrase from `PHRASE_LENGTH` random bytes the host drew.
#[wasm_bindgen(js_name = mintPhrase)]
pub fn mint_phrase(entropy: &[u8]) -> Thrown<String> {
    let entropy = entropy.try_into().map_err(|_| {
        JsValue::from_str(&format!(
            "mintPhrase wants {} random bytes",
            sapling_sync::PHRASE_LENGTH
        ))
    })?;
    Ok(sapling_sync::phrase::mint(entropy))
}

/// The canonical phrase grouped for a human to read.
#[wasm_bindgen(js_name = formatPhrase)]
pub fn format_phrase(phrase: &str) -> String {
    sapling_sync::phrase::format(phrase)
}
