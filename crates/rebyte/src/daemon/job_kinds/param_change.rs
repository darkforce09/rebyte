//! Parameter changes applied to a paused job before it resumes: worker count and ladder.

use serde_json::Value;

use crate::Error;
use crate::systems::{agent_session, band_sweep, model_loop};

/// `params` of a job of `kind` with `jobs` and `ladder` set where given, checked by decoding
/// it as the kind's arguments and resolving its ladder. A new ladder replaces a `--model`
/// selection.
pub fn changed_params(
    kind: &str,
    params: &Value,
    jobs: Option<usize>,
    ladder: Option<&str>,
) -> Result<Value, Error> {
    let mut changed = params.clone();
    let Some(fields) = changed.as_object_mut() else {
        return Err(Error::Service(format!(
            "job parameters of `{kind}` are not an object"
        )));
    };
    if let Some(jobs) = jobs {
        if jobs == 0 {
            return Err(Error::Service("--jobs must be at least 1".to_string()));
        }
        fields.insert("jobs".to_string(), Value::from(jobs));
    }
    if let Some(ladder) = ladder {
        fields.insert("ladder".to_string(), Value::from(ladder));
        fields.insert("model".to_string(), Value::Null);
        fields.insert("tries".to_string(), Value::Null);
    }
    match kind {
        "run" => {
            serde_json::from_value::<model_loop::RunArgs>(changed.clone())?.options()?;
        }
        "agent" => {
            serde_json::from_value::<agent_session::AgentArgs>(changed.clone())?.options()?;
        }
        "sweep" => {
            serde_json::from_value::<band_sweep::SweepArgs>(changed.clone())?.options()?;
        }
        other => {
            return Err(Error::Service(format!(
                "`{other}` jobs take no --jobs or --ladder on resume"
            )));
        }
    }
    Ok(changed)
}
