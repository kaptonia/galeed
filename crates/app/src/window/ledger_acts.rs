use super::*;

pub(super) const DATE_W: f32 = 200.0;

pub(super) struct DetailActs {
    pub(super) chain: Option<Option<usize>>,
    pub(super) annotate: bool,
    pub(super) writes: bool,
    pub(super) verdict: bool,
    pub(super) refetch: bool,
}

#[derive(Default)]
pub(super) struct DetailHit {
    pub(super) send: Option<usize>,
    pub(super) queue: bool,
    pub(super) annotate: bool,
    pub(super) verdict: bool,
    pub(super) refetch: bool,
}

pub(super) fn detail_acts(ui: &mut egui::Ui, a: &DetailActs) -> DetailHit {
    let mut hit = DetailHit::default();
    if a.chain.is_none() && !a.annotate && !a.verdict && !a.refetch {
        return hit;
    }
    card::section(ui, t(Key::EntryActs), "", |ui| {
        card::form(ui, |ui, f| {
            match a.chain {
                Some(Some(n)) => {
                    if f.go(ui, t(Key::U3SendNow), "", true, "").clicked() {
                        hit.send = Some(n);
                    }
                }
                Some(None) => hit.queue = f.go(ui, t(Key::U3QueueIt), "", true, "").clicked(),
                None => {}
            }
            if a.annotate {
                hit.annotate = f.go(ui, t(Key::U3AnnotateGo), "", a.writes, "").clicked();
            }
            if a.verdict {
                hit.verdict = f.go(ui, t(Key::VerdictExport), "", true, "").clicked();
            }
            if a.refetch {
                hit.refetch = f.go(ui, t(Key::KitFetchAgain), "", true, "").clicked();
            }
        });
    });
    hit
}

pub(super) fn anchor_rows(ui: &mut egui::Ui, f: &mut card::Form, lamp: crate::ledgerx::Lamp, anchored_at: Option<u64>, at: Option<u64>, (id, shell): (&str, &crate::shell::Shell)) {
    let refused = crate::ledgerx::refusal_of(id, &shell.queue);
    match anchored_at {
        Some(a) if lamp == crate::ledgerx::Lamp::Anchored => {
            let when = crate::when::when(a);
            let _ = f.line(ui, None, t(Key::NavAnchoring), "", false, false, c(C::Ink), |ui| {
                ui.label(egui::RichText::new(&when).font(Type::MonoSmall.font()).color(c(C::Ink)));
                mark::mark(ui, Mark::Ok);
            });
        }
        _ => {
            let (tone, _) = lamp_pill(lamp);
            let _ = f.info(ui, t(Key::NavAnchoring), card::Show::Pill(&lamp_label(lamp, true, at), tone));
            if let (crate::ledgerx::Lamp::Refused, Some(code)) = (lamp, refused) {
                let _ = f.info(ui, t(Key::U3NoEstimateWhy), card::Show::Text(&crate::fault::refusal_words(code)));
            }
            if let Some(a) = anchored_at {
                let _ = f.info(ui, t(Key::U4RecordFirstAt), card::Show::Mono(&crate::when::when(a)));
            }
        }
    }
    for (chain, why) in crate::placing::owed_why(&shell.queue, id, crate::placing::reached(shell)).into_iter().filter(|(c, _)| *c != shell.queue.chain) {
        let words = match why {
            crate::placing::Owed::Waiting => lamp_label(crate::ledgerx::Lamp::Queued, true, None),
            crate::placing::Owed::NoNode => crate::fault::refusal_words(crate::fault::Known::NoEndpoint.as_str()),
            crate::placing::Owed::Refused(code) => crate::fault::refusal_words(&code),
        };
        let _ = f.info(ui, &crate::moves::chain_names(&[chain]), card::Show::Text(&words));
    }
}
