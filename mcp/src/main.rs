//! Serve a fixed source snapshot. No client input is interpreted as a path or command.

mod source;

use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    handler::server::common::reject_cursor,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, JsonObject,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
        ToolAnnotations,
    },
    service::RequestContext,
    transport::stdio,
};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const HEADER: &str = include_str!("../../nmap.h");
const README: &str = include_str!("../../README.md");
const CONFIGURE: &str = include_str!("../../configure.ac");

fn print_source_checksums() {
    for (name, contents) in [
        ("nmap.h", HEADER),
        ("README.md", README),
        ("configure.ac", CONFIGURE),
    ] {
        println!("{:x} *{name}", Sha256::digest(contents.as_bytes()));
    }
}

struct Record {
    tool: Tool,
    value: Value,
}

impl Record {
    fn new<T: Serialize + JsonSchema + 'static>(
        name: &'static str,
        title: &str,
        description: &'static str,
        value: T,
    ) -> Self {
        let input = JsonObject::from_iter([
            ("type".into(), json!("object")),
            ("properties".into(), json!({})),
            ("additionalProperties".into(), json!(false)),
        ]);
        let hints = ToolAnnotations::new()
            .read_only(true)
            .destructive(false)
            .idempotent(true)
            .open_world(false);
        Self {
            tool: Tool::new(name, description, input)
                .with_title(title)
                .with_annotations(hints)
                .with_output_schema::<T>(),
            value: json!(value),
        }
    }
}

struct Metadata {
    version: String,
    records: [Record; 3],
}

impl Metadata {
    fn load() -> Result<Self, String> {
        let version = source::version(HEADER)?;
        Ok(Self {
            version: version.version.clone(),
            records: [
                Record::new(
                    "nmap_system_version",
                    "Nmap source version",
                    "Read the default version and build number declared in nmap.h.",
                    version,
                ),
                Record::new(
                    "nmap_documentation",
                    "Project documentation",
                    "List the documentation, licensing and contribution references in README.md.",
                    source::documentation(README)?,
                ),
                Record::new(
                    "nmap_build_configuration",
                    "Build declarations",
                    "Read the Autoconf minimum version and declared outputs from configure.ac.",
                    source::build(CONFIGURE)?,
                ),
            ],
        })
    }

    fn catalog(&self) -> ListToolsResult {
        ListToolsResult::with_all_items(self.records.iter().map(|r| r.tool.clone()).collect())
    }
}

impl ServerHandler for Metadata {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(env!("CARGO_PKG_NAME"), &self.version))
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        Ok(self.catalog())
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if request.arguments.is_some_and(|args| !args.is_empty()) {
            return Err(ErrorData::invalid_params(
                "Metadata takes no arguments",
                None,
            ));
        }
        let record = self
            .records
            .iter()
            .find(|r| r.tool.name == request.name)
            .ok_or_else(|| ErrorData::invalid_params("Unknown metadata tool", None))?;
        Ok(CallToolResult::structured(record.value.clone()).into())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let metadata = Metadata::load()?;
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => {
            metadata.serve(stdio()).await?.waiting().await?;
        }
        (Some(flag), None) if flag == "--catalog" => {
            let catalog = json!({ "tools": metadata.catalog().tools });
            println!("{}", serde_json::to_string_pretty(&catalog)?);
        }
        (Some(flag), None) if flag == "--source-checksums" => print_source_checksums(),
        _ => return Err("Usage: nmap-metadata [--catalog | --source-checksums]".into()),
    }
    Ok(())
}
