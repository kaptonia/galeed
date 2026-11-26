use super::*;

pub(super) fn open_entry(shell: &mut Shell, id: &str) -> Result<(String, usize), crate::fault::Fault> {
    let home = shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    let d = crate::ledgerx::detail(home, id)?;
    Ok((d.id, d.bytes.len()))
}

pub(super) fn annotate(shell: &mut Shell, subject: &str, note_md: &str) -> Result<String, crate::fault::Fault> {
    let id = annotate_entry(shell, subject, note_md)?;
    if queue_it(shell, &id).next == Next::Send {
        shell.followed = true;
    }
    Ok(id)
}


fn annotate_entry(shell: &mut Shell, subject: &str, note_md: &str) -> Result<String, crate::fault::Fault> {
    let note_md = note_md.trim().to_string();
    if !subject.trim().is_empty() && !note_md.is_empty() && shell.home.is_none() {
        return Err(crate::fault::Fault::known(crate::fault::Known::NoHome, String::new()));
    }
    let in_ledger = |id: &str| shell.home.as_ref().is_some_and(|home| crate::ledgerx::detail(home, id).is_ok());
    let subject = galeed_cli::v1::annotation_judged(&note_md, Some(subject).filter(|s| !s.trim().is_empty()), in_ledger).map_err(|r| match r {
        galeed_cli::v1::AnnotationRefused::NoteEmpty => crate::fault::Fault::known(crate::fault::Known::EntryRefused, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail019).to_string())),
        galeed_cli::v1::AnnotationRefused::SubjectShape => crate::fault::Fault::known(crate::fault::Known::ContentShape, subject.trim().to_string()),
        galeed_cli::v1::AnnotationRefused::SubjectMissing => crate::fault::Fault::known(crate::fault::Known::SubjectMissing, subject.trim().to_string()),
    })?;
    let mut members = vec![(crate::entryx::NOTE_MD.to_string(), galeed::json::Value::Str(note_md))];
    if let Some(s) = subject {
        members.push(("subject".to_string(), galeed::json::Value::Str(s)));
    }
    members.sort_by(|a, b| a.0.cmp(&b.0));
    append_entry(shell, galeed::tokens::EntryType::Annotation, galeed::json::Value::Obj(members))
}

pub(super) fn desk_may_write(shell: &Shell) -> Result<(), crate::fault::Fault> {
    let Some(home) = shell.home.as_ref() else { return Ok(()) };
    let Some(key) = shell.desk.key().map(str::to_string).or_else(|| shell.anchor.map(|a| a.hex())) else { return Ok(()) };
    let root = crate::account::root_of(&shell.desk.data, &key);
    let dir = home.dir(crate::home::Slot::Ledger);
    match galeed_cli::vault_own::port().pen(&dir, &root) {
        Some(face) => Err(pen_refused(&face)),
        None => Ok(()),
    }
}

pub(crate) fn pen_refused(face: &galeed::json::Value) -> crate::fault::Fault {
    let said = galeed_cli::codes::said_by(face).unwrap_or_default();
    let name = face.get(galeed_cli::names::K_TOKEN).and_then(galeed::json::Value::as_str).map(str::to_string).or_else(|| galeed::answer::name_of(face)).unwrap_or_default();
    let base = crate::fault::Fault::known(crate::fault::Known::ReadOnly, said);
    match crate::desk_fault::Known::of_name(&name) {
        Some(k) if k != crate::desk_fault::Known::Own(crate::desk_fault::Name::PenElsewhere) => base.worded(Some(k.sentence()), crate::lang::Key::of_toast_next(&name).or(Some(k.next().key()))),
        _ => base,
    }
}

pub(super) fn append_entry(
    shell: &mut Shell,
    kind: galeed::tokens::EntryType,
    body: galeed::json::Value,
) -> Result<String, crate::fault::Fault> {
    append_typed(shell, kind.as_str(), body)
}

pub(super) fn append_typed(
    shell: &mut Shell,
    entry_type: &str,
    body: galeed::json::Value,
) -> Result<String, crate::fault::Fault> {
    shell.may_write_entries()?;
    desk_may_write(shell)?;
    let home = shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    let head = crate::ledgerx::head(home)?.ok_or_else(|| {
        crate::fault::Fault::known(
            crate::fault::Known::NoGenesis,
            crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail020).to_string()),
        )
    })?;
    let secret = signing_key(shell, crate::sign::Use::Sign(crate::sign::Face::Entry))?;
    let sealed = crate::entryx::seal(&secret, entry_type, head.0 + 1, Some(&head.1), body)?;
    land_sealed(shell, sealed)
}

pub(super) fn land_sealed(
    shell: &mut Shell,
    sealed: crate::entryx::Sealed,
) -> Result<String, crate::fault::Fault> {
    let home = shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    let ledger = home.ledger()?;
    let bare = sealed.id.trim_start_matches("0x");
    let name = galeed_store::EntryName::parse(bare).ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::Ledger, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail012, &[&(bare).to_string()])))
    })?;
    match ledger.append(&name, &sealed.bytes) {
        Ok(_) => {
            shell.book_changed();
            shell.count_here();
        }
        Err(t) => {
            return Err(crate::fault::Fault::known(
                crate::fault::Known::Ledger,
                format!("{t:?}"),
            ));
        }
    }
    Ok(sealed.id)
}

pub(super) fn queue_it(shell: &mut Shell, id: &str) -> Enqueued {
    enqueue(shell, id).1
}

pub(super) fn enqueue(shell: &mut Shell, id: &str) -> (bool, Enqueued) {
    let refused = shell.home.as_ref().and_then(|home| match home.ledger().and_then(|l| l.pile()) {
        Ok(pile) if crate::retire::signed_after_hand_off(&pile.items).iter().any(|x| x.eq_ignore_ascii_case(id)) => Some(crate::fault::Fault::unknown(format!("{} {id}", crate::retire::NOT_OWED))),
        Ok(_) => None,
        Err(f) => Some(f),
    });
    if let Some(f) = refused {
        shell.faults.push(f);
        return (false, Enqueued { queued: shell.queue.len(), next: Next::Held });
    }
    let Some(home) = shell.home.as_ref() else {
        return (false, Enqueued { queued: shell.queue.len(), next: Next::Held });
    };
    let at = now_secs();
    let landed = match crate::queue::amend(home, |q| q.push(id, at)) {
        Ok((said, q)) => {
            shell.queue = q;
            match said {
                crate::queue::Pushed::Queued | crate::queue::Pushed::InQueue => true,
                crate::queue::Pushed::Anchored => {
                    shell.faults.push(crate::fault::Fault::known(crate::fault::Known::AlreadyAnchored, id.to_string()));
                    false
                }
            }
        }
        Err(f) => {
            shell.faults.push(f);
            false
        }
    };
    let next = if !landed {
        Next::Held
    } else if shell.settings.auto_anchor {
        Next::Send
    } else {
        Next::Wait
    };
    (landed, Enqueued { queued: shell.queue.len(), next })
}

pub(super) fn queue_entry(shell: &mut Shell, id: &str) -> Result<(String, Enqueued), crate::fault::Fault> {
    shell.may_write_entries()?;
    let id = id.trim().to_string();
    if !galeed::hexform::is_hex32(&id) {
        return Err(crate::fault::Fault::known(crate::fault::Known::ContentShape, id));
    }
    let home = shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    crate::ledgerx::detail(home, &id).map_err(|_| {
        crate::fault::Fault::known(crate::fault::Known::SubjectMissing, id.clone())
    })?;
    if let Some(a) = shell.audit.as_ref() {
        if crate::ledgerx::anchored_of(&a.report).iter().any(|(h, _)| *h == id) {
            return Err(crate::fault::Fault::known(crate::fault::Known::AlreadyAnchored, id));
        }
    }
    if shell.queue.anchored_here(&id) {
        return Err(crate::fault::Fault::known(crate::fault::Known::AlreadyAnchored, id));
    }
    if shell.queue.has(&id) {
        return Ok((id, Enqueued { queued: shell.queue.len(), next: Next::Held }));
    }
    let n = queue_it(shell, &id);
    Ok((id, n))
}

#[cfg(test)]
mod pen_tests {
    use super::pen_refused;
    use galeed_cli::cmd::{refused_by, s};
    use galeed_cli::codes::Reason;

    #[test]
    fn the_write_gate_is_said_by_the_rule_it_answered() {
        let read_only = crate::fault::Known::ReadOnly.what();
        let gate = |rule: &str| pen_refused(&refused_by(Reason::DeskRule, rule, vec![("address", s("0x7e5f4552091a69125d5dfcb7b8c2659029395bdf"))]));
        for rule in [crate::state::GREY_BROKEN_CHAIN, galeed_cli::exit::R_BEHIND] {
            let k = crate::desk_fault::Known::of_name(rule).expect("the rule is a member of the desk's refusal table");
            let said = gate(rule).what_key();
            assert_eq!(said, Some(k.sentence()), "{rule}");
            assert_ne!(said, Some(read_only), "{rule} is not said as another window writing");
        }
        assert_eq!(gate(crate::desk_fault::Name::PenElsewhere.as_str()).what_key(), Some(read_only));
    }
}
