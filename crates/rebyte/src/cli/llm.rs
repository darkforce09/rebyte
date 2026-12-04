//! Thin CLI dispatch for `rebyte llm <prompt|list|show|ladder|ping>`.

use std::path::{Path, PathBuf};

use clap::{Args, Subcommand, ValueEnum};
use rebyte_core::job_context::emit_stdout;

use crate::Error;
use crate::systems::llm_dry_run::{self, DryRunOutcome, DryRunStage, LadderSelection, PromptDump};
use crate::systems::selection::{PROMPT_DEFAULTS, Selection};

/// Exit code of `llm prompt` when the stage does not apply to the function.
const NOT_APPLICABLE_EXIT: i32 = 3;

/// Stage whose first model turn `llm prompt` builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum StageArg {
    Step,
    Header,
    Agent,
}

#[derive(Subcommand)]
pub(crate) enum LlmAction {
    /// Print the exact system text, first-turn prompt and request a model call would send for one function (no model call).
    Prompt {
        #[command(flatten)]
        selection: Selection,
        #[command(flatten)]
        ladder: LadderSelection,
        /// Model-calling stage.
        #[arg(long, value_enum, default_value = "step")]
        stage: StageArg,
        /// Write `system.md`, `prompt.md` and `request.json` into this folder instead of
        /// printing (one subfolder per function when several are selected).
        #[arg(long, value_name = "DIR")]
        out: Option<PathBuf>,
    },
    /// List the compiled providers, models and efforts, and the local ladders.
    List,
    /// Print the resolved settings of one model, each with the layer it came from.
    Show {
        /// Model as `provider/model[:effort]` (`claude/sonnet:low`).
        model: String,
        /// Output machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show, replace or reset this machine's ladders (`.rebyte/config/pipeline.json`);
    /// without a subcommand, shows one ladder.
    #[command(args_conflicts_with_subcommands = true)]
    Ladder {
        #[command(subcommand)]
        action: Option<LadderAction>,
        #[command(flatten)]
        show: LadderShow,
    },
    /// Make one tiny real call and print its reply, tokens, latency and cost (no database write).
    Ping {
        /// Model as `provider/model[:effort]` (`claude/sonnet:low`).
        model: String,
    },
}

/// What `llm ladder show` prints.
#[derive(Args, Debug, Clone, PartialEq, Eq)]
pub(crate) struct LadderShow {
    #[command(flatten)]
    pub ladder: LadderSelection,
    /// Only the steps that apply to a function of this many bytes.
    #[arg(long)]
    pub size: Option<u64>,
    /// Output machine-readable JSON.
    #[arg(long)]
    pub json: bool,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub(crate) enum LadderAction {
    /// Print a ladder's steps, header and agent stages and switches.
    Show(LadderShow),
    /// Replace this machine's ladders with a file, or change only the default ladder; every
    /// model is checked against the compiled catalog first.
    #[command(group(clap::ArgGroup::new("change").required(true).multiple(true)))]
    Set {
        /// File in the `pipeline.json` shape (`default_ladder`, `ladders`).
        #[arg(group = "change")]
        file: Option<PathBuf>,
        /// Ladder a job uses when none is named.
        #[arg(long = "default", value_name = "NAME", group = "change")]
        default_ladder: Option<String>,
    },
    /// Overwrite this machine's ladders with the compiled default ladders.
    Reset,
}

pub(super) fn run(action: LlmAction) -> Result<i32, Error> {
    match action {
        LlmAction::Prompt {
            selection,
            ladder,
            stage,
            out,
        } => run_prompt(selection, ladder, stage, out),
        LlmAction::List => {
            emit_stdout(llm_dry_run::catalog_list()?.trim_end().to_string());
            Ok(0)
        }
        LlmAction::Show { model, json } => {
            emit_stdout(
                llm_dry_run::catalog_show(&model, json)?
                    .trim_end()
                    .to_string(),
            );
            Ok(0)
        }
        LlmAction::Ladder { action, show } => match action.unwrap_or(LadderAction::Show(show)) {
            LadderAction::Show(LadderShow { ladder, size, json }) => {
                let ladder = ladder.resolve_active()?;
                emit_stdout(
                    llm_dry_run::ladder_view(&ladder, size, json)
                        .trim_end()
                        .to_string(),
                );
                Ok(0)
            }
            LadderAction::Set {
                file,
                default_ladder,
            } => {
                emit_stdout(llm_dry_run::set_ladders(file.as_deref(), default_ladder)?);
                Ok(0)
            }
            LadderAction::Reset => {
                emit_stdout(llm_dry_run::reset_ladders()?);
                Ok(0)
            }
        },
        LlmAction::Ping { model } => {
            let report = llm_dry_run::ping(&model)?;
            emit_stdout(report.text);
            Ok(if report.succeeded { 0 } else { 1 })
        }
    }
}

fn run_prompt(
    selection: Selection,
    ladder: LadderSelection,
    stage: StageArg,
    out: Option<PathBuf>,
) -> Result<i32, Error> {
    let ladder = ladder.resolve_active()?;
    let stage = match stage {
        StageArg::Step => DryRunStage::Step,
        StageArg::Header => DryRunStage::Header,
        StageArg::Agent => DryRunStage::Agent,
    };
    let picked = selection.resolve(PROMPT_DEFAULTS)?;
    let addresses: Vec<u64> = picked
        .units
        .iter()
        .flat_map(|unit| &unit.rows)
        .filter(|row| picked.filter.takes(row))
        .map(|row| row.address)
        .collect();
    if addresses.is_empty() {
        emit_stdout("no function selected");
        return Ok(1);
    }
    let several = addresses.len() > 1;
    let mut code = 0;
    for address in addresses {
        let prefix = if several {
            format!("=== {address:#x} ===\n")
        } else {
            String::new()
        };
        match llm_dry_run::prompt_dump(address, &ladder, stage)? {
            DryRunOutcome::NotApplicable(reason) => {
                emit_stdout(format!("{prefix}not applicable: {reason}"));
                code = NOT_APPLICABLE_EXIT;
            }
            DryRunOutcome::Built(dump) => match &out {
                Some(dir) if several => write_dump(&dir.join(format!("{address:#x}")), &dump)?,
                Some(dir) => write_dump(dir, &dump)?,
                None => emit_stdout(format!("{prefix}{}", render_dump(&dump))),
            },
        }
    }
    Ok(code)
}

fn request_text(dump: &PromptDump) -> String {
    serde_json::to_string_pretty(&dump.request).unwrap_or_default()
}

fn render_dump(dump: &PromptDump) -> String {
    format!(
        "=== system ===\n{}\n=== prompt ===\n{}\n=== request ===\n{}",
        dump.system,
        dump.prompt,
        request_text(dump)
    )
}

fn write_dump(dir: &Path, dump: &PromptDump) -> Result<(), Error> {
    let io = |path: PathBuf| {
        move |source| Error::Io {
            op: "writing",
            path,
            source,
        }
    };
    std::fs::create_dir_all(dir).map_err(io(dir.to_path_buf()))?;
    for (name, text) in [
        ("system.md", dump.system.clone()),
        ("prompt.md", dump.prompt.clone()),
        ("request.json", request_text(dump) + "\n"),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(io(path.clone()))?;
    }
    Ok(())
}
