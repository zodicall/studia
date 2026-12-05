use crate::{Result, ai, config, i18n::Lang, invalid, sources, store::Store, telegram};
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, Tool},
    service::RunningService,
    transport::{
        StreamableHttpClientTransport, TokioChildProcess,
        streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    future::Future,
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

pub const SETTINGS: &[(&str, &str, &str)] = &[
    ("COMMAND", "Sunucu yolu", "Server executable"),
    ("URL", "Yerel HTTP adresi", "Local HTTP URL"),
    ("PROFILE", "Google profili", "Google profile"),
    ("LANGUAGE", "Çıktı dili", "Output language"),
    (
        "QUERY_TIMEOUT",
        "Sorgu zaman aşımı (sn)",
        "Query timeout (s)",
    ),
    (
        "UPLOAD_TIMEOUT",
        "Aktarım zaman aşımı (sn)",
        "Upload timeout (s)",
    ),
    (
        "CONCURRENCY",
        "Sunucu sorgu sınırı",
        "Server query concurrency",
    ),
    (
        "DOWNLOAD_DIR",
        "Studio çıktı klasörü",
        "Studio download folder",
    ),
    (
        "DISABLED_GROUPS",
        "Kapalı araç grupları",
        "Disabled tool groups",
    ),
    ("DISABLED_TOOLS", "Kapalı araçlar", "Disabled tools"),
    (
        "ENABLED_TOOLS",
        "Yeniden açılan araçlar",
        "Re-enabled tools",
    ),
    ("DEBUG", "Tanılama (0/1)", "Diagnostics (0/1)"),
    ("BASE_URL", "Enterprise adresi", "Enterprise URL"),
    (
        "PROJECT_ID",
        "Enterprise proje kimliği",
        "Enterprise project ID",
    ),
    ("LOCATION", "Enterprise bölgesi", "Enterprise location"),
];

pub fn env_key(name: &str) -> String {
    format!("STUDIA_NOTEBOOKLM_{name}")
}

pub fn settings(root: &Path) -> BTreeMap<String, String> {
    let env = config::EnvLookup::from_root(root);
    SETTINGS
        .iter()
        .filter_map(|(name, _, _)| Some((name.to_string(), env.get(&env_key(name))?)))
        .collect()
}

pub fn login(root: &Path, lang: Lang) -> Result<()> {
    let values = settings(root);
    validate_settings(&values)?;
    let executable = config::find_cli_in_path("nlm").ok_or_else(|| {
        invalid(lang.pick(
            "nlm bulunamadı. Önce NotebookLM MCP paketini kur.",
            "nlm was not found. Install the NotebookLM MCP package first.",
        ))
    })?;
    let mut command = std::process::Command::new(executable);
    command.arg("login");
    if let Some(profile) = values.get("PROFILE").filter(|profile| !profile.is_empty()) {
        command.arg("--profile").arg(profile);
    }
    for key in config::SENSITIVE_ENV_VARS {
        command.env_remove(key);
    }
    command.env_remove("NOTEBOOKLM_COOKIES");
    for (setting, key) in [
        ("BASE_URL", "NOTEBOOKLM_BASE_URL"),
        ("PROJECT_ID", "NOTEBOOKLM_PROJECT_ID"),
        ("LOCATION", "NOTEBOOKLM_LOCATION"),
    ] {
        command.env_remove(key);
        if let Some(value) = values.get(setting).filter(|value| !value.is_empty()) {
            command.env(key, value);
        }
    }
    if command.status()?.success() {
        Ok(())
    } else {
        Err(invalid(lang.pick(
            "NotebookLM girişi tamamlanmadı.",
            "NotebookLM sign-in did not complete.",
        )))
    }
}

pub fn validate_settings(values: &BTreeMap<String, String>) -> Result<()> {
    for (key, value) in values.iter().filter(|(_, value)| !value.is_empty()) {
        let valid = match key.as_str() {
            "URL" => local_endpoint(value),
            "QUERY_TIMEOUT" | "UPLOAD_TIMEOUT" => {
                value.parse::<u64>().is_ok_and(|n| (1..=3600).contains(&n))
            }
            "CONCURRENCY" => value.parse::<u8>().is_ok_and(|n| n > 0),
            "DEBUG" => matches!(value.as_str(), "0" | "1"),
            "LOCATION" => matches!(value.as_str(), "global" | "us" | "eu"),
            "BASE_URL" => value == "https://notebook.cloud.google.com",
            _ => !value.chars().any(char::is_control),
        };
        if !valid {
            return Err(invalid(format!(
                "Geçersiz NotebookLM ayarı / Invalid NotebookLM setting: {key}."
            )));
        }
    }
    Ok(())
}

fn local_endpoint(value: &str) -> bool {
    let Some((authority, path)) = value
        .strip_prefix("http://")
        .and_then(|v| v.split_once('/'))
    else {
        return false;
    };
    let Some((host, port)) = authority.rsplit_once(':') else {
        return false;
    };
    matches!(host, "127.0.0.1" | "[::1]")
        && port.parse::<u16>().is_ok_and(|port| port > 0)
        && !path.is_empty()
        && !path.contains(['#', '?', '\\', '@'])
        && !path.chars().any(char::is_whitespace)
}

pub fn run<T>(future: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(future)
}

struct Client {
    service: RunningService<RoleClient, ()>,
    tools: Vec<Tool>,
    settings: BTreeMap<String, String>,
    profile: String,
    lang: Lang,
}

fn staging_root(root: &Path) -> PathBuf {
    root.join("data/notebooklm-upload")
}

fn download_root(root: &Path, settings: &BTreeMap<String, String>) -> PathBuf {
    settings.get("DOWNLOAD_DIR").map_or_else(
        || root.join("data/notebooklm-studio"),
        |path| root.join(path),
    )
}

fn seconds(settings: &BTreeMap<String, String>, key: &str, default: u64) -> u64 {
    settings
        .get(key)
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

fn query_slot(root: &Path, settings: &BTreeMap<String, String>, lang: Lang) -> Result<File> {
    let limit = seconds(settings, "CONCURRENCY", 8);
    (0..limit)
        .find_map(|slot| {
            telegram::open_listener_lock(&root.join(format!("data/notebooklm-queries/{slot}.lock")))
                .ok()
        })
        .ok_or_else(|| {
            invalid(lang.pick(
                "NotebookLM sorgu sınırı dolu. Açık işlerden birinin bitmesini bekle.",
                "The NotebookLM concurrency limit is reached. Wait for an active query to finish.",
            ))
        })
}

impl Client {
    async fn connect(root: &Path, lang: Lang, settings: BTreeMap<String, String>) -> Result<Self> {
        validate_settings(&settings)?;
        let connection = async {
            let service = if let Some(url) = settings.get("URL").filter(|url| !url.is_empty()) {
                let http = reqwest::Client::builder()
                    .no_proxy()
                    .redirect(reqwest::redirect::Policy::none())
                    .build()?;
                let transport = StreamableHttpClientTransport::with_client(
                    http,
                    StreamableHttpClientTransportConfig::with_uri(url.as_str()),
                );
                ().serve(transport).await?
            } else {
                let command = settings.get("COMMAND").filter(|s| !s.is_empty()).map_or_else(
                    || config::find_cli_in_path("notebooklm-mcp"),
                    |path| {
                        let resolved = root.join(path);
                        if resolved.is_file() {
                            Some(resolved)
                        } else {
                            config::find_cli_in_path(path)
                        }
                    },
                ).ok_or_else(|| invalid(lang.pick("notebooklm-mcp bulunamadı. AI Ayarları'nda çalıştırılabilir dosya yolunu seç.", "notebooklm-mcp was not found. Set the executable in AI Settings.")))?;
                let stage = staging_root(root);
                let output = download_root(root, &settings);
                config::ensure_private_dir(&stage)?;
                let mut process = tokio::process::Command::new(command);
                process
                    .arg("--transport")
                    .arg("stdio")
                    .current_dir(std::env::temp_dir())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);
                for key in config::SENSITIVE_ENV_VARS {
                    process.env_remove(key);
                }
                for key in [
                    "NOTEBOOKLM_COOKIES",
                    "NOTEBOOKLM_ALLOW_EXTERNAL_BIND",
                    "NOTEBOOKLM_MCP_DEBUG",
                    "NOTEBOOKLM_BASE_URL",
                    "NOTEBOOKLM_PROJECT_ID",
                    "NOTEBOOKLM_LOCATION",
                ] {
                    process.env_remove(key);
                }
                process.env("NOTEBOOKLM_ALLOWED_FILE_DIRS", stage.canonicalize()?);
                process.env("NOTEBOOKLM_DOWNLOAD_DIR", output);
                for (setting, env) in [
                    ("LANGUAGE", "NOTEBOOKLM_HL"),
                    ("QUERY_TIMEOUT", "NOTEBOOKLM_QUERY_TIMEOUT"),
                    ("CONCURRENCY", "NOTEBOOKLM_ASYNC_QUERY_MAX_INFLIGHT"),
                    ("DISABLED_GROUPS", "NOTEBOOKLM_DISABLED_GROUPS"),
                    ("DISABLED_TOOLS", "NOTEBOOKLM_DISABLED_TOOLS"),
                    ("ENABLED_TOOLS", "NOTEBOOKLM_ENABLED_TOOLS"),
                    ("BASE_URL", "NOTEBOOKLM_BASE_URL"),
                    ("PROJECT_ID", "NOTEBOOKLM_PROJECT_ID"),
                    ("LOCATION", "NOTEBOOKLM_LOCATION"),
                ] {
                    if let Some(value) = settings.get(setting).filter(|value| !value.is_empty()) {
                        process.env(env, value);
                    }
                }
                if settings.get("DEBUG").is_some_and(|s| s == "1") {
                    process.arg("--debug");
                }
                ().serve(TokioChildProcess::new(process)?).await?
            };
            let tools = service.list_all_tools().await?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>((service, tools))
        };
        let (service, tools) = tokio::time::timeout(Duration::from_secs(20), connection)
            .await
            .map_err(|_| {
                invalid(lang.pick(
                    "NotebookLM bağlantısı zaman aşımına uğradı.",
                    "NotebookLM connection timed out.",
                ))
            })??;
        let mut client = Self {
            service,
            tools,
            settings,
            profile: String::new(),
            lang,
        };
        let requested = client
            .settings
            .get("PROFILE")
            .filter(|name| !name.is_empty())
            .cloned();
        if let Some(name) = requested
            .as_ref()
            .filter(|_| client.settings.get("URL").is_none_or(String::is_empty))
        {
            client
                .call("profile", json!({"action":"switch", "name":name}), 20)
                .await?;
        }
        let profile = client.call("profile", json!({"action":"list"}), 20).await?;
        client.profile = active_profile(&profile).ok_or_else(|| {
            invalid(lang.pick(
                "Etkin NotebookLM profili bulunamadı. Önce nlm login ile giriş yap.",
                "No active NotebookLM profile. Sign in with nlm login first.",
            ))
        })?;
        if requested.is_some_and(|name| client.profile.split('\n').next() != Some(name.as_str())) {
            return Err(invalid(lang.pick(
                "NotebookLM profili seçilen hesapla eşleşmiyor.",
                "The active NotebookLM profile does not match the selected account.",
            )));
        }
        Ok(client)
    }

    fn supports(&self, name: &str, param: &str) -> bool {
        self.tools.iter().any(|tool| {
            tool.name == name
                && tool
                    .input_schema
                    .get("properties")
                    .and_then(|value| value.get(param))
                    .is_some()
        })
    }

    async fn call(&self, tool: &'static str, args: Value, timeout: u64) -> Result<Value> {
        if !self.tools.iter().any(|item| item.name == tool) {
            return Err(invalid(format!(
                "{}: {tool}",
                self.lang.pick(
                    "NotebookLM aracı kullanılamıyor",
                    "NotebookLM tool unavailable"
                )
            )));
        }
        let args = args
            .as_object()
            .ok_or_else(|| invalid("Invalid MCP arguments."))?
            .clone();
        let result = tokio::time::timeout(
            Duration::from_secs(timeout),
            self.service
                .call_tool(CallToolRequestParams::new(tool).with_arguments(args)),
        )
        .await
        .map_err(|_| {
            invalid(format!(
                "{}: {tool}",
                self.lang
                    .pick("NotebookLM zaman aşımı", "NotebookLM request timed out")
            ))
        })?
        .map_err(|_| {
            invalid(format!(
                "{}: {tool}",
                self.lang
                    .pick("NotebookLM bağlantı hatası", "NotebookLM connection error")
            ))
        })?;
        let value = result
            .structured_content
            .or_else(|| {
                result
                    .content
                    .iter()
                    .filter_map(|item| item.as_text())
                    .find_map(|item| serde_json::from_str(&item.text).ok())
            })
            .ok_or_else(|| invalid(format!("Invalid NotebookLM response: {tool}")))?;
        if result.is_error == Some(true)
            || matches!(
                value.get("status").and_then(Value::as_str),
                Some("error" | "failed")
            )
        {
            return Err(tool_error(tool, &value, self.lang));
        }
        Ok(value)
    }

    async fn notebook(&self, id: &str) -> Result<Value> {
        self.call("notebook_get", json!({"notebook_id":id}), 30)
            .await
    }
}

/// NotebookLM, bu uzunluğun üzerindeki sorguları `invalid_argument` ile reddediyor
/// (ölçüm: ~5 bin karakter geçti, ~8 bin reddedildi).
pub(crate) const MAX_QUERY_CHARS: usize = 6_000;

fn query_too_long(lang: Lang) -> Box<dyn std::error::Error + Send + Sync> {
    invalid(lang.pick(
        "İstek NotebookLM için çok uzun. Sohbeti kısaltıp yeniden dene.",
        "The request is too long for NotebookLM. Shorten the conversation and retry.",
    ))
}

fn tool_error(tool: &str, value: &Value, lang: Lang) -> Box<dyn std::error::Error + Send + Sync> {
    let info = value.to_string().to_ascii_lowercase();
    let code = value
        .pointer("/error_details/debug_code")
        .and_then(Value::as_str);
    if tool == "notebook_query" && code == Some("query_invalid_argument") {
        return invalid(format!(
            "{} ({tool})",
            lang.pick(
                "NotebookLM sorguyu reddetti; istek çok uzun ya da kaynak seçimi geçersiz olabilir",
                "NotebookLM rejected the query; it may be too long or the source selection may be invalid",
            )
        ));
    }
    let message = if ["quota", "rate limit", "429", "resource_exhausted"]
        .iter()
        .any(|part| info.contains(part))
    {
        lang.pick(
            "NotebookLM kotası veya hız sınırı doldu. Kullanım ekranından kontrol et.",
            "NotebookLM quota or rate limit reached. Check the NotebookLM Usage page.",
        )
    } else if ["sign in", "authentication", "unauthenticated", "expired"]
        .iter()
        .any(|part| info.contains(part))
    {
        lang.pick(
            "NotebookLM oturumu geçersiz. nlm login ile yeniden giriş yap.",
            "NotebookLM session is invalid. Sign in again with nlm login.",
        )
    } else if [
        "permission",
        "not found",
        "not accessible",
        "access denied",
        "not supported",
    ]
    .iter()
    .any(|part| info.contains(part))
    {
        lang.pick(
            "NotebookLM bu deftere veya işleme erişim vermedi.",
            "NotebookLM denied access to this notebook or operation.",
        )
    } else {
        lang.pick("NotebookLM işlemi başarısız", "NotebookLM operation failed")
    };
    invalid(format!("{message} ({tool})"))
}

fn active_profile(value: &Value) -> Option<String> {
    let profiles = value.get("profiles")?.as_array()?;
    let active = value
        .pointer("/active/profile")
        .or_else(|| value.get("active_profile"))
        .and_then(Value::as_str);
    let profile = profiles.iter().find(|profile| {
        profile.get("is_active").and_then(Value::as_bool) == Some(true)
            || active.is_some() && profile.get("name").and_then(Value::as_str) == active
    })?;
    let name = profile.get("name").and_then(Value::as_str).or(active)?;
    let account = profile
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Some(format!("{name}\n{account}"))
}

pub fn status(root: &Path, lang: Lang, values: BTreeMap<String, String>) -> Result<String> {
    let root = root.canonicalize()?;
    run(async {
        let client = Client::connect(&root, lang, values).await?;
        let list = client
            .call("notebook_list", json!({"max_results":1}), 30)
            .await?;
        let count = list.get("total").and_then(Value::as_u64);
        let info = client.service.peer_info();
        let version = info
            .as_ref()
            .and_then(|info| info.server_info.as_ref())
            .map_or("?", |info| info.version.as_str());
        let profile = client.profile.split('\n').next().unwrap_or_default();
        let tools = client
            .tools
            .iter()
            .map(|tool| tool.name.as_ref())
            .collect::<Vec<_>>()
            .join(", ");
        Ok(format!(
            "NotebookLM MCP {version}\n{}: {profile}\n{}: {}\n{}: {tools}",
            lang.pick("Profil", "Profile"),
            lang.pick("Defter erişimi", "Notebook access"),
            count.map_or_else(|| "✓".into(), |count| count.to_string()),
            lang.pick("Araçlar", "Tools")
        ))
    })
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Binding {
    notebook: String,
    profile: String,
    endpoint: String,
    auto: bool,
    extensions: Vec<String>,
}

fn binding_key(subject: &str) -> String {
    format!("notebooklm:binding:{subject}")
}

fn binding(store: &Store, subject: &str) -> Result<Option<Binding>> {
    store
        .state(&binding_key(subject))?
        .map(|raw| serde_json::from_str(&raw).map_err(Into::into))
        .transpose()
}

fn endpoint(client: &Client) -> String {
    client
        .settings
        .get("URL")
        .or_else(|| client.settings.get("BASE_URL"))
        .cloned()
        .unwrap_or_default()
        + "/"
        + client.settings.get("PROJECT_ID").map_or("", String::as_str)
        + "/"
        + client.settings.get("LOCATION").map_or("", String::as_str)
}

fn check_binding(client: &Client, store: &Store, subject: &str) -> Result<Binding> {
    let binding = binding(store, subject)?.ok_or_else(|| {
        invalid(client.lang.pick(
            "Bu ders için NotebookLM defteri seç. AI Ayarları (F5) veya /notebooklm bind komutunu kullan.",
            "Choose a NotebookLM notebook for this course. Open AI Settings (F5) or use /notebooklm bind.",
        ))
    })?;
    if binding.profile != profile_key(client) || binding.endpoint != endpoint(client) {
        return Err(invalid(client.lang.pick(
            "NotebookLM hesabı değişti. Dersin defter bağlantısını yeniden doğrula.",
            "The NotebookLM account changed. Rebind the course to verify notebook access.",
        )));
    }
    Ok(binding)
}

pub(crate) fn course_notebook(store: &Store, subject: &str) -> Result<Option<String>> {
    Ok(binding(store, subject)?.map(|binding| binding.notebook))
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct NotebookSummary {
    pub id: String,
    pub title: String,
}

async fn notebooks(client: &Client) -> Result<Vec<NotebookSummary>> {
    let result = client
        .call("notebook_list", json!({"max_results":500}), 30)
        .await?;
    let rows = result
        .get("notebooks")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("NotebookLM did not return notebooks."))?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            Some(NotebookSummary {
                id: identifier(row)?.to_owned(),
                title: row.get("title")?.as_str()?.to_owned(),
            })
        })
        .collect())
}

pub(crate) fn list_notebooks(
    root: &Path,
    lang: Lang,
    values: BTreeMap<String, String>,
) -> Result<Vec<NotebookSummary>> {
    let root = root.canonicalize()?;
    run(async {
        let client = Client::connect(&root, lang, values).await?;
        notebooks(&client).await
    })
}

fn profile_key(client: &Client) -> String {
    format!("{:x}", Sha256::digest(client.profile.as_bytes()))
}

const EXTENSIONS: [&str; 4] = ["pdf", "docx", "md", "txt"];

fn manifest_key(subject: &str, binding: &Binding) -> String {
    let fingerprint = Sha256::digest(
        json!([subject, binding.profile, binding.endpoint, binding.notebook]).to_string(),
    );
    format!("notebooklm:sources:{fingerprint:x}")
}

#[derive(Serialize, Deserialize)]
struct Upload {
    title: String,
    id: Option<String>,
    ready: bool,
}

type Manifest = BTreeMap<String, Vec<Upload>>;

fn manifest(store: &Store, key: &str) -> Result<Manifest> {
    match store.state(key)? {
        Some(raw) => Ok(serde_json::from_str(&raw)?),
        None => Ok(BTreeMap::new()),
    }
}

fn digest_file(path: &Path) -> Result<String> {
    let mut reader = File::open(path)?;
    let mut digest = Sha256::new();
    std::io::copy(&mut reader, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

fn upload_title(relative: &str, hash: &str, path: &Path) -> String {
    let identity = Sha256::digest(relative.as_bytes());
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|part| part.to_str())
        .unwrap_or("source")
        .chars()
        .take(60)
        .collect::<String>();
    format!(
        "{stem} - studia-{:.12}-{:.12}.{extension}",
        format!("{identity:x}"),
        hash
    )
}

fn sources_in(value: &Value) -> Result<&[Value]> {
    value
        .get("sources")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("NotebookLM did not return a source list."))
}

fn identifier(value: &Value) -> Option<&str> {
    value
        .get("id")
        .or_else(|| value.get("source_id"))
        .or_else(|| value.get("notebook_id"))
        .and_then(Value::as_str)
}

fn selected_sources(
    remote: &[Value],
    manifest: &Manifest,
    files: &BTreeSet<String>,
) -> Vec<String> {
    let managed: BTreeSet<&str> = manifest
        .values()
        .flatten()
        .filter_map(|upload| upload.id.as_deref())
        .collect();
    let active: BTreeSet<&str> = manifest
        .iter()
        .filter(|(path, _)| files.contains(*path))
        .filter_map(|(_, versions)| versions.iter().rev().find(|upload| upload.ready))
        .filter_map(|upload| upload.id.as_deref())
        .collect();
    let unfinished: BTreeSet<&str> = manifest
        .values()
        .flatten()
        .filter(|upload| !upload.ready)
        .map(|upload| upload.title.as_str())
        .collect();
    remote
        .iter()
        .filter(|source| {
            !source
                .get("title")
                .and_then(Value::as_str)
                .is_some_and(|title| unfinished.contains(title))
        })
        .filter_map(identifier)
        .filter(|id| !managed.contains(id) || active.contains(id))
        .map(str::to_owned)
        .collect()
}

fn files_for(root: &Path, subject: &str, binding: &Binding) -> Result<BTreeMap<String, PathBuf>> {
    let (course, files) = sources::course_files(root, subject)?;
    files
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    binding
                        .extensions
                        .iter()
                        .any(|allowed| allowed.eq_ignore_ascii_case(ext))
                })
        })
        .map(|path| {
            let name = path
                .strip_prefix(&course)?
                .to_str()
                .ok_or_else(|| invalid("Source path must be valid UTF-8."))?
                .replace('\\', "/");
            let resolved = path.canonicalize()?;
            if !resolved.starts_with(&course) {
                return Err(invalid(
                    "NotebookLM source is outside the course directory.",
                ));
            }
            Ok((name, resolved))
        })
        .collect()
}

async fn sync_files(
    client: &Client,
    root: &Path,
    store: &Store,
    subject: &str,
    binding: &Binding,
    apply: bool,
) -> Result<String> {
    let _lock = apply
        .then(|| telegram::open_listener_lock(&root.join("data/notebooklm.lock")))
        .transpose()?;
    if apply && &check_binding(client, store, subject)? != binding {
        return Err(invalid(client.lang.pick(
            "Ders bağlantısı değişti. Eşitlemeyi yeniden başlat.",
            "Course binding changed. Start sync again.",
        )));
    }
    let key = manifest_key(subject, binding);
    let mut manifest = manifest(store, &key)?;
    let remote = client.notebook(&binding.notebook).await?;
    let current = sources_in(&remote)?;
    let files = files_for(root, subject, binding)?;
    let mut report = vec![format!(
        "{}: {}",
        client.lang.pick("Defterdeki kaynaklar", "Notebook sources"),
        current.len()
    )];
    for (relative, path) in &files {
        if fs::metadata(path)?.len() > 200 * 1024 * 1024 {
            report.push(format!(
                "{}: {relative}",
                client.lang.pick(
                    "Dosya 200 MiB sınırını aşıyor",
                    "File exceeds the 200 MiB limit"
                )
            ));
            continue;
        }
        let hash = digest_file(path)?;
        let title = upload_title(relative, &hash, path);
        let previous = manifest
            .get(relative)
            .and_then(|versions| versions.iter().position(|upload| upload.title == title));
        let match_by_title = current
            .iter()
            .filter(|source| source.get("title").and_then(Value::as_str) == Some(&title))
            .collect::<Vec<_>>();
        if let Some(position) = previous {
            let versions = manifest
                .get_mut(relative)
                .ok_or_else(|| invalid("Upload record disappeared."))?;
            if versions[position].ready
                && current
                    .iter()
                    .any(|item| identifier(item) == versions[position].id.as_deref())
            {
                if apply && position + 1 < versions.len() {
                    let active = versions.remove(position);
                    versions.push(active);
                    store.set_state(&key, &serde_json::to_string(&manifest)?)?;
                }
                continue;
            }
            let upload = &mut versions[position];
            if apply
                && !upload.ready
                && let [source] = match_by_title.as_slice()
                && let Some(id) = identifier(source)
                && client
                    .call("source_get_content", json!({"source_id":id}), 30)
                    .await
                    .is_ok_and(|value| {
                        value
                            .get("content")
                            .and_then(Value::as_str)
                            .is_some_and(|text| !text.trim().is_empty())
                    })
            {
                upload.id = Some(id.to_owned());
                upload.ready = true;
                store.set_state(&key, &serde_json::to_string(&manifest)?)?;
                report.push(format!(
                    "{}: {relative}",
                    client.lang.pick("Hazır", "Ready")
                ));
                continue;
            }
            report.push(format!(
                "{}: {relative}",
                client.lang.pick(
                    "Eşitleme sonucu belirsiz veya kaynak kaldırılmış",
                    "Upload pending reconciliation or source removed"
                )
            ));
            continue;
        }
        if !apply {
            report.push(format!(
                "{}: {relative}",
                client.lang.pick("Yüklenecek", "Will upload")
            ));
            continue;
        }
        let staging_root = staging_root(root);
        config::ensure_private_dir(&staging_root)?;
        let staging = tempfile::tempdir_in(staging_root)?;
        let copied = staging.path().join(&title);
        fs::copy(path, &copied)?;
        if digest_file(&copied)? != hash {
            return Err(invalid("Source file changed during synchronization."));
        }
        manifest.entry(relative.clone()).or_default().push(Upload {
            title: title.clone(),
            id: None,
            ready: false,
        });
        store.set_state(&key, &serde_json::to_string(&manifest)?)?;
        let timeout = seconds(&client.settings, "UPLOAD_TIMEOUT", 120);
        let result = client
            .call(
                "source_add",
                json!({
                    "notebook_id":binding.notebook, "source_type":"file", "file_path":copied,
                    "wait":true, "wait_timeout":timeout
                }),
                timeout + 30,
            )
            .await?;
        let id = identifier(&result)
            .or_else(|| result.get("source").and_then(identifier))
            .ok_or_else(|| invalid("NotebookLM did not return a source ID."))?;
        let upload = manifest
            .get_mut(relative)
            .and_then(|versions| versions.last_mut())
            .ok_or_else(|| invalid("Upload record disappeared."))?;
        upload.id = Some(id.into());
        upload.ready = result.get("ready").and_then(Value::as_bool).unwrap_or(true);
        let label = if upload.ready {
            client.lang.pick("Hazır", "Ready")
        } else {
            client.lang.pick("İşleniyor", "Processing")
        };
        report.push(format!("{label}: {relative}"));
        store.set_state(&key, &serde_json::to_string(&manifest)?)?;
    }
    for path in manifest.keys().filter(|path| !files.contains_key(*path)) {
        report.push(format!(
            "{}: {path}",
            client.lang.pick("Yerelde bulunamadı", "Missing locally")
        ));
    }
    Ok(report.join("\n"))
}

pub fn generate(
    root: &Path,
    subject: &str,
    lang: Lang,
    prompt: &str,
    schema: &str,
    citations: bool,
) -> Result<String> {
    let root = root.canonicalize()?;
    let store = Store::open(&root.join("data/studia.db"))?;
    let values = settings(&root);
    run(async {
        let client = Client::connect(&root, lang, values).await?;
        let binding = check_binding(&client, &store, subject)?;
        if binding.auto {
            sync_files(&client, &root, &store, subject, &binding, true).await?;
        }
        let remote = client.notebook(&binding.notebook).await?;
        let remote = sources_in(&remote)?;
        let saved = manifest(&store, &manifest_key(subject, &binding))?;
        let files = files_for(&root, subject, &binding)?.into_keys().collect();
        let refs = selected_sources(remote, &saved, &files);
        if refs.is_empty() {
            return Err(invalid(lang.pick(
                "Defterde kullanılabilir kaynak yok. Önce bir ders kaynağı ekle veya eşitle.",
                "There are no usable notebook sources. Add or sync a course source first.",
            )));
        }
        if refs.len() != remote.len() && !client.supports("notebook_query", "source_ids") {
            return Err(invalid(lang.pick(
                "Bu MCP sürümü etkin kaynakları seçemiyor.",
                "This MCP version cannot select active sources.",
            )));
        }
        let mut args = json!({"notebook_id":binding.notebook, "query":prompt});
        if client.supports("notebook_query", "source_ids") {
            args["source_ids"] = json!(refs);
        }
        if client.supports("notebook_query", "new_conversation") {
            args["new_conversation"] = json!(true);
        }
        let timeout = seconds(&client.settings, "QUERY_TIMEOUT", 120);
        let _slot = query_slot(&root, &client.settings, lang)?;
        if client.supports("notebook_query", "timeout") {
            args["timeout"] = json!(timeout);
        }
        let instruction = lang.pick("Yalnız aşağıdaki şemaya uygun bir JSON nesnesi döndür. Defterin seçili kaynaklarını kullan.", "Return only a JSON object matching this schema. Use the notebook's selected sources.");
        let output_language = client
            .settings
            .get("LANGUAGE")
            .filter(|_| citations)
            .map_or_else(String::new, |language| {
                format!(
                    "\n{}: {language}",
                    lang.pick("Yanıt dili", "Response language")
                )
            });
        let retry_query = format!("{prompt}\n\n{instruction} JSON{output_language}\n{schema}");
        if retry_query.chars().count() > MAX_QUERY_CHARS {
            return Err(query_too_long(lang));
        }
        args["query"] = json!(format!(
            "{prompt}\n\n{instruction}{output_language}\n{schema}"
        ));
        let mut result = client
            .call("notebook_query", args.clone(), timeout + 15)
            .await?;
        let mut raw = extract_answer(&result, schema, citations, remote, lang)?;
        if !valid_output(schema, &raw) {
            args["query"] = json!(retry_query);
            result = client.call("notebook_query", args, timeout + 15).await?;
            raw = extract_answer(&result, schema, citations, remote, lang)?;
        }
        if !valid_output(schema, &raw) {
            return Err(invalid(lang.pick(
                "NotebookLM beklenen çıktı biçimini döndürmedi.",
                "NotebookLM did not return the expected output format.",
            )));
        }
        Ok(raw)
    })
}

fn valid_output(schema: &str, raw: &str) -> bool {
    let (Ok(parsed_schema), Ok(data)) = (
        serde_json::from_str::<Value>(schema),
        serde_json::from_str::<Value>(ai::strip_code_fence(raw)),
    ) else {
        return false;
    };
    if !schema_shape(&parsed_schema, &data) {
        return false;
    }
    let props = &parsed_schema["properties"];
    if props.get("reply").is_some() {
        ai::parse_plan_chat(raw).is_ok()
    } else if let Some(days) = props.pointer("/days/minItems").and_then(Value::as_u64) {
        ai::parse_plan(raw, days as usize).is_ok()
    } else if [
        "route",
        "needs_update",
        "lesson",
        "cards",
        "questions",
        "answer",
    ]
    .iter()
    .any(|key| props.get(key).is_some())
    {
        ai::valid_for_schema(schema, raw)
    } else {
        true
    }
}

fn schema_shape(schema: &Value, data: &Value) -> bool {
    if !match schema.get("type").and_then(Value::as_str) {
        Some("object") => data.is_object(),
        Some("array") => data.is_array(),
        Some("string") => data.is_string(),
        Some("integer") => data.as_i64().is_some(),
        Some("number") => data.is_number(),
        Some("boolean") => data.is_boolean(),
        Some("null") => data.is_null(),
        _ => true,
    } {
        return false;
    }
    if schema
        .get("required")
        .and_then(Value::as_array)
        .is_some_and(|keys| {
            keys.iter()
                .filter_map(Value::as_str)
                .any(|key| data.get(key).is_none())
        })
        || schema
            .get("enum")
            .and_then(Value::as_array)
            .is_some_and(|allowed| !allowed.contains(data))
    {
        return false;
    }
    if let (Some(items), Some(values)) = (schema.get("items"), data.as_array()) {
        return values.len()
            >= schema.get("minItems").and_then(Value::as_u64).unwrap_or(0) as usize
            && values.len()
                <= schema
                    .get("maxItems")
                    .and_then(Value::as_u64)
                    .unwrap_or(u64::MAX) as usize
            && values.iter().all(|value| schema_shape(items, value));
    }
    schema
        .get("properties")
        .and_then(Value::as_object)
        .is_none_or(|properties| {
            properties
                .iter()
                .all(|(key, shape)| data.get(key).is_none_or(|value| schema_shape(shape, value)))
        })
}

pub fn course_status(root: &Path, subject: &str, lang: Lang) -> Result<String> {
    let store = Store::open(&root.join("data/studia.db"))?;
    Ok(match binding(&store, subject)? {
        Some(binding) => format!(
            "{}: {}\n{}: {}",
            lang.pick("Defter", "Notebook"),
            binding.notebook,
            lang.pick("Otomatik eşitleme", "Automatic sync"),
            if binding.auto {
                lang.pick("Açık", "On")
            } else {
                lang.pick("Kapalı", "Off")
            }
        ),
        None => lang
            .pick(
                "Bu ders NotebookLM'e bağlı değil.",
                "This course is not linked to NotebookLM.",
            )
            .into(),
    })
}

pub fn sync_after_index(root: &Path, subject: &str, lang: Lang) -> Result<Option<String>> {
    if !ai::notebooklm_selected(root) {
        return Ok(None);
    }
    let store = Store::open(&root.join("data/studia.db"))?;
    if !binding(&store, subject)?.is_some_and(|binding| binding.auto) {
        return Ok(None);
    }
    command(root, Some(subject), &["sync", "--apply"], lang).map(Some)
}

pub fn command(root: &Path, subject: Option<&str>, args: &[&str], lang: Lang) -> Result<String> {
    command_with_settings(root, subject, args, lang, settings(root))
}

pub(crate) fn command_with_settings(
    root: &Path,
    subject: Option<&str>,
    args: &[&str],
    lang: Lang,
    values: BTreeMap<String, String>,
) -> Result<String> {
    let root = root.canonicalize()?;
    let [action, tail @ ..] = args else {
        return Ok(help(lang).into());
    };
    if *action == "status" && tail.is_empty() {
        let mut output = status(&root, lang, values)?;
        if let Some(subject) = subject {
            output.push_str(&format!("\n{}", course_status(&root, subject, lang)?));
        }
        return Ok(output);
    }
    let mut store = Store::open(&root.join("data/studia.db"))?;
    if *action == "help" {
        return Ok(help(lang).into());
    }
    run(async {
        let client = Client::connect(&root, lang, values).await?;
        if *action == "list" && tail.is_empty() {
            return Ok(notebooks(&client)
                .await?
                .into_iter()
                .map(|notebook| format!("{}  {}", notebook.id, notebook.title))
                .collect::<Vec<_>>()
                .join("\n"));
        }
        if *action == "profiles" && tail.is_empty() {
            let result = client.call("profile", json!({"action":"list"}), 20).await?;
            return Ok(result
                .get("profiles")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|profile| profile.get("name").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n"));
        }
        if *action == "refresh-auth" && tail.is_empty() {
            client.call("refresh_auth", json!({}), 75).await?;
            return Ok(lang
                .pick(
                    "NotebookLM oturumu doğrulandı.",
                    "NotebookLM session verified.",
                )
                .into());
        }
        if *action == "usage" && tail.is_empty() {
            let value = client.call("usage_get", json!({}), 30).await?;
            let tier = value.get("tier").and_then(Value::as_str).unwrap_or("?");
            let mut lines = vec![format!("{}: {tier}", lang.pick("Plan", "Plan"))];
            for window in value
                .get("windows")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let label = match window.get("window").and_then(Value::as_str) {
                    Some("rolling") => lang.pick("Kısa dönem", "Rolling window"),
                    Some("weekly") => lang.pick("Haftalık", "Weekly"),
                    _ => lang.pick("Pencere", "Window"),
                };
                let remaining = window
                    .get("percent_remaining")
                    .and_then(Value::as_f64)
                    .map_or("?".into(), |value| format!("{value:.0}%"));
                let reset = window
                    .get("resets_at")
                    .and_then(Value::as_str)
                    .unwrap_or("?");
                lines.push(format!(
                    "{label} · {}: {remaining} · {}: {reset}",
                    lang.pick("Kalan", "Remaining"),
                    lang.pick("Yenileme (UTC)", "Reset (UTC)")
                ));
            }
            return Ok(lines.join("\n"));
        }
        let subject =
            subject.ok_or_else(|| invalid(lang.pick("Bir ders seç.", "Select a course.")))?;
        crate::course::validate_identifier(subject)?;
        if !sources::subjects(&root)?.iter().any(|name| name == subject) {
            return Err(invalid(lang.pick("Ders bulunamadı.", "Course not found.")));
        }
        match (*action, tail) {
            ("bind", [id]) | ("create", [id]) => {
                let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
                let notebook = if *action == "create" {
                    let result = client
                        .call("notebook_create", json!({"title":id}), 30)
                        .await?;
                    result
                        .get("notebook_id")
                        .and_then(Value::as_str)
                        .or_else(|| result.get("notebook").and_then(identifier))
                        .ok_or_else(|| invalid("NotebookLM did not return a notebook ID."))?
                        .to_owned()
                } else {
                    (*id).to_owned()
                };
                let info = client.notebook(&notebook).await?;
                let notebook = info
                    .get("notebook")
                    .and_then(identifier)
                    .unwrap_or(&notebook)
                    .to_owned();
                let mut new = Binding {
                    notebook,
                    profile: profile_key(&client),
                    endpoint: endpoint(&client),
                    auto: false,
                    extensions: EXTENSIONS.iter().map(|ext| (*ext).to_owned()).collect(),
                };
                let current_key = binding_key(subject);
                for (key, value) in store.state_entries("notebooklm:binding:")? {
                    if key != current_key {
                        let other: Binding = serde_json::from_str(&value)?;
                        if other.notebook == new.notebook
                            && other.profile == new.profile
                            && other.endpoint == new.endpoint
                        {
                            return Err(invalid(lang.pick("Bu defter bu çalışma alanında başka bir derse bağlı.", "This notebook is already linked to another course in this workspace.")));
                        }
                    }
                }
                if let Some(old) = binding(&store, subject)?.filter(|old| {
                    old.notebook == new.notebook
                        && old.profile == new.profile
                        && old.endpoint == new.endpoint
                }) {
                    new.auto = old.auto;
                    new.extensions = old.extensions;
                }
                store.set_state(&current_key, &serde_json::to_string(&new)?)?;
                course_status(&root, subject, lang)
            }
            ("sync", [] | ["--apply"]) => {
                let binding = check_binding(&client, &store, subject)?;
                sync_files(&client, &root, &store, subject, &binding, !tail.is_empty()).await
            }
            ("sync", ["retry", path @ .., "--apply"]) if !path.is_empty() => {
                let lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
                let binding = check_binding(&client, &store, subject)?;
                let relative = path.join(" ");
                let key = manifest_key(subject, &binding);
                let mut saved = manifest(&store, &key)?;
                let current = files_for(&root, subject, &binding)?;
                let local = current
                    .get(&relative)
                    .ok_or_else(|| invalid("Course source file not found."))?;
                let title = upload_title(&relative, &digest_file(local)?, local);
                let versions = saved
                    .get_mut(&relative)
                    .ok_or_else(|| invalid("There is no pending upload for this source."))?;
                let pending = versions
                    .iter()
                    .position(|upload| upload.title == title && !upload.ready)
                    .ok_or_else(|| invalid("There is no pending upload for this file version."))?;
                let notebook = client.notebook(&binding.notebook).await?;
                if sources_in(&notebook)?.iter().any(|source| {
                    source.get("title").and_then(Value::as_str) == Some(&title)
                        || versions[pending].id.is_some()
                            && identifier(source) == versions[pending].id.as_deref()
                }) {
                    return Err(invalid(lang.pick("Kaynak defterde görünüyor. Normal eşitlemeyle hazır duruma gelmesini bekle.", "The source is already visible in the notebook. Use normal sync to reconcile it.")));
                }
                versions.remove(pending);
                store.set_state(&key, &serde_json::to_string(&saved)?)?;
                drop(lock);
                sync_files(&client, &root, &store, subject, &binding, true).await
            }
            ("sync", ["adopt", id, "--apply"]) => {
                let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
                let binding = check_binding(&client, &store, subject)?;
                let notebook = client.notebook(&binding.notebook).await?;
                let title = sources_in(&notebook)?
                    .iter()
                    .find(|source| identifier(source) == Some(*id))
                    .and_then(|source| source.get("title"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("Source not found in this notebook."))?;
                let key = manifest_key(subject, &binding);
                let mut saved = manifest(&store, &key)?;
                let upload = saved
                    .values_mut()
                    .flatten()
                    .find(|upload| upload.title == title && !upload.ready)
                    .ok_or_else(|| invalid("Source does not match a pending Studia upload."))?;
                upload.id = Some((*id).to_owned());
                upload.ready = true;
                store.set_state(&key, &serde_json::to_string(&saved)?)?;
                Ok(lang
                    .pick(
                        "Kaynak eşleştirildi.",
                        "Source matched to the pending upload.",
                    )
                    .into())
            }
            ("sources", []) => {
                let binding = check_binding(&client, &store, subject)?;
                let notebook = client.notebook(&binding.notebook).await?;
                let source_manifest = manifest(&store, &manifest_key(subject, &binding))?;
                let managed = source_manifest
                    .values()
                    .flatten()
                    .filter_map(|upload| upload.id.as_deref())
                    .collect::<BTreeSet<_>>();
                let lines = sources_in(&notebook)?
                    .iter()
                    .filter_map(|source| {
                        let id = identifier(source)?;
                        let title = source.get("title").and_then(Value::as_str).unwrap_or("?");
                        let owner = if managed.contains(id) {
                            " (Studia)"
                        } else {
                            ""
                        };
                        Some(format!("{id}  {title}{owner}"))
                    })
                    .collect::<Vec<_>>();
                Ok(lines.join("\n"))
            }
            ("remove", [id] | [id, "--apply"]) => {
                let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
                let binding = check_binding(&client, &store, subject)?;
                let saved = manifest(&store, &manifest_key(subject, &binding))?;
                let upload = saved
                    .values()
                    .flatten()
                    .find(|upload| upload.id.as_deref() == Some(*id))
                    .ok_or_else(|| {
                        invalid(lang.pick(
                            "Bu kaynak Studia tarafından yönetilmiyor.",
                            "This source is not managed by Studia.",
                        ))
                    })?;
                if tail.len() == 1 {
                    return Ok(format!(
                        "{}: {}\n/notebooklm remove {id} --apply",
                        lang.pick("Kaldırılacak kaynak", "Source to remove"),
                        upload.title
                    ));
                }
                let notebook = client.notebook(&binding.notebook).await?;
                if sources_in(&notebook)?
                    .iter()
                    .any(|source| identifier(source) == Some(*id))
                {
                    client
                        .call("source_delete", json!({"source_id":id, "confirm":true}), 30)
                        .await?;
                }
                Ok(lang
                    .pick(
                        "Kaynak defterden kaldırıldı.",
                        "Source removed from the notebook.",
                    )
                    .into())
            }
            ("auto", [state @ ("on" | "off")]) => {
                let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
                let mut binding = check_binding(&client, &store, subject)?;
                binding.auto = *state == "on";
                store.set_state(&binding_key(subject), &serde_json::to_string(&binding)?)?;
                course_status(&root, subject, lang)
            }
            ("types", [types]) => {
                let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
                let mut binding = check_binding(&client, &store, subject)?;
                let extensions = types
                    .split(',')
                    .map(str::to_ascii_lowercase)
                    .collect::<BTreeSet<_>>();
                if extensions.is_empty()
                    || extensions
                        .iter()
                        .any(|ext| !EXTENSIONS.contains(&ext.as_str()))
                {
                    return Err(invalid(lang.pick(
                        "Dosya türleri pdf,docx,txt,md olabilir.",
                        "Source types must be pdf,docx,txt,md.",
                    )));
                }
                binding.extensions = extensions.into_iter().collect();
                store.set_state(&binding_key(subject), &serde_json::to_string(&binding)?)?;
                Ok(binding.extensions.join(", "))
            }
            ("chat", [goal, length, custom @ ..])
                if matches!(*goal, "default" | "learning_guide" | "custom")
                    && matches!(*length, "default" | "longer" | "shorter") =>
            {
                let binding = check_binding(&client, &store, subject)?;
                let mut args =
                    json!({"notebook_id":binding.notebook, "goal":goal, "response_length":length});
                if *goal == "custom" && !custom.is_empty() {
                    args["custom_prompt"] = json!(custom.join(" "));
                }
                client.call("chat_configure", args, 30).await?;
                Ok(lang
                    .pick(
                        "Defter sohbet ayarları kaydedildi.",
                        "Notebook chat settings saved.",
                    )
                    .into())
            }
            ("studio", args) => {
                let binding = check_binding(&client, &store, subject)?;
                studio(&client, &root, &mut store, subject, &binding, args).await
            }
            _ => Ok(help(lang).into()),
        }
    })
}

fn help(lang: Lang) -> &'static str {
    lang.pick(
        "/notebooklm status · list · profiles · usage · refresh-auth\nbind <id> · create <ad>\nsync [--apply] · sync retry <dosya> --apply\nsync adopt <hazır-kaynak-id> --apply\nauto on/off · types pdf,docx,txt,md\nsources · remove <id> [--apply]\nchat <amaç> <uzunluk> · studio",
        "/notebooklm status · list · profiles · usage · refresh-auth\nbind <id> · create <title>\nsync [--apply] · sync retry <file> --apply\nsync adopt <ready-source-id> --apply\nauto on/off · types pdf,docx,txt,md\nsources · remove <id> [--apply]\nchat <goal> <length> · studio",
    )
}

async fn studio(
    client: &Client,
    root: &Path,
    store: &mut Store,
    subject: &str,
    binding: &Binding,
    args: &[&str],
) -> Result<String> {
    let help = "studio list\nstudio create <quiz|flashcards|report|audio> [--apply]\nstudio download <type> <id>\nstudio show report <id>\nstudio import <quiz|flashcards> <id>\nstudio reconcile <type>";
    let [action, tail @ ..] = args else {
        return Ok(help.into());
    };
    let notebook = &binding.notebook;
    if *action == "list" && tail.is_empty() {
        let result = client
            .call("studio_status", json!({"notebook_id":notebook}), 30)
            .await?;
        let rows = result
            .get("artifacts")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("NotebookLM did not return Studio artifacts."))?;
        return Ok(rows
            .iter()
            .map(|row| {
                format!(
                    "{}  {}  {}  {}",
                    artifact_id(row).unwrap_or("?"),
                    row.get("type").and_then(Value::as_str).unwrap_or("?"),
                    row.get("status").and_then(Value::as_str).unwrap_or("?"),
                    row.get("title").and_then(Value::as_str).unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let [kind, rest @ ..] = tail else {
        return Ok(help.into());
    };
    let extension = match *kind {
        "quiz" | "flashcards" => "json",
        "report" => "md",
        "audio" => "mp3",
        _ => return Ok(help.into()),
    };
    if *action == "create" && matches!(rest, [] | ["--apply"]) {
        let remote = client.notebook(notebook).await?;
        let remote = sources_in(&remote)?;
        let saved = manifest(store, &manifest_key(subject, binding))?;
        let files = files_for(root, subject, binding)?.into_keys().collect();
        let ids = selected_sources(remote, &saved, &files);
        if ids.is_empty() {
            return Err(invalid(client.lang.pick(
                "Önce deftere bir kaynak ekle.",
                "Add a source to the notebook first.",
            )));
        }
        let mut request = json!({"notebook_id":notebook, "artifact_type":kind, "confirm": !rest.is_empty(),
            "language":client.settings.get("LANGUAGE").map_or(client.lang.code(), String::as_str)});
        if client.supports("studio_create", "source_ids") {
            request["source_ids"] = json!(ids);
        } else if ids.len() != remote.len() {
            return Err(invalid("This Studio tool cannot select active sources."));
        }
        if *kind == "report" {
            request["report_format"] = json!("Study Guide");
        }
        if rest.is_empty() {
            return Ok(format!(
                "{} · {}: {}\n{}: studio create {kind} --apply",
                kind,
                client.lang.pick("Kaynak", "Sources"),
                ids.len(),
                client.lang.pick("Oluşturmayı onayla", "Confirm creation")
            ));
        }
        let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
        let key = format!("{}:studio-create:{kind}", manifest_key(subject, binding));
        if store.state(&key)?.as_deref() == Some("pending") {
            return Err(invalid(client.lang.pick(
                "Önceki Studio isteğinin sonucu belirsiz. Studio listesinden kontrol et.",
                "The last Studio request is unconfirmed. Check the Studio list.",
            )));
        }
        store.set_state(&key, "pending")?;
        let result = client.call("studio_create", request, 120).await?;
        let id = artifact_id(&result)
            .ok_or_else(|| invalid("NotebookLM did not return the Studio artifact ID."))?;
        store.set_state(&key, id)?;
        return Ok(format!(
            "{}: {id}",
            client
                .lang
                .pick("Studio isteği alındı", "Studio request accepted")
        ));
    }
    if *action == "reconcile" && rest.is_empty() {
        let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
        client
            .call("studio_status", json!({"notebook_id":notebook}), 30)
            .await?;
        store.clear_state(&format!(
            "{}:studio-create:{kind}",
            manifest_key(subject, binding)
        ))?;
        return Ok(client
            .lang
            .pick("Studio kaydı sıfırlandı.", "Studio request state cleared.")
            .into());
    }
    let [id] = rest else {
        return Ok(help.into());
    };
    if !matches!(*action, "import" | "download" | "show")
        || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        || id.is_empty()
        || id.len() > 100
    {
        return Ok(help.into());
    }
    if *action == "import" && !matches!(*kind, "quiz" | "flashcards") {
        return Ok(help.into());
    }
    if *action == "show" && *kind != "report" {
        return Ok(help.into());
    }
    let download = download_root(root, &client.settings);
    let area = format!("{:x}", Sha256::digest(manifest_key(subject, binding)));
    config::ensure_private_dir(&download.join(&area))?;
    let relative = PathBuf::from(area).join(format!("{kind}-{id}.{extension}"));
    let args = json!({"notebook_id":notebook,"artifact_type":kind,"artifact_id":id,
        "output_path":relative,"output_format":"json"});
    let _lock = telegram::open_listener_lock(&root.join("data/notebooklm.lock"))?;
    let result = client.call("download_artifact", args, 180).await?;
    let path = result
        .get("path")
        .or_else(|| result.get("output_path"))
        .and_then(Value::as_str)
        .map_or_else(|| download.join(&relative), PathBuf::from)
        .canonicalize()?;
    if !path.starts_with(download.canonicalize()?) || !path.is_file() {
        return Err(invalid(
            "Studio output is outside the configured download directory.",
        ));
    }
    if *action == "download" {
        return Ok(path.display().to_string());
    }
    let mut raw = String::new();
    File::open(&path)?
        .take(4 * 1024 * 1024 + 1)
        .read_to_string(&mut raw)?;
    if raw.len() > 4 * 1024 * 1024 {
        return Err(invalid("Studio import exceeds 4 MiB."));
    }
    if *action == "show" {
        return Ok(raw);
    }
    let parsed: Value = serde_json::from_str(&raw)?;
    let key = format!("{}:studio:{kind}:{id}", manifest_key(subject, binding));
    let count = if *kind == "quiz" {
        store.import_notebooklm_quiz(&key, subject, studio_questions(&parsed, id)?)?
    } else {
        use crate::{
            fsrs_engine::{CardKind, CardStatus},
            store::NewFlashcard,
        };
        let cards = array_field(&parsed, &["flashcards", "cards"])?;
        if cards.is_empty() {
            return Err(invalid("Studio artifact contains no flashcards."));
        }
        let cards = cards
            .iter()
            .map(|card| {
                Ok(NewFlashcard {
                    subject: subject.into(),
                    tag: "NotebookLM::Studio".into(),
                    status: CardStatus::Active,
                    card_type: CardKind::Qa,
                    context_prefix: String::new(),
                    front: nonempty(card, &["front", "question", "f"])?.into(),
                    back: nonempty(card, &["back", "answer", "b"])?.into(),
                    extra_context: String::new(),
                    mnemonic_hint: None,
                    is_high_yield: false,
                    source_question_id: None,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        store.import_notebooklm_cards(&key, cards)?
    };
    Ok(if count == 0 {
        client
            .lang
            .pick(
                "Bu Studio çıktısı zaten içe aktarıldı.",
                "This Studio artifact has already been imported.",
            )
            .into()
    } else {
        format!("{}: {count}", client.lang.pick("İçe aktarıldı", "Imported"))
    })
}

fn artifact_id(value: &Value) -> Option<&str> {
    value
        .get("artifact_id")
        .and_then(Value::as_str)
        .or_else(|| identifier(value))
}

fn array_field<'a>(value: &'a Value, fields: &[&str]) -> Result<&'a [Value]> {
    value
        .as_array()
        .or_else(|| fields.iter().find_map(|field| value.get(field)?.as_array()))
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("Invalid Studio array."))
}

fn nonempty<'a>(value: &'a Value, fields: &[&str]) -> Result<&'a str> {
    fields
        .iter()
        .find_map(|field| value.get(field)?.as_str())
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| invalid("Missing Studio text."))
}

fn studio_questions(value: &Value, id: &str) -> Result<Vec<ai::Question>> {
    let questions = array_field(value, &["questions", "quiz"])?;
    if questions.is_empty() {
        return Err(invalid("Studio artifact contains no questions."));
    }
    questions
        .iter()
        .map(|item| {
            let answers = array_field(item, &["answerOptions", "options", "choices", "answers"])?;
            let choices = answers
                .iter()
                .map(|answer| {
                    answer
                        .as_str()
                        .map_or_else(|| nonempty(answer, &["text", "answer"]), Ok)
                })
                .map(|text| text.map(str::to_owned))
                .collect::<Result<Vec<_>>>()?;
            let correct = answers
                .iter()
                .enumerate()
                .filter(|(_, answer)| {
                    answer
                        .get("isCorrect")
                        .or_else(|| answer.get("correct"))
                        .and_then(Value::as_bool)
                        == Some(true)
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            let index = match correct.as_slice() {
                [index] => *index,
                [] => item
                    .get("answer_index")
                    .or_else(|| item.get("correctAnswerIndex"))
                    .and_then(Value::as_u64)
                    .and_then(|index| usize::try_from(index).ok())
                    .ok_or_else(|| invalid("Studio question has no correct answer."))?,
                _ => return Err(invalid("Studio question has more than one correct answer.")),
            };
            if !(4..=5).contains(&choices.len())
                || index >= choices.len()
                || choices.iter().any(|choice| choice.trim().is_empty())
            {
                return Err(invalid(
                    "Studio question does not match the Studia question format.",
                ));
            }
            let explanation = nonempty(item, &["explanation", "rationale"])
                .or_else(|_| nonempty(&answers[index], &["rationale", "explanation"]))?;
            Ok(ai::Question {
                question: nonempty(item, &["question", "text", "questionText"])?.to_owned(),
                choices,
                answer_index: index,
                explanation: explanation.to_owned(),
                source: format!("NotebookLM Studio {id}"),
                topic: None,
            })
        })
        .collect()
}

fn extract_answer(
    result: &Value,
    schema: &str,
    citations: bool,
    sources: &[Value],
    lang: Lang,
) -> Result<String> {
    let answer = result
        .get("answer")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| {
            invalid(lang.pick(
                "NotebookLM boş cevap döndürdü.",
                "NotebookLM returned an empty answer.",
            ))
        })?;
    let raw = ai::strip_code_fence(answer).trim();
    if schema != ai::ANSWER_SCHEMA {
        return Ok(raw.to_owned());
    }
    let mut answer = ai::parse_answer(raw).unwrap_or_else(|_| raw.to_owned());
    if citations {
        let titles: BTreeSet<_> = result
            .get("references")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|reference| reference.get("source_id").and_then(Value::as_str))
            .filter_map(|id| sources.iter().find(|source| identifier(source) == Some(id)))
            .filter_map(|source| source.get("title").and_then(Value::as_str))
            .map(|title| title.replace(['\r', '\n'], " "))
            .collect();
        if !titles.is_empty() {
            answer.push_str(lang.pick("\n\nKaynaklar\n", "\n\nSources\n"));
            answer.push_str(
                &titles
                    .into_iter()
                    .map(|title| format!("- {title}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    }
    Ok(json!({"answer":answer}).to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn lesson_output_validates_with_missing_or_odd_schematic_notes() {
        let schema = crate::ai::lesson_schema();
        let question = serde_json::json!({"question":"Q?","choices":["a","b","c","d","e"],
            "answer_index":0,"explanation":"Doğru cevap: 'a'. Çünkü.","source":"x"});
        let questions: Vec<_> = (0..5)
            .map(|i| {
                let mut q = question.clone();
                q["question"] = format!("Q{i}?").into();
                q
            })
            .collect();
        let bare = serde_json::json!({"lesson":"L","questions":questions});
        assert!(super::valid_output(&schema, &bare.to_string()));
        let mut odd = bare.clone();
        odd["notes"] = serde_json::json!({"blocks":[{"kind":"poster","title":"x"}]});
        assert!(super::valid_output(&schema, &odd.to_string()));
    }

    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::{TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread,
    };

    fn serve_request(mut stream: TcpStream, sources: &mut Vec<Value>) {
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = BufReader::new(&stream);
        let mut line = String::new();
        request.read_line(&mut line).unwrap();
        let is_post = line.starts_with("POST ");
        let mut size = 0;
        loop {
            line.clear();
            request.read_line(&mut line).unwrap();
            if line.trim().is_empty() {
                break;
            }
            if let Some((key, value)) = line.split_once(':')
                && key.eq_ignore_ascii_case("content-length")
            {
                size = value.trim().parse().unwrap();
            }
        }
        if !is_post {
            write!(
                stream,
                "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            return;
        }
        let mut body = vec![0; size];
        request.read_exact(&mut body).unwrap();
        let request: Value = serde_json::from_slice(&body).unwrap();
        let Some(id) = request.get("id") else {
            write!(
                stream,
                "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            return;
        };
        let result = match request["method"].as_str().unwrap() {
            "initialize" => json!({"protocolVersion":"2025-11-25", "capabilities":{"tools":{}},
                "serverInfo":{"name":"fake-notebooklm","version":"1.0"}}),
            "tools/list" => {
                let tools = ["profile", "notebook_list", "notebook_get", "source_add", "notebook_query"]
                    .iter().map(|name| json!({"name":name,"inputSchema":{"type":"object","properties":{"source_ids":{},"new_conversation":{}}}})).collect::<Vec<_>>();
                json!({"tools":tools})
            }
            "tools/call" => {
                let args = &request["params"]["arguments"];
                let data = match request["params"]["name"].as_str().unwrap() {
                    "profile" => json!({"status":"success","active":{"profile":"test"},"profiles":[
                        {"name":"test","email":"unit@example.test","is_active":true}
                    ]}),
                    "notebook_list" => {
                        json!({"status":"success","notebooks":[{"id":"test-notebook","title":"Course material"}]})
                    }
                    "notebook_get" => {
                        json!({"status":"success","notebook":{"id":"test-notebook"},"sources":sources})
                    }
                    "source_add" => {
                        let path = Path::new(args["file_path"].as_str().unwrap());
                        assert!(
                            path.components()
                                .any(|part| part.as_os_str() == "notebooklm-upload")
                        );
                        assert!(
                            fs::read_to_string(path)
                                .unwrap()
                                .starts_with("Private test material")
                        );
                        let id = format!("source-{}", sources.len() + 1);
                        sources.push(
                            json!({"id":id,"title":path.file_name().unwrap().to_str().unwrap()}),
                        );
                        json!({"status":"success","source_id":id})
                    }
                    "notebook_query" => {
                        assert_eq!(args["source_ids"], json!(["source-2"]));
                        assert_eq!(args["new_conversation"], true);
                        assert!(
                            !args["query"]
                                .as_str()
                                .unwrap()
                                .contains("Private test material")
                        );
                        let query = args["query"].as_str().unwrap();
                        let schema: Value =
                            serde_json::from_str(query.lines().last().unwrap()).unwrap();
                        let fields = &schema["properties"];
                        let answer = if fields.get("days").is_some() {
                            json!({"reply":"Plan ready.","days":[{"day":1,"title":"Algebra","tasks":[
                                {"label":"Practice algebra","command":"/quiz Algebra 1"}
                            ]}]}).to_string()
                        } else if fields.get("questions").is_some() {
                            let count = schema
                                .pointer("/properties/questions/items/properties/choices/minItems")
                                .and_then(Value::as_u64)
                                .unwrap_or(4);
                            let mut choices = vec!["One", "Two", "Three", "Four", "Five"];
                            choices.truncate(count as usize);
                            json!({"questions":[{"question":"What is 2 + 2?","choices":choices,"answer_index":3,
                                "explanation":"Correct answer: 'Four'. Adding two pairs gives four.","source":"lecture.md"}]}).to_string()
                        } else if fields.get("cards").is_some() {
                            json!({"route":"anki_card","hierarchical_tag":"Ders::Algebra","is_high_yield":false,"strategy_note":null,
                                "cards":[{"card_type":"qa","context_prefix":"Algebra","front":"What is 2 + 2?","back":"Four",
                                   "extra_context":"Two pairs give four.","mnemonic_hint":null}]}).to_string()
                        } else {
                            "An example answer".into()
                        };
                        json!({"status":"success","answer":answer,"references":[{"source_id":"source-2"}]})
                    }
                    tool => panic!("Unexpected MCP tool {tool}"),
                };
                json!({"content":[],"structuredContent":data})
            }
            method => panic!("Unexpected MCP method {method}"),
        };
        let response = json!({"jsonrpc":"2.0","id":id,"result":result}).to_string();
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
    }

    fn finish_app_work(app: &mut crate::app::App) -> Result<()> {
        let started = std::time::Instant::now();
        while app.is_busy() && started.elapsed() < Duration::from_secs(5) {
            app.poll()?;
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.is_busy(), "App worker did not finish.");
        Ok(())
    }

    fn course_settings_action(
        app: &mut crate::app::App,
        action: crate::modals::NotebookLmCourseAction,
    ) -> Result<()> {
        use crate::modals::Modal;
        let Some(Modal::AiSettings(mut modal)) = app.modal.take() else {
            panic!("Expected AI Settings.");
        };
        app.trigger_notebooklm_course(&mut modal, action)?;
        app.modal = Some(Modal::AiSettings(modal));
        finish_app_work(app)
    }

    #[test]
    fn notebooklm_course_settings_and_study_actions_use_the_active_notebook() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let root = tempfile::tempdir().unwrap();
        let course = root.path().join("resources/Ders");
        fs::create_dir_all(&course).unwrap();
        let file = course.join("lecture.md");
        fs::write(&file, "Private test material 1").unwrap();
        fs::write(
            root.path().join(".env"),
            format!(
                "STUDIA_AI_PROVIDER=notebooklm\nSTUDIA_NOTEBOOKLM_URL=http://{}/mcp\n",
                listener.local_addr().unwrap()
            ),
        )
        .unwrap();
        let done = Arc::new(AtomicBool::new(false));
        let run_until = Arc::clone(&done);
        let server = thread::spawn(move || {
            let mut sources = vec![];
            while !run_until.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((socket, _)) => serve_request(socket, &mut sources),
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1))
                    }
                    Err(err) => panic!("{err}"),
                }
            }
            sources.len()
        });
        let result = (|| -> Result<String> {
            use crate::modals::{Modal, NotebookLmCourseAction};
            let mut app = crate::app::App::open_with(root.path(), Lang::En)?;
            app.open_plan_studio_ai()?;
            finish_app_work(&mut app)?;
            assert!(matches!(&app.plan_chat.as_ref().unwrap().turns[0].reply,
                crate::app::CoachReply::Failed(reason) if reason.contains("AI Settings (F5)")));
            app.close_plan_studio();
            app.open_ai_settings_modal()?;
            course_settings_action(&mut app, NotebookLmCourseAction::List)?;
            let Some(Modal::AiSettings(modal)) = app.modal.as_ref() else {
                panic!("Expected AI Settings.");
            };
            let listed = &modal.notebooklm_course.as_ref().unwrap().notebooks;
            assert_eq!(listed[0].title, "Course material");
            let id = listed[0].id.clone();
            course_settings_action(&mut app, NotebookLmCourseAction::Bind(id))?;
            assert_eq!(
                course_notebook(&app.store, "Ders")?.as_deref(),
                Some("test-notebook")
            );
            course_settings_action(&mut app, NotebookLmCourseAction::Preview)?;
            let Some(Modal::AiSettings(modal)) = app.modal.as_ref() else {
                panic!("Expected AI Settings.");
            };
            let course = modal.notebooklm_course.as_ref().unwrap();
            assert!(course.previewed && course.feedback.as_ref().unwrap().contains("Will upload"));
            course_settings_action(&mut app, NotebookLmCourseAction::Upload)?;
            app.modal = None;
            let run = |args: &[&str]| command(root.path(), Some("Ders"), args, Lang::En);
            assert!(!run(&["sync", "--apply"])?.contains("Ready"));
            fs::write(&file, "Private test material 2")?;
            run(&["auto", "on"])?;
            app.run_slash_or_ask("What are the key points?")?;
            finish_app_work(&mut app)?;
            let answer = app.answer.clone();
            app.open_plan_studio_ai()?;
            finish_app_work(&mut app)?;
            assert_eq!(
                app.plan_chat.as_ref().unwrap().draft.as_ref().unwrap()[0].title,
                "Algebra"
            );
            app.apply_plan_draft()?;
            assert_eq!(
                crate::course::CourseConfig::load_or_default(root.path(), "Ders")?
                    .plan
                    .len(),
                1
            );
            app.start_new_quiz("Algebra", 1)?;
            finish_app_work(&mut app)?;
            assert!(app.session.is_some());
            app.end_session_early()?;
            app.generate_flashcards_from_input("Algebra 1")?;
            finish_app_work(&mut app)?;
            assert_eq!(app.store.active_flashcards("Ders", None)?.len(), 1);
            Ok(answer)
        })();
        done.store(true, Ordering::Relaxed);
        let uploads = server.join().unwrap();
        let answer = result.unwrap();
        assert_eq!(uploads, 2);
        assert!(answer.contains("An example answer") && answer.contains("Sources\n- lecture"));
    }

    #[test]
    fn structured_plan_and_quiz_are_checked_without_treating_them_as_chat_answers() {
        let schema = ai::plan_schema(1);
        assert!(valid_output(
            &schema,
            r#"{"days":[{"day":1,"title":"Math","tasks":[{"command":"/quiz Algebra","label":"Practice"}]}]}"#
        ));
        assert!(!valid_output(
            &ai::quiz_schema_for(1, 5),
            r#"{"questions":[{"question":"Q","choices":["A","B","C","D"],"answer_index":1,"explanation":"B","source":"notes"}]}"#
        ));
    }

    #[test]
    fn studio_quiz_import_keeps_one_copy_of_an_artifact() {
        let root = tempfile::tempdir().unwrap();
        let mut store = Store::open(&root.path().join("studia.db")).unwrap();
        let fixture = json!({"questions":[{
            "question":"What is 2 + 2?",
            "answerOptions":[
                {"text":"2","isCorrect":false}, {"text":"3","isCorrect":false},
                {"text":"4","isCorrect":true,"rationale":"Adding two pairs gives four."},
                {"text":"5","isCorrect":false}
            ]
        }]});
        let questions = studio_questions(&fixture, "unit-artifact").unwrap();
        assert_eq!(
            store
                .import_notebooklm_quiz("unit-key", "Ders", questions.clone())
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .import_notebooklm_quiz("unit-key", "Ders", questions)
                .unwrap(),
            0
        );
        assert_eq!(store.unanswered("Ders").unwrap().len(), 1);
    }
}
