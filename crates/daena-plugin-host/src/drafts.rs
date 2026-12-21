//! Machine-local recovery copies. These never enter the project database,
//! checkpoints, export or the extension's committed record collections.
use super::*;
use serde_json::{json, Value};
use std::io::Write;

const MAX_DRAFTS: usize = 8;
const MAX_VALUE: usize = 16 * 1024;

#[derive(Serialize, Deserialize)]
struct Draft {
    id: String,
    revision: String,
    value: Value,
    grants: BTreeSet<String>,
}

impl Draft {
    fn public(&self) -> Value {
        json!({"id":self.id, "revision":self.revision, "value":self.value})
    }
}

fn scope(left: &str, right: &str) -> String {
    format!("{:x}", Sha256::digest(format!("{left}\0{right}")))
}

impl PluginHost {
    fn draft_dir(&self, project: &str, plugin: &str) -> Result<PathBuf, HostError> {
        let profile = self
            .state_path
            .as_deref()
            .and_then(Path::parent)
            .ok_or_else(|| HostError("No desktop profile for draft recovery".into()))?;
        Ok(profile
            .join("extension-drafts")
            .join(scope(project, plugin)))
    }

    pub fn clear_project_drafts(&mut self, project: &str, plugin: &str) -> Result<(), HostError> {
        let dir = self.draft_dir(project, plugin)?;
        match fs::remove_dir_all(dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_error(e)),
            _ => Ok(()),
        }
    }

    /// Hold the same host lock across authorization, compare and replacement.
    /// The epoch comes from the open database, never from the plugin.
    pub fn draft_rpc(
        &mut self,
        origin: &str,
        request: &RpcRequest,
        epoch: &str,
    ) -> Result<Value, HostError> {
        let session = self
            .authorize_rpc(origin, request)
            .map_err(|e| HostError(e.message))?;
        let dir = self.draft_dir(&session.project_id, &session.plugin_id)?;
        let path = dir.join(scope(epoch, &session.package_digest));
        let mut grants = self.grants.get(&session.project_id, &session.plugin_id);
        // A failed write must still be recoverable after losing write access.
        grants.remove("record.write:self");
        let revision = scope(
            &session.id,
            &SESSION_COUNTER.fetch_add(1, Ordering::Relaxed).to_string(),
        );
        change(&path, &grants, &request.method, &request.payload, revision)
    }
}

fn change(
    path: &Path,
    grants: &BTreeSet<String>,
    method: &str,
    payload: &Value,
    revision: String,
) -> Result<Value, HostError> {
    let mut drafts: Vec<Draft> = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| HostError(format!("Cannot read recovery copies: {e}")))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(io_error(e)),
    };
    if method == "draft.list" {
        return Ok(Value::Array(
            drafts
                .iter()
                .filter(|d| d.grants.is_subset(grants))
                .map(Draft::public)
                .collect(),
        ));
    }
    if method != "draft.change" {
        return Err(HostError("Unknown draft operation".into()));
    }
    let input: daena_plugin_api::DraftChangePayload =
        serde_json::from_value(payload.clone()).map_err(|e| HostError(e.to_string()))?;
    if input.id.is_empty()
        || input.id.len() > 128
        || serde_json::to_vec(&input.value)
            .map_err(|e| HostError(e.to_string()))?
            .len()
            > MAX_VALUE
    {
        return Err(HostError(
            "Draft ID or content exceeds recovery limits".into(),
        ));
    }
    let pos = drafts.iter().position(|d| d.id == input.id);
    let matches = match pos {
        Some(i) => {
            drafts[i].revision == input.expected_revision && drafts[i].grants.is_subset(grants)
        }
        None => input.expected_revision.is_empty() && !input.value.is_null(),
    };
    if !matches {
        return Err(HostError(
            "Recovery copy changed or is unavailable. Reload before retrying.".into(),
        ));
    }
    if let Some(i) = pos {
        drafts.remove(i);
    }
    let result = if input.value.is_null() {
        Value::Null
    } else {
        if drafts.len() >= MAX_DRAFTS {
            return Err(HostError(
                "Save or discard an existing draft to make room for recovery.".into(),
            ));
        }
        let draft = Draft {
            id: input.id,
            revision,
            value: input.value,
            grants: grants.clone(),
        };
        let result = draft.public();
        drafts.insert(0, draft);
        result
    };
    if drafts.is_empty() {
        fs::remove_file(path).map_err(io_error)?;
    } else {
        let dir = path.parent().expect("scoped draft path");
        fs::create_dir_all(dir).map_err(io_error)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(io_error)?;
        serde_json::to_writer(&mut tmp, &drafts).map_err(|e| HostError(e.to_string()))?;
        tmp.flush().map_err(io_error)?;
        tmp.persist(path).map_err(|e| io_error(e.error))?;
    }
    Ok(result)
}
