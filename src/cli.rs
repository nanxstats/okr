//! Command-line parsing and command dispatch.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Args, Parser, Subcommand};
use serde::Serialize;
use tempfile::NamedTempFile;
use toml_edit::{DocumentMut, Item, Table, Value, value};

use crate::config::{Config, Repository, SNAPSHOT_BASE_URL};
use crate::fetch::{Cache, Fetcher};
use crate::hosttools::HostTools;
use crate::lock::{LOCK_VERSION, Lockfile, VerificationReport, config_digest, verify_vendor};
use crate::manifest::{update_agents_file, update_gitignore, update_rbuildignore, write_manifests};
use crate::progress::SyncProgress;
use crate::resolve::{TieredGithubApi, resolve_with_progress};
use crate::rlib::{CoherenceReport, CoherenceStatus, Inspection, check_coherence};
use crate::spec::RemoteSpec;
use crate::vendor::vendor_with_progress;
use crate::{Error, Result};

#[derive(Debug, Parser)]
#[command(
    name = "okr",
    version,
    about,
    after_long_help = "Examples:\n  okr init\n  okr add pharmaverse/admiral@v1.5.0\n  okr sync\n  okr verify --strict --json\n\nokr downloads and verifies R source context without installing R or R packages."
)]
pub struct Cli {
    /// Path to the project configuration file.
    #[arg(long, global = true, default_value = "okr.toml")]
    pub config: PathBuf,

    /// Suppress informational output.
    #[arg(long, global = true, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Print extra diagnostic detail.
    #[arg(long, global = true, conflicts_with = "quiet")]
    pub verbose: bool,

    /// Output JSON for status or verify.
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a project configuration.
    Init(InitArgs),
    /// Add package or reference source declarations.
    Add(AddArgs),
    /// Resolve, download, vendor, lock, and check project sources.
    Sync(SyncArgs),
    /// Report project, tool, cache, and library coherence status.
    Status(StatusArgs),
    /// Verify the vendored tree against okr.lock.
    Verify(VerifyArgs),
}

#[derive(Debug, Args)]
#[command(
    after_long_help = "Profiles are planned for milestone 0.2. Omit --profile to write the default configuration."
)]
pub struct InitArgs {
    /// Profile name or path (planned for milestone 0.2).
    #[arg(long)]
    pub profile: Option<String>,

    /// Overwrite an existing configuration file.
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, Args)]
#[command(
    after_long_help = "Examples:\n  okr add rpact\n  okr add pharmaverse/admiral@v1.5.0\n  okr add github::tidyverse/ggplot2\n  okr add r-lib/testthat@\\*release\n  okr add gitlab::jimhester/covr@abc123\n  okr add bitbucket::sulab/mygene.r@default\n  okr add git::git@ghe.example:stats/simlib.git@v2.1\n  okr add --reference git::https://codeberg.org/org/protocols.git@main\n\nDirect url:: archives (.tar.gz, .tgz, or .zip) require table form in okr.toml with a sha256 pin. Bare names such as `rpact` add a CRAN `*` entry resolved from project.snapshot or project.repo-url."
)]
pub struct AddArgs {
    /// Source specifications to add.
    #[arg(required = true)]
    pub specs: Vec<String>,

    /// Add entries under `[references]` instead of `[packages]`.
    #[arg(long, help = "Add entries under [references] instead of [packages]")]
    pub reference: bool,
}

#[derive(Debug, Args)]
#[command(
    after_long_help = "Examples:\n  okr sync\n  okr sync --offline\n  okr sync --strict\n\n--offline disables downloads and Git clones and requires all locked artifacts in the local cache."
)]
pub struct SyncArgs {
    /// Disable network requests and Git clones, using only the local cache.
    #[arg(long)]
    pub offline: bool,

    /// Fail if installed R package versions do not match okr.lock.
    #[arg(long)]
    pub strict: bool,
}

#[derive(Debug, Args)]
#[command(
    after_long_help = "Examples:\n  okr status\n  okr status --json\n\nstatus is diagnostic and does not install or modify R packages. When project.strict is true, installed library mismatches exit with code 4."
)]
pub struct StatusArgs {}

#[derive(Debug, Args)]
#[command(
    after_long_help = "Examples:\n  okr verify\n  okr verify --json\n  okr verify --strict --json\n\nVendor tree mismatches always exit with code 4. With --strict, installed library version mismatches also exit with code 4."
)]
pub struct VerifyArgs {
    /// Fail if installed R package versions do not match okr.lock.
    #[arg(long)]
    pub strict: bool,
}

pub fn run(cli: Cli) -> Result<()> {
    let Cli {
        config,
        quiet,
        verbose,
        json,
        command,
    } = cli;
    match command {
        Command::Sync(arguments) => {
            reject_json(json, "sync")?;
            run_sync(&config, &arguments, quiet, verbose)
        }
        Command::Verify(arguments) => run_verify(&config, &arguments, json, quiet),
        Command::Init(arguments) => {
            reject_json(json, "init")?;
            run_init(&config, &arguments, quiet)
        }
        Command::Add(arguments) => {
            reject_json(json, "add")?;
            run_add(&config, &arguments, quiet)
        }
        Command::Status(_) => run_status(&config, json, quiet, verbose),
    }
}

const SNAPSHOT_LOOKBACK_DAYS: i64 = 14;

fn default_config(snapshot: &str, r_version: Option<&str>) -> String {
    let r_version = r_version
        .map(|version| format!("r-version = \"{version}\"\n"))
        .unwrap_or_default();
    format!(
        r#"[project]
{r_version}snapshot = "{snapshot}"
strict = false

[vendor]
path = "deps-src"
include-tests = true
exclude = []
gitignore = true

[manifest]
agents-file = false

[packages]

[references]
"#
    )
}

fn run_init(config_path: &Path, args: &InitArgs, quiet: bool) -> Result<()> {
    if args.profile.is_some() {
        return Err(Error::Config(
            "profiles are planned for milestone 0.2; omit --profile for the milestone 0.1 template"
                .into(),
        ));
    }
    if config_path.try_exists()? && !args.force {
        return Err(Error::Config(format!(
            "{} already exists; pass --force to replace it",
            config_path.display()
        )));
    }
    let snapshot = discover_default_snapshot()?;
    let project = project_directory(config_path);
    let r_version = crate::rlib::detect_r_version_in(&project);
    let contents = default_config(&snapshot, r_version.as_deref());
    let config = Config::parse(&contents)?;
    atomic_write_preserving_permissions(config_path, &contents)?;
    update_gitignore(&project, &config)?;
    update_rbuildignore(&project, &config)?;
    if !quiet {
        println!("wrote {}", config_path.display());
        if let Some(version) = r_version {
            println!("recorded R {version} in project.r-version");
        }
        println!(
            "managed /{}/ in {}",
            config.vendor.path.display(),
            project.join(".gitignore").display()
        );
    }
    Ok(())
}

fn discover_default_snapshot() -> Result<String> {
    let cache = Cache::from_environment()?;
    let fetcher = Fetcher::new(cache, false)?;
    let today = SnapshotDate::today_utc()?;
    let snapshot = find_available_snapshot(today, |candidate| {
        fetcher
            .fetch_url_if_exists(
                &Repository::snapshot(candidate).index_url(),
                None,
                &format!("CRAN snapshot {candidate} PACKAGES index"),
            )
            .map(|artifact| artifact.is_some())
    })?;
    snapshot.ok_or_else(|| {
        let oldest = today.previous(SNAPSHOT_LOOKBACK_DAYS - 1);
        Error::Fetch(format!(
            "could not find an available dated CRAN snapshot at {SNAPSHOT_BASE_URL} between {oldest} and {today}"
        ))
    })
}

fn find_available_snapshot(
    today: SnapshotDate,
    mut is_available: impl FnMut(&str) -> Result<bool>,
) -> Result<Option<String>> {
    for offset in 0..SNAPSHOT_LOOKBACK_DAYS {
        let candidate = today.previous(offset).to_string();
        if is_available(&candidate)? {
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SnapshotDate {
    days_since_epoch: i64,
}

impl SnapshotDate {
    fn today_utc() -> Result<Self> {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| {
                Error::Io(std::io::Error::other(format!(
                    "system clock is before the Unix epoch: {error}"
                )))
            })?;
        let days_since_epoch = i64::try_from(elapsed.as_secs() / 86_400)
            .map_err(|error| Error::Io(std::io::Error::other(error)))?;
        Ok(Self { days_since_epoch })
    }

    const fn previous(self, days: i64) -> Self {
        Self {
            days_since_epoch: self.days_since_epoch - days,
        }
    }

    fn civil(self) -> (i64, i64, i64) {
        // Howard Hinnant's civil-from-days algorithm with day zero at
        // 1970-01-01, avoiding a date crate dependency.
        let shifted = self.days_since_epoch + 719_468;
        let era = if shifted >= 0 {
            shifted
        } else {
            shifted - 146_096
        } / 146_097;
        let day_of_era = shifted - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let mut year = year_of_era + era * 400;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_prime = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
        let month = month_prime + if month_prime < 10 { 3 } else { -9 };
        year += i64::from(month <= 2);
        (year, month, day)
    }
}

impl std::fmt::Display for SnapshotDate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (year, month, day) = self.civil();
        write!(formatter, "{year:04}-{month:02}-{day:02}")
    }
}

fn run_add(config_path: &Path, args: &AddArgs, quiet: bool) -> Result<()> {
    let input = fs::read_to_string(config_path).map_err(|error| {
        Error::Config(format!(
            "could not read configuration {}: {error}",
            config_path.display()
        ))
    })?;
    Config::parse(&input)?;
    let mut document = input.parse::<DocumentMut>().map_err(|error| {
        Error::Config(format!(
            "invalid {} for editing: {error}",
            config_path.display()
        ))
    })?;
    let section = if args.reference {
        "references"
    } else {
        "packages"
    };
    if !document.as_table().contains_key(section) {
        document[section] = Item::Table(Table::new());
    }

    let other_section = if args.reference {
        "packages"
    } else {
        "references"
    };
    let mut added = Vec::new();
    for raw in &args.specs {
        let (name, stored) = if raw.contains('/') || raw.contains("::") {
            let parsed = RemoteSpec::parse(raw)?;
            (parsed.suggested_name(), raw.clone())
        } else if args.reference {
            return Err(Error::Spec(format!(
                "reference `{raw}` looks like a CRAN version; [references] requires a git or url source"
            )));
        } else {
            if raw.is_empty() || raw.contains(['@', '#']) {
                return Err(Error::Spec(format!(
                    "invalid CRAN package name `{raw}`; use a bare package name"
                )));
            }
            (raw.clone(), "*".into())
        };
        if editable_section_contains(&document, section, &name)? {
            return Err(Error::Config(format!(
                "[{section}].{name} already exists; edit it directly to change its source"
            )));
        }
        if editable_section_contains(&document, other_section, &name)? {
            return Err(Error::Config(format!(
                "entry name `{name}` already exists in [{other_section}]"
            )));
        }
        editable_section_insert(&mut document, section, &name, stored)?;
        added.push(name);
    }

    let output = document.to_string();
    Config::parse(&output)?;
    atomic_write_preserving_permissions(config_path, &output)?;
    if !quiet {
        for name in added {
            println!("added {name} to [{section}]");
        }
    }
    Ok(())
}

fn editable_section_contains(document: &DocumentMut, section: &str, name: &str) -> Result<bool> {
    let Some(item) = document.get(section) else {
        return Ok(false);
    };
    if let Some(table) = item.as_table() {
        Ok(table.contains_key(name))
    } else if let Some(table) = item.as_inline_table() {
        Ok(table.contains_key(name))
    } else {
        Err(Error::Config(format!(
            "`{section}` must be a TOML table or inline table"
        )))
    }
}

fn editable_section_insert(
    document: &mut DocumentMut,
    section: &str,
    name: &str,
    stored: String,
) -> Result<()> {
    let item = document
        .get_mut(section)
        .ok_or_else(|| Error::Config(format!("missing [{section}] section while applying edit")))?;
    if let Some(table) = item.as_table_mut() {
        table.insert(name, value(stored));
        Ok(())
    } else if let Some(table) = item.as_inline_table_mut() {
        table.insert(name, Value::from(stored));
        Ok(())
    } else {
        Err(Error::Config(format!(
            "`{section}` must be a TOML table or inline table"
        )))
    }
}

fn run_status(config_path: &Path, json: bool, quiet: bool, _verbose: bool) -> Result<()> {
    let project = project_directory(config_path);
    let config = Config::load(config_path)?;
    let lock_path = project.join("okr.lock");
    let lock = Lockfile::load_optional(&lock_path)?;
    let tools = HostTools::new().availability();
    let cache = Cache::from_environment()?;
    let cache_stats = cache.stats()?;
    let inspection = crate::rlib::inspect_in(&project);
    let current_config_digest = config_digest(&config)?;
    let lock_fresh = lock
        .as_ref()
        .map(|lock| lock.config_digest == current_config_digest);
    let verification = lock
        .as_ref()
        .map(|lock| verify_vendor(&project, &config, lock));
    let coherence = lock.as_ref().map(|lock| check_coherence(lock, &inspection));
    let install = lock
        .as_ref()
        .and_then(|lock| (!lock.packages.is_empty()).then(|| install_command(lock)));
    let r_status = status_r(&inspection, config.project.r_version.as_deref());

    if json {
        let output = StatusJson {
            schema: 1,
            r: r_status,
            tools,
            lock: StatusLock {
                present: lock.is_some(),
                fresh: lock_fresh,
                environment_digest: lock.as_ref().map(|lock| lock.environment_digest.clone()),
            },
            vendor: StatusVendor {
                status: verification.as_ref().map_or("unlocked", |report| {
                    if report.is_clean() { "clean" } else { "drift" }
                }),
                mismatch_count: verification
                    .as_ref()
                    .map_or(0, |report| report.mismatches.len()),
            },
            coherence: coherence.as_ref(),
            cache: StatusCache {
                path: cache.root().display().to_string(),
                artifacts: cache_stats.artifacts,
                bytes: cache_stats.bytes,
            },
            install: install.as_deref(),
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&output)
                .map_err(|error| Error::Io(std::io::Error::other(error)))?
        );
    } else if !quiet {
        print_human_status(
            &r_status,
            tools,
            lock.as_ref(),
            lock_fresh,
            verification.as_ref(),
            coherence.as_ref(),
            cache.root(),
            cache_stats.artifacts,
            cache_stats.bytes,
            install.as_deref(),
        );
    }

    if config.project.strict
        && coherence
            .as_ref()
            .is_some_and(CoherenceReport::has_mismatches)
    {
        return Err(Error::Verification(
            "project.strict is true and installed library coherence failed".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
struct StatusR {
    status: &'static str,
    version: Option<String>,
    note: Option<String>,
    advisory_match: Option<bool>,
}

#[derive(Serialize)]
struct StatusJson<'a> {
    schema: u32,
    r: StatusR,
    tools: crate::hosttools::Availability,
    lock: StatusLock,
    vendor: StatusVendor,
    coherence: Option<&'a CoherenceReport>,
    cache: StatusCache,
    install: Option<&'a str>,
}

#[derive(Serialize)]
struct StatusLock {
    present: bool,
    fresh: Option<bool>,
    environment_digest: Option<String>,
}

#[derive(Serialize)]
struct StatusVendor {
    status: &'static str,
    mismatch_count: usize,
}

#[derive(Serialize)]
struct StatusCache {
    path: String,
    artifacts: u64,
    bytes: u64,
}

fn status_r(inspection: &Inspection, expected: Option<&str>) -> StatusR {
    match inspection {
        Inspection::Absent => StatusR {
            status: "absent",
            version: None,
            note: Some("Rscript not found; advisory checks skipped".into()),
            advisory_match: None,
        },
        Inspection::Unavailable { reason } => StatusR {
            status: "unavailable",
            version: None,
            note: Some(reason.clone()),
            advisory_match: None,
        },
        Inspection::Available { r_version, .. } => StatusR {
            status: "available",
            version: Some(r_version.clone()),
            note: None,
            advisory_match: expected.map(|expected| expected == r_version),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn print_human_status(
    r: &StatusR,
    tools: crate::hosttools::Availability,
    lock: Option<&Lockfile>,
    fresh: Option<bool>,
    verification: Option<&VerificationReport>,
    coherence: Option<&CoherenceReport>,
    cache: &Path,
    artifacts: u64,
    bytes: u64,
    install: Option<&str>,
) {
    match &r.version {
        Some(version) => println!("R: {version} ({})", r.status),
        None => println!(
            "R: {} ({})",
            r.status,
            r.note.as_deref().unwrap_or("no detail")
        ),
    }
    if r.advisory_match == Some(false) {
        println!("R version advisory: mismatch");
    }
    println!(
        "tools: git {}, gh {}",
        availability_word(tools.git),
        availability_word(tools.gh)
    );
    match (lock, fresh) {
        (None, _) => println!("lock: missing"),
        (Some(lock), Some(true)) => {
            println!("lock: fresh ({})", lock.environment_digest);
        }
        (Some(lock), Some(false)) => {
            println!("lock: stale config digest ({})", lock.environment_digest);
        }
        (Some(_), None) => println!("lock: present"),
    }
    match verification {
        None => println!("vendor: unlocked"),
        Some(report) if report.is_clean() => println!("vendor: clean"),
        Some(report) => {
            let count = report.mismatches.len();
            println!(
                "vendor: drift ({count} {})",
                plural(count, "mismatch", "mismatches")
            );
        }
    }
    if let Some(coherence) = coherence {
        println!("coherence: {}", coherence_status_word(coherence.status));
        for mismatch in &coherence.mismatches {
            println!(
                "  {}: installed {}, vendored {}",
                mismatch.package,
                mismatch
                    .installed_version
                    .as_deref()
                    .unwrap_or("<not installed>"),
                mismatch.vendored_version
            );
        }
    } else {
        println!("coherence: not checked (no lock)");
    }
    println!(
        "cache: {artifacts} {}, {bytes} {} at {}",
        plural_u64(artifacts, "artifact", "artifacts"),
        plural_u64(bytes, "byte", "bytes"),
        cache.display()
    );
    if let Some(install) = install {
        println!("install with:  {install}");
    }
}

const fn availability_word(available: bool) -> &'static str {
    if available {
        "available"
    } else {
        "unavailable"
    }
}

const fn coherence_status_word(status: CoherenceStatus) -> &'static str {
    match status {
        CoherenceStatus::Clean => "clean",
        CoherenceStatus::Mismatch => "mismatch",
        CoherenceStatus::Skipped => "skipped",
        CoherenceStatus::Unavailable => "unavailable",
    }
}

fn run_sync(
    config_path: &std::path::Path,
    args: &SyncArgs,
    quiet: bool,
    verbose: bool,
) -> Result<()> {
    let project_directory = project_directory(config_path);
    let config = Config::load(config_path)?;
    let lock_path = project_directory.join("okr.lock");
    let previous = match Lockfile::outdated_version(&lock_path)? {
        Some(version) => {
            if !quiet {
                eprintln!(
                    "warning: okr.lock uses lock version {version}; regenerating it as version {LOCK_VERSION}"
                );
            }
            None
        }
        None => Lockfile::load_optional(&lock_path)?,
    };
    let expected_config_digest = config_digest(&config)?;
    let fresh_previous = previous
        .as_ref()
        .filter(|lock| lock.config_digest == expected_config_digest);
    let declarations = config.declared_entries()?;
    let progress = SyncProgress::new(
        declarations.iter().map(|entry| entry.name.as_str()),
        quiet,
        verbose,
    );

    if let Some(lock) = fresh_previous
        && lock.okr_version == env!("CARGO_PKG_VERSION")
        && {
            progress.status("Verifying vendor tree");
            verify_vendor(&project_directory, &config, lock).is_clean()
        }
        && manifests_exist(&project_directory, &config)
    {
        update_agents_file(&project_directory, &config)?;
        update_gitignore(&project_directory, &config)?;
        update_rbuildignore(&project_directory, &config)?;
        // Close the live display before running R, because R startup files can
        // write to the terminal.
        progress.finish();
        let coherence = check_coherence(lock, &crate::rlib::inspect_in(&project_directory));
        emit_coherence(&config, lock, &coherence, quiet);
        if (args.strict || config.project.strict) && coherence.has_mismatches() {
            let count = coherence.mismatches.len();
            return Err(Error::Verification(format!(
                "installed library coherence failed for {count} {}",
                plural(count, "package", "packages")
            )));
        }
        if !quiet {
            println!("already synchronized; no changes");
            if verbose {
                println!("environment digest: {}", lock.environment_digest);
            }
        }
        return Ok(());
    }

    let cache = Cache::from_environment()?;
    let fetcher = Fetcher::new(cache, args.offline)?;
    let tools = HostTools::new();
    let github = TieredGithubApi::new(&tools)?;
    let resolution = resolve_with_progress(
        &config,
        &fetcher,
        &tools,
        &github,
        fresh_previous,
        &progress,
    )?;
    let vendored = vendor_with_progress(
        &project_directory,
        &config,
        &resolution,
        &fetcher,
        &tools,
        &progress,
    )?;
    // Close the live display before writing remaining files and running R,
    // because R startup files can write to the terminal.
    progress.finish();
    let lock = Lockfile::build(&config, &resolution, &vendored)?;
    lock.write(&lock_path)?;
    write_manifests(&config, &lock, &vendored)?;
    update_agents_file(&project_directory, &config)?;
    update_gitignore(&project_directory, &config)?;
    update_rbuildignore(&project_directory, &config)?;
    let coherence = check_coherence(&lock, &crate::rlib::inspect_in(&project_directory));

    if !quiet {
        for warning in &vendored.warnings {
            eprintln!("warning: {warning}");
        }
        let count = vendored.entries.len();
        println!(
            "synchronized {count} source {}",
            plural(count, "entry", "entries")
        );
        if verbose {
            println!("environment digest: {}", lock.environment_digest);
            let stats = fetcher.cache().stats()?;
            println!(
                "cache: {} {}, {} {} at {}",
                stats.artifacts,
                plural_u64(stats.artifacts, "artifact", "artifacts"),
                stats.bytes,
                plural_u64(stats.bytes, "byte", "bytes"),
                fetcher.cache().root().display()
            );
        }
    }

    emit_coherence(
        &config,
        &lock,
        &coherence,
        quiet || !verbose && coherence.status == CoherenceStatus::Clean,
    );
    let strict = args.strict || config.project.strict;
    if strict && coherence.has_mismatches() {
        let count = coherence.mismatches.len();
        return Err(Error::Verification(format!(
            "installed library coherence failed for {count} {}",
            plural(count, "package", "packages")
        )));
    }
    Ok(())
}

fn run_verify(
    config_path: &std::path::Path,
    args: &VerifyArgs,
    json: bool,
    quiet: bool,
) -> Result<()> {
    let project_directory = project_directory(config_path);
    let config = Config::load(config_path)?;
    let lock = Lockfile::load(&project_directory.join("okr.lock"))?;
    let tree = verify_vendor(&project_directory, &config, &lock);
    let strict = args.strict || config.project.strict;
    let coherence =
        strict.then(|| check_coherence(&lock, &crate::rlib::inspect_in(&project_directory)));
    let coherence_failed = coherence
        .as_ref()
        .is_some_and(CoherenceReport::has_mismatches);
    let ok = tree.is_clean() && !coherence_failed;

    if json {
        let output = VerifyJson {
            schema: 1,
            ok,
            environment_digest: &tree.environment_digest,
            mismatches: &tree.mismatches,
            coherence: coherence.as_ref(),
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&output)
                .map_err(|error| Error::Io(std::io::Error::other(error)))?
        );
    } else if !quiet {
        emit_tree_report(&tree);
        if let Some(coherence) = &coherence {
            emit_coherence(&config, &lock, coherence, false);
        }
    }

    if ok {
        Ok(())
    } else {
        let count = tree.mismatches.len();
        Err(Error::Verification(format!(
            "verification failed with {count} tree {}{}",
            plural(count, "mismatch", "mismatches"),
            if coherence_failed {
                " and an installed library coherence mismatch"
            } else {
                ""
            }
        )))
    }
}

#[derive(Serialize)]
struct VerifyJson<'a> {
    schema: u32,
    ok: bool,
    environment_digest: &'a str,
    mismatches: &'a [crate::lock::FileMismatch],
    coherence: Option<&'a CoherenceReport>,
}

fn emit_tree_report(report: &VerificationReport) {
    if report.is_clean() {
        println!("verified {}", report.environment_digest);
        return;
    }
    let count = report.mismatches.len();
    eprintln!(
        "verification failed: {count} {}",
        plural(count, "mismatch", "mismatches")
    );
    for mismatch in &report.mismatches {
        eprintln!(
            "  {}/{}: {} ({:?})",
            mismatch.entry, mismatch.path, mismatch.entry_kind, mismatch.mismatch
        );
    }
}

fn emit_coherence(config: &Config, lock: &Lockfile, report: &CoherenceReport, quiet: bool) {
    match report.status {
        CoherenceStatus::Skipped => {
            if !quiet {
                println!(
                    "note: {}",
                    report.note.as_deref().unwrap_or("coherence check skipped")
                );
            }
        }
        CoherenceStatus::Unavailable => {
            if !quiet {
                eprintln!(
                    "warning: {}",
                    report
                        .note
                        .as_deref()
                        .unwrap_or("could not check installed library coherence")
                );
            }
        }
        CoherenceStatus::Clean => {
            if !quiet {
                println!("installed library coherence: clean");
            }
        }
        CoherenceStatus::Mismatch => {
            eprintln!("warning: installed R library does not match vendored sources:");
            for mismatch in &report.mismatches {
                eprintln!(
                    "  {}: installed {}, vendored {}",
                    mismatch.package,
                    mismatch
                        .installed_version
                        .as_deref()
                        .unwrap_or("<not installed>"),
                    mismatch.vendored_version
                );
            }
            eprintln!("install with:  {}", install_command(lock));
        }
    }
    if let (Some(expected), Some(actual)) = (&config.project.r_version, &report.r_version)
        && expected != actual
        && !quiet
    {
        eprintln!(
            "warning: project.r-version is {expected}, but detected R {actual} (advisory only)"
        );
    }
}

/// Builds the companion install command for locked packages, using the locked
/// repository for CRAN entries.
#[must_use]
pub fn install_command(lock: &Lockfile) -> String {
    let targets = lock
        .packages
        .iter()
        .map(|package| {
            if package.source == "cran" {
                package.name.clone()
            } else if let Some(commit) = &package.commit {
                format!("{}@{commit}", package.source)
            } else {
                package.source.clone()
            }
        })
        .map(|target| format!("\"{}\"", escape_r_string(&target)))
        .collect::<Vec<_>>()
        .join(",");
    let repository = locked_repository(lock)
        .map(|repository| format!(", repos=\"{}\"", escape_r_string(repository)));
    let expression = format!(
        "pak::pkg_install(c({targets}){})",
        repository.as_deref().unwrap_or("")
    );
    format!("Rscript -e '{}'", expression.replace('\'', "'\"'\"'"))
}

/// Extracts the CRAN repository root from locked package URLs so the install
/// command stays pinned even if `okr.toml` changes.
fn locked_repository(lock: &Lockfile) -> Option<&str> {
    lock.packages
        .iter()
        .filter(|package| package.source == "cran")
        .find_map(|package| {
            let url = package.url.as_deref()?;
            url.rfind("/src/contrib/").map(|root| &url[..root])
        })
}

const fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 { singular } else { plural }
}

const fn plural_u64<'a>(count: u64, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 { singular } else { plural }
}

fn escape_r_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn manifests_exist(project_directory: &std::path::Path, config: &Config) -> bool {
    let root = project_directory.join(&config.vendor.path);
    root.join("_manifest.json").is_file() && root.join("_manifest.md").is_file()
}

fn project_directory(config_path: &std::path::Path) -> PathBuf {
    let parent = config_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    if parent.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        parent.to_owned()
    }
}

fn reject_json(enabled: bool, command: &str) -> Result<()> {
    if enabled {
        Err(Error::Config(format!(
            "--json is not supported by `{command}`; use it with `status` or `verify`"
        )))
    } else {
        Ok(())
    }
}

fn atomic_write_preserving_permissions(path: &Path, contents: &str) -> Result<()> {
    let permissions = fs::metadata(path)
        .ok()
        .map(|metadata| metadata.permissions());
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(contents.as_bytes())?;
    temporary.flush()?;
    if let Some(permissions) = permissions {
        temporary.as_file().set_permissions(permissions)?;
    }
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| Error::Io(error.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::{
        Cli, SNAPSHOT_LOOKBACK_DAYS, SnapshotDate, default_config, find_available_snapshot,
        install_command,
    };
    use crate::lock::{FetchMethod, LOCK_VERSION, LockedPackage, Lockfile};
    use crate::{Error, config::Config};

    #[test]
    fn clap_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn snapshot_dates_are_rendered_across_calendar_boundaries() {
        let unix_epoch = SnapshotDate {
            days_since_epoch: 0,
        };
        assert_eq!(unix_epoch.to_string(), "1970-01-01");
        assert_eq!(unix_epoch.previous(1).to_string(), "1969-12-31");

        let march_2000 = SnapshotDate {
            days_since_epoch: 11_017,
        };
        assert_eq!(march_2000.to_string(), "2000-03-01");
        assert_eq!(march_2000.previous(1).to_string(), "2000-02-29");
    }

    #[test]
    fn initialization_selects_the_first_available_dated_snapshot() {
        let today = SnapshotDate {
            days_since_epoch: 11_017,
        };
        let mut tried = Vec::new();
        let selected = find_available_snapshot(today, |candidate| {
            tried.push(candidate.to_owned());
            Ok(candidate == "2000-02-28")
        })
        .unwrap();

        assert_eq!(selected.as_deref(), Some("2000-02-28"));
        assert_eq!(tried, ["2000-03-01", "2000-02-29", "2000-02-28"]);
    }

    #[test]
    fn initialization_stops_after_the_bounded_snapshot_lookback() {
        let today = SnapshotDate {
            days_since_epoch: 11_017,
        };
        let mut attempts = 0;
        let selected = find_available_snapshot(today, |_| {
            attempts += 1;
            Ok(false)
        })
        .unwrap();

        assert_eq!(selected, None);
        assert_eq!(attempts, SNAPSHOT_LOOKBACK_DAYS);
    }

    #[test]
    fn snapshot_probe_errors_are_not_misreported_as_missing_dates() {
        let today = SnapshotDate {
            days_since_epoch: 11_017,
        };
        let error =
            find_available_snapshot(today, |_| Err(Error::Fetch("network unavailable".into())))
                .unwrap_err();
        assert!(error.to_string().contains("network unavailable"));
    }

    #[test]
    fn install_command_reads_the_repository_from_the_locked_package_urls() {
        let package =
            |name: &str, source: &str, url: Option<&str>, commit: Option<&str>| LockedPackage {
                name: name.into(),
                version: "1.0.0".into(),
                source: source.into(),
                url: url.map(str::to_owned),
                reference: None,
                commit: commit.map(str::to_owned),
                fetch_method: FetchMethod::Tarball,
                tree_digest: format!("sha256:{}", "a".repeat(64)),
                license: None,
            };
        let lock = |packages: Vec<LockedPackage>| Lockfile {
            version: LOCK_VERSION,
            okr_version: env!("CARGO_PKG_VERSION").into(),
            snapshot: None,
            config_digest: format!("sha256:{}", "b".repeat(64)),
            environment_digest: format!("sha256:{}", "c".repeat(64)),
            packages,
            references: Vec::new(),
        };
        let remote = package("admiral", "github::pharmaverse/admiral", None, Some("9f2c"));

        // An archived version sits below `src/contrib/Archive`, and the
        // repository is still the part of the URL before `src/contrib`.
        let archived = package(
            "cli",
            "cran",
            Some("https://ppm.example.test/cran/latest/src/contrib/Archive/cli/cli_1.0.0.tar.gz"),
            None,
        );
        assert_eq!(
            install_command(&lock(vec![remote.clone(), archived])),
            "Rscript -e 'pak::pkg_install(c(\"github::pharmaverse/admiral@9f2c\",\"cli\"), repos=\"https://ppm.example.test/cran/latest\")'"
        );

        let dated = package(
            "rpact",
            "cran",
            Some("https://packagemanager.posit.co/cran/2026-06-30/src/contrib/rpact_1.0.0.tar.gz"),
            None,
        );
        assert_eq!(
            install_command(&lock(vec![dated])),
            "Rscript -e 'pak::pkg_install(c(\"rpact\"), repos=\"https://packagemanager.posit.co/cran/2026-06-30\")'"
        );

        // Remote packages alone need no repository.
        assert_eq!(
            install_command(&lock(vec![remote])),
            "Rscript -e 'pak::pkg_install(c(\"github::pharmaverse/admiral@9f2c\"))'"
        );
    }

    #[test]
    fn default_config_contains_a_valid_active_snapshot() {
        let rendered = default_config("2000-02-29", None);
        let config = Config::parse(&rendered).unwrap();
        assert_eq!(config.project.snapshot.as_deref(), Some("2000-02-29"));
        assert!(rendered.contains("snapshot = \"2000-02-29\"\n"));
        assert!(!rendered.contains("name ="));
        assert!(!rendered.contains("r-version"));
        assert!(!config.manifest.agents_file);
        assert!(rendered.contains("agents-file = false\n"));

        let rendered = default_config("2000-02-29", Some("4.5.2"));
        let config = Config::parse(&rendered).unwrap();
        assert_eq!(config.project.r_version.as_deref(), Some("4.5.2"));
    }
}
