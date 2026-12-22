//! The TypeScript side of the wire, written to `src/lib/db/generated/` by `pnpm
//! core:types`.

use std::fmt::Write as _;
use std::path::Path;

use serde_json::{json, Value};
use ts_rs::{Config, TypeVisitor, TS};

use sapling_db::export::{ExportEnvelope, EXPORT_VERSION};
use sapling_domain::events::{visit_payloads, EventType, PayloadVisitor};
use sapling_llm::lesson::REQUEST_ITEMS;
use sapling_llm::reading::MAX_TOPIC_CHARS;
use sapling_llm::{Endpoint, LlmError, ProgressStep, TokenUsage, MAX_ABOUT_CHARS};
use sapling_srs::FsrsCardState;
use sapling_sync::{BAD_PHRASE, PHRASE_LENGTH};
use sapling_taal::{BAD_CODE, CARDS_PER_ANSWER, REFUSED, SECONDS_PER_WORD};

use crate::captions::{caption_methods, visit_caption_types};
use crate::challenges::{challenge_methods, visit_challenge_types};
use crate::llm::{llm_methods, visit_llm_types};
use crate::sync::{sync_methods, visit_sync_types};
use crate::taal::{taal_methods, visit_taal_types};
use crate::{methods, visit_method_types};

/// One `Backend` method, as the table declares it.
pub(crate) struct Method {
    pub name: &'static str,
    pub docs: &'static [&'static str],
    /// `(name, optional, TypeScript type)`, in order.
    pub params: Vec<(&'static str, bool, String)>,
    pub returns: String,
}

/// Exports every named type a method signature reaches, with its dependencies.
struct Export<'a>(&'a Config);

impl TypeVisitor for Export<'_> {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if T::output_path().is_some() {
            T::export_all(self.0).expect("export");
        } else {
            T::visit_generics(self);
        }
    }
}

/// `Payloads.ts`: every event type's payload, by wire name.
struct Payloads<'a> {
    cfg: &'a Config,
    imports: String,
    map: String,
}

impl PayloadVisitor for Payloads<'_> {
    fn visit<T: TS + 'static>(&mut self, kind: EventType) {
        T::export_all(self.cfg).expect("export");
        let name = T::ident(self.cfg);
        let path = T::output_path().expect("a declared type");
        let module = path.with_extension("");
        let _ = writeln!(
            self.imports,
            "import type {{ {name} }} from './{}';",
            module.display()
        );
        let _ = writeln!(self.map, "  {}: {name};", kind.as_str());
    }
}

fn payloads(cfg: &Config) -> String {
    let mut out = Payloads {
        cfg,
        imports: String::new(),
        map: String::new(),
    };
    visit_payloads(&mut out);
    format!(
        "{}\nexport type Payloads = {{\n{}}};\n",
        out.imports, out.map
    )
}

/// One interface member per method; `asynchronous` wraps the answer in a `Promise`.
fn members(out: &mut String, methods: &[Method], asynchronous: bool) {
    for method in methods {
        let _ = writeln!(out, "  /**{} */", method.docs.concat());
        let params: Vec<String> = method
            .params
            .iter()
            .map(|(name, optional, ty)| format!("{name}{}: {ty}", if *optional { "?" } else { "" }))
            .collect();
        let returns = if asynchronous {
            format!("Promise<{}>", method.returns)
        } else {
            method.returns.clone()
        };
        let _ = writeln!(out, "  {}({}): {returns};", method.name, params.join(", "));
    }
}

/// One method table as a module: its interface, then the constants beside it.
struct Module<'a> {
    interface: &'a str,
    docs: &'a str,
    methods: Vec<Method>,
    asynchronous: bool,
    constants: Vec<(&'a str, Value)>,
}

impl Module<'_> {
    fn text(&self, types: &str) -> String {
        let mut out = format!(
            "import type {{ {types} }} from './index';\n\n/** {} */\nexport interface {} {{\n",
            self.docs, self.interface
        );
        members(&mut out, &self.methods, self.asynchronous);
        out.push_str("}\n");
        for (name, value) in &self.constants {
            let _ = writeln!(out, "\nexport const {name} = {value};");
        }
        out
    }
}

/// Every generated module of methods, by file name.
fn modules(cfg: &Config) -> Vec<(&'static str, Module<'static>)> {
    vec![
        (
            "backend.ts",
            Module {
                interface: "Backend",
                docs: "The core. Every write is an event; reads attach what a screen draws.",
                methods: methods(cfg),
                asynchronous: true,
                constants: vec![("EXPORT_VERSION", json!(EXPORT_VERSION as i64))],
            },
        ),
        (
            "llm.ts",
            Module {
                interface: "Llm",
                docs: "The use cases around a model call, run on the window thread.",
                methods: llm_methods(cfg),
                asynchronous: true,
                constants: vec![
                    ("MAX_TOPIC_CHARS", json!(MAX_TOPIC_CHARS)),
                    ("MAX_ABOUT_CHARS", json!(MAX_ABOUT_CHARS)),
                    ("REQUEST_ITEMS", json!(REQUEST_ITEMS)),
                ],
            },
        ),
        (
            "challenges.ts",
            Module {
                interface: "Challenges",
                docs: "What a render reads synchronously, on the window thread.",
                methods: challenge_methods(cfg),
                asynchronous: false,
                constants: vec![],
            },
        ),
        (
            "sync.ts",
            Module {
                interface: "Sync",
                docs: "The sync client, run on the window thread.",
                methods: sync_methods(cfg),
                asynchronous: true,
                constants: vec![
                    ("PHRASE_LENGTH", json!(PHRASE_LENGTH)),
                    ("BAD_PHRASE", json!(BAD_PHRASE)),
                ],
            },
        ),
        (
            "captions.ts",
            Module {
                interface: "Captions",
                docs: "A YouTube video's captions, over the host's relay to YouTube.",
                methods: caption_methods(cfg),
                asynchronous: true,
                constants: vec![],
            },
        ),
        (
            "taal.ts",
            Module {
                interface: "Taal",
                docs: "The Taal client, run on the window thread.",
                methods: taal_methods(cfg),
                asynchronous: true,
                constants: vec![
                    ("CARDS_PER_ANSWER", json!(CARDS_PER_ANSWER)),
                    ("SECONDS_PER_WORD", json!(SECONDS_PER_WORD)),
                    ("BAD_CODE", json!(BAD_CODE)),
                    ("REFUSED", json!(REFUSED)),
                ],
            },
        ),
    ]
}

/// Writes `src/lib/db/generated/` from scratch. `pnpm core:types` runs this.
#[test]
fn typescript() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/db/generated");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let cfg = Config::new().with_large_int("number").with_out_dir(&dir);

    visit_method_types(&mut Export(&cfg));
    EventType::export_all(&cfg).expect("export");
    ExportEnvelope::export_all(&cfg).expect("export");
    FsrsCardState::export_all(&cfg).expect("export");
    visit_llm_types(&mut Export(&cfg));
    Endpoint::export_all(&cfg).expect("export");
    LlmError::export_all(&cfg).expect("export");
    TokenUsage::export_all(&cfg).expect("export");
    ProgressStep::export_all(&cfg).expect("export");
    visit_challenge_types(&mut Export(&cfg));
    visit_sync_types(&mut Export(&cfg));
    visit_caption_types(&mut Export(&cfg));
    visit_taal_types(&mut Export(&cfg));
    std::fs::write(dir.join("Payloads.ts"), payloads(&cfg)).expect("write");

    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("read dir")
        .map(|entry| entry.expect("entry").path())
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    let index: String = names
        .iter()
        .map(|name| format!("export type * from './{name}';\n"))
        .collect();
    std::fs::write(dir.join("index.ts"), index).expect("write");
    let types = names.join(", ");
    for (file, module) in modules(&cfg) {
        let mut text = module.text(&types);
        if module.interface == "Backend" {
            // The Worker, the client and the test rig each build a forwarder per name.
            text.push_str("\nexport const BACKEND_METHODS = [\n");
            for method in &module.methods {
                let _ = writeln!(text, "  '{}',", method.name);
            }
            text.push_str("] as const;\n");
        }
        std::fs::write(dir.join(file), text).expect("write");
    }
}
