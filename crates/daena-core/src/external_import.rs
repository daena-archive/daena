use crate::CoreError;
use pulldown_cmark::{Event, Options, Parser, Tag};
use quick_xml::encoding::Decoder as XmlDecoder;
use quick_xml::events::{BytesStart, Event as XmlEvent};
use quick_xml::Reader as XmlReader;
use quick_xml::XmlVersion;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;
use zip::ZipArchive;

mod archive;
mod candidate;
mod docx;
mod generic;
mod html;
mod mediawiki;
mod model;
mod obsidian;

pub use self::candidate::{build_import_candidate_plan, validate_import_candidate_plan};
use self::docx::*;
pub use self::model::{
    ExternalImportCommitReport, GenericDocumentImportLimits, ImportAnalysisProgress,
    ImportAnalysisSummary, ImportCandidateIssue, ImportCandidateMapping, ImportCandidateObject,
    ImportCandidatePlan, ImportCandidatePlanBuild, ImportDecisionReport, ImportDiagnostic,
    ImportDiagnosticSeverity, ImportExistingTarget, ImportFieldTarget, ImportFieldVariant,
    ImportMappingCatalog, ImportMappingDecision, ImportMappingOverrides,
    ImportMissingReferenceReport, ImportObjectDecision, ImportSource, ImportSourceKind,
    ImportValidationBuild, ImportValidationIssue, ImportValidationOutcome,
    ImportValidationSeverity, ImportedAssetReport, ImportedFieldReport, ImportedObjectReport,
    ImportedRelationshipReport, ImporterIdentity, MappingHintKind, StagedAsset, StagedDocument,
    StagedImport, StagedLink, StagedLinkKind, StagedLinkResolution, StagedMappingHint,
    StagedObject, UnsupportedSourceData, ValidatedImportAsset, ValidatedImportField,
    ValidatedImportObject, ValidatedImportPlan, ValidatedImportRelationship,
    ValidatedImportSourceContext, EXTERNAL_IMPORT_ANALYSIS_CANCELLED, GENERIC_DOCUMENT_IMPORTER_ID,
    GENERIC_DOCUMENT_IMPORTER_VERSION, IMPORT_CANDIDATE_PLAN_SCHEMA_VERSION, MEDIAWIKI_IMPORTER_ID,
    MEDIAWIKI_IMPORTER_VERSION, OBSIDIAN_IMPORTER_ID, OBSIDIAN_IMPORTER_VERSION,
    STAGED_IMPORT_SCHEMA_VERSION, VALIDATED_IMPORT_PLAN_SCHEMA_VERSION,
};

use self::mediawiki::*;
use self::obsidian::*;

use self::archive::*;
pub(crate) use self::archive::{
    is_docx_import_asset_source_path, read_archive_asset_bytes, read_docx_import_asset_bytes,
};
use self::generic::*;
use self::html::*;

/// Bind only destinations resolved by analysis and included in the commit.
/// Keep source labels, titles, code, frontmatter and unresolved references intact.
pub(crate) fn bind_import_destinations(
    object: &ValidatedImportObject,
    body: &str,
    entities: &BTreeMap<String, String>,
    assets: &BTreeMap<(&str, &str), String>,
) -> Option<String> {
    if !matches!(
        object.source_context.source_kind.as_str(),
        "markdown" | "html"
    ) || object.source_context.links.is_empty()
    {
        return None;
    }
    let mut targets = BTreeMap::new();
    for link in &object.source_context.links {
        if link.raw.is_some()
            || link.target.contains(['#', '?'])
            || is_external_markdown_target(&link.target)
        {
            continue;
        }
        if let Some(id) = link
            .resolved_object_id
            .as_ref()
            .and_then(|id| entities.get(id))
        {
            targets.insert(link.target.as_str(), format!("daena://entity/{id}"));
        } else if let Some(path) = resolve_relative_source_path(&object.source_path, &link.target) {
            if let Some(destination) =
                assets.get(&(object.staged_object_id.as_str(), path.as_str()))
            {
                targets.insert(link.target.as_str(), destination.clone());
            }
        }
    }
    if targets.is_empty() {
        return None;
    }
    let markdown = markdown_body_after_frontmatter(body);
    let mut edits = BTreeMap::new();
    let parser = Parser::new_ext(markdown, Options::all());
    let offset = body.len() - markdown.len();
    // Parser offsets cover a complete link or definition, including the label
    // and optional title. Replace just its literal destination.
    let mut bind = |dest: &str, end: usize, value: &str| {
        let Some(target) = targets.get(dest) else {
            return;
        };
        let tail = value.trim_start().trim_start_matches('<');
        if tail.starts_with(dest) {
            let start = offset + end - tail.len();
            edits.insert(start, (start + dest.len(), target));
        }
    };
    for (_, definition) in parser.reference_definitions().iter() {
        let span = &definition.span;
        if let Some((_, value)) = markdown[span.clone()].split_once("]:") {
            bind(&definition.dest, span.end, value);
        }
    }
    for (event, span) in parser.into_offset_iter() {
        let Event::Start(
            Tag::Link {
                dest_url,
                link_type,
                ..
            }
            | Tag::Image {
                dest_url,
                link_type,
                ..
            },
        ) = event
        else {
            continue;
        };
        if link_type == pulldown_cmark::LinkType::Inline {
            if let Some((_, value)) = markdown[span.clone()].rsplit_once("](") {
                bind(&dest_url, span.end, value);
            }
        }
    }
    if edits.is_empty() {
        return None;
    }
    let mut result = String::with_capacity(body.len());
    let mut cursor = 0;
    for (start, (end, target)) in edits {
        if start < cursor {
            continue;
        }
        result.push_str(&body[cursor..start]);
        result.push_str(target);
        cursor = end;
    }
    result.push_str(&body[cursor..]);
    Some(result)
}

pub fn analyze_generic_documents(
    source: impl AsRef<Path>,
    limits: GenericDocumentImportLimits,
) -> Result<StagedImport, CoreError> {
    analyze_generic_documents_with_progress(source, limits, |_| Ok(()))
}

pub fn parse_staged_import(value: serde_json::Value) -> Result<StagedImport, CoreError> {
    let import = serde_json::from_value::<StagedImport>(value)
        .map_err(|error| CoreError::Validation(format!("staged import is malformed: {error}")))?;
    import.validate()?;
    Ok(import)
}

pub fn analyze_generic_documents_with_progress(
    source: impl AsRef<Path>,
    limits: GenericDocumentImportLimits,
    progress: impl FnMut(ImportAnalysisProgress) -> Result<(), CoreError>,
) -> Result<StagedImport, CoreError> {
    analyze_documents_with_progress(source, limits, ImportProfile::Generic, progress)
}

pub fn analyze_obsidian_vault(
    source: impl AsRef<Path>,
    limits: GenericDocumentImportLimits,
) -> Result<StagedImport, CoreError> {
    analyze_obsidian_vault_with_progress(source, limits, |_| Ok(()))
}

pub fn analyze_obsidian_vault_with_progress(
    source: impl AsRef<Path>,
    limits: GenericDocumentImportLimits,
    progress: impl FnMut(ImportAnalysisProgress) -> Result<(), CoreError>,
) -> Result<StagedImport, CoreError> {
    analyze_documents_with_progress(source, limits, ImportProfile::Obsidian, progress)
}

pub fn analyze_mediawiki_xml(
    source: impl AsRef<Path>,
    limits: GenericDocumentImportLimits,
) -> Result<StagedImport, CoreError> {
    analyze_mediawiki_xml_with_progress(source, limits, |_| Ok(()))
}

pub fn analyze_mediawiki_xml_with_progress(
    source: impl AsRef<Path>,
    limits: GenericDocumentImportLimits,
    mut progress: impl FnMut(ImportAnalysisProgress) -> Result<(), CoreError>,
) -> Result<StagedImport, CoreError> {
    validate_limits(&limits)?;
    let source = source.as_ref();
    let metadata = fs::symlink_metadata(source).map_err(|source| CoreError::Io {
        operation: "read MediaWiki import source metadata",
        source,
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(CoreError::Validation(
            "MediaWiki import requires a regular XML file".into(),
        ));
    }
    if metadata.len() > MAX_MEDIAWIKI_SOURCE_BYTES {
        return Err(CoreError::Validation(format!(
            "MediaWiki XML exceeds the maximum source size of {MAX_MEDIAWIKI_SOURCE_BYTES} bytes"
        )));
    }
    let source_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| CoreError::Validation("MediaWiki XML filename is not valid UTF-8".into()))?
        .to_owned();
    let canonical_source = fs::canonicalize(source).map_err(|source| CoreError::Io {
        operation: "resolve MediaWiki import source path",
        source,
    })?;
    let source_id = hex_digest(canonical_source.to_string_lossy().as_bytes());
    let file = fs::File::open(source).map_err(|source| CoreError::Io {
        operation: "open MediaWiki import source",
        source,
    })?;
    let mut analyzer = MediaWikiAnalyzer {
        limits,
        import: StagedImport {
            schema_version: STAGED_IMPORT_SCHEMA_VERSION,
            importer: ImporterIdentity {
                id: MEDIAWIKI_IMPORTER_ID.into(),
                version: MEDIAWIKI_IMPORTER_VERSION.into(),
                name: "MediaWiki XML".into(),
            },
            source: ImportSource {
                id: source_id,
                kind: ImportSourceKind::WikiDump,
                display_name: source_name.clone(),
            },
            objects: Vec::new(),
            assets: Vec::new(),
            unsupported: Vec::new(),
            diagnostics: Vec::new(),
            summary: ImportAnalysisSummary::default(),
        },
        source_name,
        namespaces: BTreeMap::new(),
        site_metadata: BTreeMap::new(),
        folders: BTreeSet::new(),
        processed_pages: 0,
        total_wikitext_bytes: 0,
        total_diagnostics: 0,
        omitted_revisions: 0,
        progress: &mut progress,
    };
    analyzer.report_progress(0, None)?;
    analyzer.parse(file)?;
    analyzer.resolve_links_and_redirects()?;
    if analyzer.omitted_revisions > 0 {
        analyzer.import.unsupported.push(UnsupportedSourceData {
            source_path: analyzer.source_name.clone(),
            source_kind: "mediawiki_revision_history".into(),
            reason: "older page revisions were intentionally omitted".into(),
            raw_metadata: BTreeMap::from([(
                "omitted_revision_count".into(),
                serde_json::Value::from(analyzer.omitted_revisions),
            )]),
        });
        analyzer.record_diagnostic(ImportDiagnostic {
            severity: ImportDiagnosticSeverity::Warning,
            code: "mediawiki_revision_history_omitted".into(),
            message: format!(
                "{} older page revisions were omitted; only each latest revision was staged.",
                analyzer.omitted_revisions
            ),
            source_path: Some(analyzer.source_name.clone()),
            object_id: None,
        })?;
    }
    analyzer
        .import
        .objects
        .sort_by(|left, right| left.source_path.cmp(&right.source_path));
    analyzer
        .import
        .refresh_summary(analyzer.folders.len(), metadata.len());
    analyzer.import.validate()?;
    Ok(analyzer.import)
}

#[cfg(test)]
mod tests;
