//! One hook per site: the proxy can patch an address once, so probes that hook the same site
//! share one merged hook, and each probe later reads back only its own values.

use crate::Error;
use crate::engines::c2trace::hooks::{MAX_SPECS, PlannedHook};
use crate::engines::c2trace::log::{Event, EventKind};

/// Where one probe hook's values sit inside a merged site hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Slot {
    /// Probe index.
    pub(super) probe: usize,
    /// Hook id inside the probe.
    pub(super) local: usize,
    /// Merged hook id.
    pub(super) site: usize,
    /// `(start, len)` of the probe's entry values.
    pub(super) entry: (usize, usize),
    /// `(start, len)` of the probe's exit values.
    pub(super) exit: (usize, usize),
    /// Whether the probe asked for return events.
    pub(super) wants_exit: bool,
}

/// Merges hooks of all probes that share a site and refuses sites whose displaced bytes overlap.
pub(super) fn merge_sites(
    per_probe: Vec<Vec<PlannedHook>>,
) -> Result<(Vec<PlannedHook>, Vec<Slot>), Error> {
    let mut sites: Vec<PlannedHook> = Vec::new();
    let mut slots = Vec::new();
    for (probe, hooks) in per_probe.into_iter().enumerate() {
        for (local, hook) in hooks.into_iter().enumerate() {
            let wants_exit = hook.log_exit;
            let site = match sites
                .iter()
                .position(|s| s.steal.hook_rva == hook.steal.hook_rva)
            {
                Some(site) => site,
                None => {
                    sites.push(PlannedHook {
                        entry: Vec::new(),
                        exit: Vec::new(),
                        log_exit: false,
                        ..hook.clone()
                    });
                    sites.len() - 1
                }
            };
            let merged = &mut sites[site];
            let entry = (merged.entry.len(), hook.entry.len());
            let exit = (merged.exit.len(), hook.exit.len());
            merged.entry.extend(hook.entry);
            merged.exit.extend(hook.exit);
            merged.log_exit |= wants_exit;
            if merged.entry.len() > MAX_SPECS || merged.exit.len() > MAX_SPECS {
                return Err(Error::Service(format!(
                    "probes ask for more than {MAX_SPECS} values at {}",
                    merged.label
                )));
            }
            slots.push(Slot {
                probe,
                local,
                site,
                entry,
                exit,
                wants_exit,
            });
        }
    }
    let mut by_address: Vec<&PlannedHook> = sites.iter().collect();
    by_address.sort_by_key(|h| h.steal.hook_rva);
    for pair in by_address.windows(2) {
        let end = pair[0].steal.hook_rva as usize + pair[0].steal.steal;
        if end > pair[1].steal.hook_rva as usize {
            return Err(Error::Service(format!(
                "hook sites {} and {} overlap (the first displaces bytes up to {end:#x})",
                pair[0].label, pair[1].label
            )));
        }
    }
    Ok((sites, slots))
}

/// Events of probe `probe`, with hook ids and values as that probe defined them.
pub(super) fn events_of(events: &[Event], slots: &[Slot], probe: usize) -> Vec<Event> {
    let mine: Vec<&Slot> = slots.iter().filter(|s| s.probe == probe).collect();
    let mut out = Vec::new();
    for event in events {
        for slot in mine.iter().filter(|s| s.site == event.hook) {
            let (start, len) = match event.kind {
                EventKind::Entry => slot.entry,
                EventKind::Exit if slot.wants_exit => slot.exit,
                EventKind::Exit => continue,
            };
            let end = (start + len).min(event.values.len());
            out.push(Event {
                hook: slot.local,
                values: event
                    .values
                    .get(start.min(end)..end)
                    .unwrap_or(&[])
                    .to_vec(),
                ..event.clone()
            });
        }
    }
    out
}
