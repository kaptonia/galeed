use super::*;
use crate::landing::{self, Back, OnErr, OnOk, Then};

impl Win {
    pub(super) fn gas_readable(&self) -> bool {
        self.shell.anchor.is_some() && self.shell.settings.chain_id().is_some_and(|c| self.shell.endpoints.iter().any(|e| e.chain == c))
    }

    pub(super) fn chain_read(&self) -> Result<Option<&Done>, &crate::fault::Fault> {
        self.shell.chain_reading()
    }

    pub(super) fn land(&mut self, ctx: &egui::Context, now: f64) {
        let spent = crate::own::gas_spent(&mut self.shell.chain_gas);
        let landed: Vec<crate::task::Outcome> = self.shell.drain_at(now).into_iter().filter(|o| !o.part).collect();
        if self.shell.followed && self.shell.rows_current() && std::mem::take(&mut self.shell.followed) && self.shell.settings.auto_anchor && self.shell.sendable_now() > 0 && self.ux.u3.confirm.is_none() {
            let n = crate::onchain::batch_count(&self.shell);
            self.u3_open_confirm(U3Confirm::Send { count: n });
        }
        self.paths_landed(ctx, &landed);
        let _then = |w: Then| landed.iter().any(|o| o.result.is_ok() && landing::of(o.kind).then == w);
        let write = self.shell.settings.chain_id();
        let paid: Vec<u64> = landed.iter().filter_map(|o| o.result.as_ref().ok().and_then(landing::paid_on)).chain(spent).collect();
        if (landed.iter().any(|o| landing::rereads_gas(o, &self.shell.tasks)) || paid.iter().any(|c| Some(*c) == write)) && self.gas_readable() {
            self.auto(Action::ReadChain, now);
        }
        let unread = |c: &u64| Some(*c) != write && self.shell.anchor.is_some_and(|a| self.shell.chain_gas.of(*c, &a).is_none());
        let owed = landed.iter().any(|o| !o.stale && matches!(&o.result, Ok(Done::ChainsGas { turn, .. }) if self.shell.chain_gas.owed_since(*turn, write)));
        if (paid.iter().any(unread) || owed) && self.shell.anchor.is_some() {
            self.auto(Action::ReadChainGas, now);
        }
        self.sync_landed(&landed, now);
        for o in &landed {
            if let (OnErr::Back(Back::Gate), false, Err(f)) = (landing::of(o.kind).err, o.stale, &o.result) {
                if let Some(site) = self.ux.gate_site.take() {
                    self.vault_back(site, Applied::Trouble(f.clone()), now);
                }
            }
        }
        let claimed: Vec<_> = landed.into_iter().filter_map(|o| self.ux.claim(o.kind).filter(|_| !landing::goes_back(o.kind, Back::Said)).map(|a| (o, a))).collect();
        for (o, asked) in claimed {
            let kind = o.kind;
            if o.renoded {
                continue;
            }
            let good = match &o.result {
                Ok(d) => !done_is_bad(d),
                Err(_) => false,
            };
            if !matches!(o.result, Ok(Done::Submitted { .. }) | Ok(Done::GatePassed { .. })) && !(o.stale && o.result.is_ok()) {
                self.ux.landed.insert(kind, (good, now));
            }
            if o.result.is_ok() && (landing::of(kind).ok == OnOk::Quiet || o.stale) {
                continue;
            }
            let out = match &o.result {
                _ => None,
            };
            let (said, tone) = match o.result {
                Ok(Done::Check(r)) => (if r.missing.is_empty() { t(Key::SaidSelfCheck).to_string() } else { r.outcome() }, if r.missing.is_empty() { Tone::Note } else { Tone::Bad }),
                Ok(Done::Archive { bytes, items, .. }) => (fill2(Key::SaidMeasured, &size_say(bytes), &items.to_string()), Tone::Note),
                Ok(Done::Chain { gas_wei, .. }) => match gas_wei {
                    Some(w) => (fill1(Key::SaidChain, &self.write_gas_words(&eth_held(w))), Tone::Note),
                    None => (t(Key::SaidChainNone).to_string(), Tone::Bad),
                },
                Ok(Done::Reconciled { complete, entries, .. }) => (fill2(Key::SaidReconciled, &entries.to_string(), t(if complete { Key::DraftWalkClean } else { Key::DraftWalkFindings })), if complete { Tone::Alert } else { Tone::Bad }),
                Ok(Done::Audited { label, complete, entries, fragment, .. }) => {
                    let (said, fine) = self.own_audit_said(&label);
                    (fill3(Key::SaidAudited, &said, &entries.to_string(), &crate::auditx::basis_said(&fragment)), if complete || fine { Tone::Note } else { Tone::Bad })
                }
                Ok(Done::Ledger { rows, strays, .. }) => (fill2(Key::SaidLedger, &rows.len().to_string(), &strays.to_string()), if strays == 0 { Tone::Note } else { Tone::Bad }),
                Ok(Done::Keystore(crate::task::Keystore::BackedUp { path, .. })) => (fill1(Key::SaidKeyBackedUp, &folder_of(&path)), Tone::Note),
                Ok(Done::BackupMade { path, .. }) => (fill1(Key::SaidBackupMade, &width::file_name(&path)), Tone::Note),
                Ok(Done::BackupSeen { .. }) | Ok(Done::Unbacked(_)) => continue,
                Ok(Done::Vault(_)) => continue,
                Ok(Done::Path(_)) => continue,
                Ok(Done::CliPath(galeed_os::cli_path::State::On)) => (t(Key::SaidCliPathOn).to_string(), Tone::Note),
                Ok(Done::CliPath(galeed_os::cli_path::State::Off)) => (t(Key::SaidCliPathOff).to_string(), Tone::Note),
                Ok(Done::CliPath(_)) => continue,
                Ok(Done::Gas { .. }) | Ok(Done::Copied { .. }) | Ok(Done::Seated(_)) => continue,
                Ok(Done::Peeked(_)) | Ok(Done::Looked(_)) | Ok(Done::Regained { .. }) | Ok(Done::Kept(_)) | Ok(Done::Updated(_)) => continue,
                Ok(Done::ChainChecked { .. }) | Ok(Done::ChainRead { .. }) | Ok(Done::ChainsRead(_)) | Ok(Done::ChainGas { .. }) | Ok(Done::ChainsGas { .. }) | Ok(Done::GenesisAsked(_)) => continue,
                Ok(Done::GatePassed { .. }) => continue,
                Ok(Done::FetchConflict { .. }) => continue,
                Ok(Done::TailChecked { .. }) => continue,
                Ok(Done::Fetched { entries, tail, .. }) => match tail {
                    crate::restorex::Tail::Pass { anchors } => (fill2(Key::SaidFetched, &entries.to_string(), &anchors.to_string()), Tone::Note),
                    crate::restorex::Tail::NewerElsewhere { missing, .. } => (fill2(Key::SaidFetchedNewer, &entries.to_string(), &missing.to_string()), Tone::Bad),
                },
                Ok(Done::Submitted { .. }) => {
                    self.ux.asked.push(super::Asked { kind: crate::task::Kind::Anchor, word: asked.word, rail: true });
                    continue;
                }
                Ok(Done::Anchored { tx, state, .. }) if crate::action::receipt_failed(&state) => {
                    self.say_fault(&crate::fault::Fault::known(crate::fault::Known::SendFailed, tx), now);
                    continue;
                }
                Ok(Done::Anchored { unbumped: Some(f), .. }) => {
                    self.say_fault(&f, now);
                    continue;
                }
                Ok(Done::Anchored { voided: true, .. }) => continue,
                Ok(Done::Anchored { sent, confirmed, .. }) => {
                    if confirmed {
                        (fill1(Key::SaidSent, &sent.to_string()), Tone::Note)
                    } else {
                        (fill1(Key::SaidSubmitted, &sent.to_string()), Tone::Note)
                    }
                }
                Err(f) => {
                    if crate::watchx::is_network(&f) && f.then_key() != Some(Key::ExitRetryLater) {
                        self.say_fault(&f, now);
                    }
                    continue;
                }
            };
            let view = self.task_away(kind).then(|| vec![(t(Key::NavLook).to_string(), galeed_ui::toast::Act::Tag(kind as u64))]).unwrap_or_default();
            let why = out.and_then(|x| self.landing_note(x)).unwrap_or_default();
            self.toasts.say_keys(said, &why, "", tone, now, view);
        }

        for k in crate::task::Kind::ALL.into_iter().filter(|k| landing::goes_back(*k, Back::Said)) {
            if let Some(a) = self.shell.said.remove(&k) {
                self.said_back(k, a, now);
            }
        }
        if let Some(a) = self.shell.vault_said.take() {
            let site = self.ux.vault_site.take();
            self.ux.acting = self.ux.gated.iter().find(|(k, _)| *k == crate::task::Kind::Vault).map(|(_, w)| *w);
            let a = self.told(a, None, now);
            self.ux.acting = None;
            if let Some(site) = site {
                self.vault_back(site, a, now);
            }
        }
        if let Some(a) = self.shell.gate_said.take() {
            if !matches!(a, Applied::Started(_)) {
                self.ux.landed.insert(crate::task::Kind::Gate, (!matches!(a, Applied::Trouble(_) | Applied::Refused(_)), now));
            }
            self.ux.acting = self.ux.gated.iter().find(|(k, _)| *k == crate::task::Kind::Gate).map(|(_, w)| *w);
            let a = self.told(a, None, now);
            self.ux.acting = None;
            if !matches!(a, Applied::Started(_)) {
                if let Some(site) = self.ux.gate_site.take() {
                    self.vault_back(site, a, now);
                }
            }
        }
    }
}
