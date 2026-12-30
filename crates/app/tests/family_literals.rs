
use galeed::json::Value;

fn text(v: &Value, k: &str) -> String {
    v.member(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn utf8(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).expect("text")
}

fn name_of(signature: &str) -> String {
    signature.split('(').next().unwrap_or_default().to_string()
}

fn source_of(rel: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn quoted(rest: &str) -> Option<String> {
    let rest = rest.trim();
    let (raw, body) = match rest.strip_prefix('r') {
        Some(r) => (true, r.strip_prefix('"')?),
        None => (false, rest.strip_prefix('"')?),
    };
    let end = body.find('"')?;
    let text = &body[..end];
    Some(if raw { text.to_string() } else { text.replace("\\\\", "\\") })
}

fn written(rel: &str, name: &str) -> String {
    source_of(rel)
        .lines()
        .find_map(|l| {
            let l = l.trim();
            l.strip_prefix(&format!("{name}: ")).or_else(|| l.strip_prefix(&format!("pub const {name}: &str = "))).and_then(quoted)
        })
        .unwrap_or_else(|| panic!("{rel}: no {name}"))
}

const PACK_OWN: &str = "crates/galeed-pack/src/own.rs";

fn places() -> Vec<(&'static str, String)> {
    use galeed::cryptox::vault::{USE_RECEIVE, USE_RECOVERY};
    use galeed::literals::derivation_purpose;
    use galeed_venue::quote::field;
    vec![
        ("galeed_pack::own::WINDOWS.product", written(PACK_OWN, "product")),
        ("galeed_pack::own::WINDOWS.upgrade", written(PACK_OWN, "upgrade")),
        ("galeed_pack::own::WINDOWS.menu_id", written(PACK_OWN, "menu_id")),
        ("galeed_pack::own::WINDOWS.desktop_id", written(PACK_OWN, "desktop_id")),
        ("galeed_pack::own::WINDOWS.machine_path_id", written(PACK_OWN, "machine_path_id")),
        ("galeed_pack::own::WINDOWS.user_path_id", written(PACK_OWN, "user_path_id")),
        ("galeed_pack::own::WINDOWS.registry", written(PACK_OWN, "registry")),
        ("galeed::LAW", galeed::LAW.into()),
        ("galeed_os::cli_path::NAME", galeed_os::cli_path::NAME.into()),
        ("galeed_os::door::NAME_HEAD", galeed_os::door::NAME_HEAD.into()),
        ("galeed_os::cli_path::ENV_DIR", galeed_os::cli_path::ENV_DIR.into()),
        ("galeed_os::machine::POINTER", galeed_os::machine::POINTER.into()),
        ("galeed_os::machine::APP_DIR", galeed_os::machine::APP_DIR.into()),
        ("galeed_glue::door::FORM", galeed_glue::door::FORM.into()),
        ("galeed_papers::literals::NOTE", galeed_papers::literals::NOTE.into()),
        ("galeed_papers::literals::PASS", galeed_papers::literals::PASS.into()),
        ("galeed_papers::literals::REPORT", galeed_papers::literals::REPORT.into()),
        ("galeed_papers::literals::REFUSAL", galeed_papers::literals::REFUSAL.into()),
        ("galeed_roster::KIND_ROSTER", galeed_roster::KIND_ROSTER.into()),
        ("galeed_roster::KIND_GUILDCARD", galeed_roster::KIND_GUILDCARD.into()),
        ("galeed_roster::KIND_JUDGE", galeed_roster::KIND_JUDGE.into()),
        ("galeed_roster::KIND_GUILDAMANAH", galeed_roster::KIND_GUILDAMANAH.into()),
        ("galeed_papers::literals::SERVICE", galeed_papers::literals::SERVICE.into()),
        ("galeed_payout::KIND", galeed_payout::KIND.into()),
        ("galeed_payout::PREFIX", galeed_payout::PREFIX.into()),
        ("galeed_anchor::split::SALT_WORDS", galeed_anchor::split::SALT_WORDS.into()),
        ("galeed_roster::Kind::Roster.prefix()", galeed_roster::Kind::Roster.prefix().into()),
        ("galeed_roster::Kind::Guildcard.prefix()", galeed_roster::Kind::Guildcard.prefix().into()),
        ("galeed_roster::Kind::Judge.prefix()", galeed_roster::Kind::Judge.prefix().into()),
        ("galeed_roster::Kind::Guildamanah.prefix()", galeed_roster::Kind::Guildamanah.prefix().into()),
        ("galeed_roster::Kind::Verifier.prefix()", galeed_roster::Kind::Verifier.prefix().into()),
        ("galeed::kit::ANCHORED_CARRIED_SIGNATURE", galeed::kit::ANCHORED_CARRIED_SIGNATURE.into()),
        ("galeed_evidence::SPEC", galeed_evidence::SPEC.into()),
        ("galeed_evidence::SPEC_V2", galeed_evidence::SPEC_V2.into()),
        ("galeed_roster::POINTER_PREFIX", galeed_roster::POINTER_PREFIX.into()),
        ("galeed_papers::literals::DISPATCH", galeed_papers::literals::DISPATCH.into()),
        ("galeed_papers::literals::PAYLOAD_PREFIX", galeed_papers::literals::PAYLOAD_PREFIX.into()),
        ("galeed_anchor::abi::PUBLISH", name_of(galeed_anchor::abi::PUBLISH)),
        ("galeed_anchor::abi::SET_STATUS", name_of(galeed_anchor::abi::SET_STATUS)),
        ("galeed_anchor::abi::ANCHOR_CARRIED", name_of(galeed_anchor::abi::ANCHOR_CARRIED)),
        ("galeed_anchor::abi::ANCHOR_CARRIED_MANY", name_of(galeed_anchor::abi::ANCHOR_CARRIED_MANY)),
        ("galeed_anchor::abi::PUBLISHED", name_of(galeed_anchor::abi::PUBLISHED)),
        ("galeed_anchor::abi::STATUS_CHANGED", name_of(galeed_anchor::abi::STATUS_CHANGED)),
        ("galeed_anchor::abi::ANCHORED", name_of(galeed_anchor::abi::ANCHORED)),
        ("galeed_anchor::abi::BOOK_DECLARE", name_of(galeed_anchor::abi::BOOK_DECLARE)),
        ("galeed_anchor::abi::BOOK_ACCEDE", name_of(galeed_anchor::abi::BOOK_ACCEDE)),
        ("galeed_anchor::abi::BOOK_CURRENT", name_of(galeed_anchor::abi::BOOK_CURRENT)),
        ("galeed_anchor::abi::BOOK_ROOT", name_of(galeed_anchor::abi::BOOK_ROOT)),
        ("galeed_anchor::abi::BOOK_PENDING", name_of(galeed_anchor::abi::BOOK_PENDING)),
        ("galeed_anchor::abi::BOOK_ENTERED", name_of(galeed_anchor::abi::BOOK_ENTERED)),
        ("galeed_anchor::abi::BOOK_DECLARED", name_of(galeed_anchor::abi::BOOK_DECLARED)),
        ("galeed_anchor::abi::BOOK_ACCEDED", name_of(galeed_anchor::abi::BOOK_ACCEDED)),
        ("galeed::literals::succession_book(1)", format!("1:{}", galeed::literals::succession_book(1).unwrap_or_default())),
        ("galeed::literals::succession_book(11155111)", format!("11155111:{}", galeed::literals::succession_book(11155111).unwrap_or_default())),
        ("galeed::literals::succession_book(10)", format!("10:{}", galeed::literals::succession_book(10).unwrap_or_default())),
        ("galeed::literals::succession_book(8453)", format!("8453:{}", galeed::literals::succession_book(8453).unwrap_or_default())),
        ("galeed::literals::succession_book(11155420)", format!("11155420:{}", galeed::literals::succession_book(11155420).unwrap_or_default())),
        ("galeed::literals::succession_book(84532)", format!("84532:{}", galeed::literals::succession_book(84532).unwrap_or_default())),
        ("galeed::audit::BASIS_CHAINS", galeed::audit::BASIS_CHAINS.into()),
        ("galeed::literals::derivation_purpose(galeed::cryptox::vault::USE_RECOVERY)", derivation_purpose(USE_RECOVERY).unwrap_or_default()),
        ("galeed::literals::derivation_purpose(galeed::cryptox::vault::USE_RECEIVE)", derivation_purpose(USE_RECEIVE).unwrap_or_default()),
        ("app::keybox::LOCAL_INFO", utf8(app::keybox::LOCAL_INFO)),
        ("app::local::OWNER_DOMAIN", app::local::OWNER_DOMAIN.into()),
        ("app::local::PLACE_DOMAIN", app::local::PLACE_DOMAIN.into()),
        ("galeed_glue::sealed::MAGIC_V2", utf8(galeed_glue::sealed::MAGIC_V2)),
        ("galeed_glue::sealed::MAGIC", utf8(galeed_glue::sealed::MAGIC)),
        ("app::local::GONE", utf8(app::local::GONE)),
        ("app::backup::MAGIC", utf8(app::backup::MAGIC)),
        ("app::backup::EXT", app::backup::EXT.into()),
        ("app::backup::APP", app::backup::APP.into()),
        ("app::protocols::kind_literal()", app::protocols::kind_literal()),
        ("galeed_anchor::proposal::VERSION", galeed_anchor::proposal::VERSION.into()),
        ("app::served::kind_literal()", app::served::kind_literal()),
        ("galeed_cli::succession::REQUEST_KIND", galeed_cli::succession::REQUEST_KIND.into()),
        ("galeed_cli::succession::DECLARATION_KIND", galeed_cli::succession::DECLARATION_KIND.into()),
        ("galeed_cli::v7::B_LEFT_GUILD", galeed_cli::v7::B_LEFT_GUILD.into()),
        ("galeed_cli::zikaron::pointer_file()", galeed_cli::zikaron::pointer_file()),
        ("galeed_cli::zikaron::default_dir()", galeed_cli::zikaron::default_dir()),
        ("galeed_cli::zikaron::index_path()", galeed_cli::zikaron::index_path()),
        ("galeed_cli::zikaron::index_form()", galeed_cli::zikaron::index_form()),
        ("galeed_cli::zikaron::verified_dir()", galeed_cli::zikaron::verified_dir()),
        ("galeed_cli::zikaron::kit_manifest()", galeed_cli::zikaron::kit_manifest()),
        ("galeed_cli::zikaron::KEY_ANCHORED_ON", galeed_cli::zikaron::KEY_ANCHORED_ON.into()),
        ("galeed_cli::zikaron::verification_form()", galeed_cli::zikaron::verification_form()),
        ("galeed_os::ZIKARON_FOLDER", galeed_os::ZIKARON_FOLDER.into()),
        ("app::dossier::kit_prefix()", app::dossier::kit_prefix().unwrap_or_default()),
        ("galeed_cli::names::S_ACTIONS", galeed_cli::names::S_ACTIONS.into()),
        ("galeed_cli::names::S_QUOTE_KEYS", galeed_cli::names::S_QUOTE_KEYS.into()),
        ("galeed_cli::names::S_SUBMITTERS", galeed_cli::names::S_SUBMITTERS.into()),
        ("galeed_venue::quote::field::AUTO_ACCEPT", field::AUTO_ACCEPT.into()),
        ("galeed_venue::quote::field::TOKEN", field::TOKEN.into()),
        ("galeed_venue::quote::field::LAPSE_DEFAULT", field::LAPSE_DEFAULT.into()),
        ("galeed_venue::quote::field::RULING_WINDOW", field::RULING_WINDOW.into()),
        ("galeed_venue::quote::field::OFFER_WINDOW", field::OFFER_WINDOW.into()),
        ("galeed_venue::quote::field::FEE_UNIT[0]", field::FEE_UNIT[0].into()),
        ("galeed_venue::quote::field::FEE_UNIT[1]", field::FEE_UNIT[1].into()),
        ("galeed_venue::quote::field::FEED_TOKEN[0]", field::FEED_TOKEN[0].into()),
        ("galeed_venue::quote::field::FEED_TOKEN[1]", field::FEED_TOKEN[1].into()),
        ("galeed_venue::quote::field::FEED_UNIT[0]", field::FEED_UNIT[0].into()),
        ("galeed_venue::quote::field::FEED_UNIT[1]", field::FEED_UNIT[1].into()),
        ("galeed_venue::quote::field::MAX_STALE[0]", field::MAX_STALE[0].into()),
        ("galeed_venue::quote::field::MAX_STALE[1]", field::MAX_STALE[1].into()),
        ("galeed_venue::quote::field::PREMIUM[0]", field::PREMIUM[0].into()),
        ("galeed_venue::quote::field::PREMIUM[1]", field::PREMIUM[1].into()),
        ("galeed_venue::quote::field::FEE_FIXED[0]", field::FEE_FIXED[0].into()),
        ("galeed_venue::quote::field::FEE_FIXED[1]", field::FEE_FIXED[1].into()),
        ("galeed_venue::quote::field::FEE_BPS[0]", field::FEE_BPS[0].into()),
        ("galeed_venue::quote::field::FEE_BPS[1]", field::FEE_BPS[1].into()),
        ("galeed_venue::quote::field::FEE_MIN[0]", field::FEE_MIN[0].into()),
        ("galeed_venue::quote::field::FEE_MIN[1]", field::FEE_MIN[1].into()),
        ("galeed_venue::quote::field::FEE_MAX[0]", field::FEE_MAX[0].into()),
        ("galeed_venue::quote::field::FEE_MAX[1]", field::FEE_MAX[1].into()),
        ("galeed_venue::quote::field::AMOUNT_CAP[0]", field::AMOUNT_CAP[0].into()),
        ("galeed_venue::quote::field::AMOUNT_CAP[1]", field::AMOUNT_CAP[1].into()),
        ("app::home::HOME_STEM", app::home::HOME_STEM.into()),
        ("app::actions::KEYSTORE_PREFIX", app::actions::KEYSTORE_PREFIX.into()),
        ("galeed_os::TEST_DIR_HEAD", galeed_os::TEST_DIR_HEAD.into()),
        ("galeed_ui::own::mdedit::ID_HEAD", galeed_ui::own::mdedit::ID_HEAD.into()),
                ("galeed::marks::ENV", galeed::marks::ENV.into()),
        ("galeed::marks::CAP_ENV", galeed::marks::CAP_ENV.into()),
        ("galeed_net::USER_AGENT", galeed_net::USER_AGENT.into()),
        ("galeed_store::layout::ENTRY_SUFFIX", galeed_store::layout::ENTRY_SUFFIX.into()),
        ("galeed_store::layout::TMP_PREFIX", galeed_store::layout::TMP_PREFIX.into()),
        ("galeed_glue::names::HANDOFF_NOTE", galeed_glue::names::HANDOFF_NOTE.into()),
        ("galeed_glue::container::EXT_HAND", galeed_glue::container::EXT_HAND.into()),
        ("galeed_glue::container::EXT_KIT", galeed_glue::container::EXT_KIT.into()),
        ("galeed_glue::container::MAGIC", galeed_glue::container::MAGIC.into()),
        ("galeed_seal::places::credential_file_for", galeed_seal::places::credential_file_for("").trim_end_matches(".json").into()),
        ("galeed_seal::places::machine_file_for", galeed_seal::places::machine_file_for("")),
        ("galeed_seal::pens::FILE", galeed_seal::pens::FILE.into()),
        ("galeed_cli::ledger::WORK_LOCKS", galeed_cli::ledger::WORK_LOCKS.into()),
        ("galeed_seal::adopted::SALT_FILE", galeed_seal::adopted::SALT_FILE.into()),
        ("galeed_seal::adopted::LIST_FILE", galeed_seal::adopted::LIST_FILE.into()),
        ("galeed_seal::handover::NOTE_HEAD", galeed_seal::handover::NOTE_HEAD.into()),
        ("galeed_seal::credential::DOMAIN", utf8(galeed_seal::credential::DOMAIN)),
        ("galeed_seal::credential::PASS_ENV", galeed_seal::credential::PASS_ENV.into()),
        ("galeed_seal::credential::PASS_PREFIX", galeed_seal::credential::PASS_PREFIX.into()),
        ("galeed_cli::zikaron::kit_file_magic()", galeed_cli::zikaron::kit_file_magic().into()),
        ("galeed_cli::zikaron::addressed_magic()", galeed_cli::zikaron::addressed_magic().into()),
        ("galeed_store::places::IDENTITIES", galeed_store::places::IDENTITIES.into()),
        ("galeed_store::places::PAPERS", galeed_store::places::PAPERS.into()),
        ("galeed_store::places::SETTINGS", galeed_store::places::SETTINGS.into()),
        ("galeed_store::places::KEY_FORMAT_VERSION", galeed_store::places::KEY_FORMAT_VERSION.into()),
        ("galeed_store::places::fixed::PRECEDENT_INDEX", galeed_store::places::fixed::PRECEDENT_INDEX.into()),
        ("galeed_store::places::fixed::PENDING_ANCHORS", galeed_store::places::fixed::PENDING_ANCHORS.into()),
        ("galeed_store::places::fixed::ROSTER_CALLS", galeed_store::places::fixed::ROSTER_CALLS.into()),
        ("galeed_store::places::fixed::ENGAGEMENTS", galeed_store::places::fixed::ENGAGEMENTS.into()),
        ("galeed_cli::ledger::checked::FILE", galeed_cli::ledger::checked::FILE.into()),
        ("galeed_cli::ledger::checked::SEAT_PREFIX", galeed_cli::ledger::checked::SEAT_PREFIX.into()),
        ("galeed::marks::ENV", galeed::marks::ENV.into()),
        ("app::home::Slot::Settings.as_str()", app::home::Slot::Settings.as_str().into()),
        ("app::places::ACCOUNT", app::places::ACCOUNT.into()),
        ("galeed_seal::places::keybox_file_for", galeed_seal::places::keybox_file_for("").trim_end_matches(".json").into()),
        ("app::machine::FILE", app::machine::FILE.into()),
        ("app::home::PICKED", app::home::PICKED.into()),
        ("app::desk_port::OPENED_FILE", app::desk_port::OPENED_FILE.into()),
        ("app::lock::MACHINE_FILE", app::lock::MACHINE_FILE.into()),
        ("app::lock::LOCK_FILE", app::lock::LOCK_FILE.into()),
        ("galeed_seal::envelope::WINDOW_LOCK", galeed_seal::envelope::WINDOW_LOCK.into()),
        ("app::lock::MARK_FILE", app::lock::MARK_FILE.into()),
        ("app::keybox::member::SHAPE", app::keybox::member::SHAPE.into()),
        ("app::keybox::member::WRONG", app::keybox::member::WRONG.into()),
        ("app::keybox::member::KDF", app::keybox::member::KDF.into()),
        ("app::keybox::member::MARKS", app::keybox::member::MARKS.into()),
        ("app::keybox::member::PRIMARY", app::keybox::member::PRIMARY.into()),
        ("app::keybox::member::PIN", app::keybox::member::PIN.into()),
        ("app::keybox::member::RECOVERY", app::keybox::member::RECOVERY.into()),
        ("app::keybox::member::SLOTS", app::keybox::member::SLOTS.into()),
        ("app::keybox::member::CT", app::keybox::member::CT.into()),
        ("app::keybox::member::IV", app::keybox::member::IV.into()),
        ("app::keybox::member::SALT", app::keybox::member::SALT.into()),
        ("app::keybox::member::MAC", app::keybox::member::MAC.into()),
        ("app::keybox::member::BIND", app::keybox::member::BIND.into()),
        ("app::keybox::member::ID", app::keybox::member::ID.into()),
        ("app::keybox::member::TAG", app::keybox::member::TAG.into()),
        ("app::keybox::member::NAME", app::keybox::member::NAME.into()),
        ("app::keybox::member::ACCOUNT", app::keybox::member::ACCOUNT.into()),
        ("app::keybox::member::KIND", app::keybox::member::KIND.into()),
        ("app::keybox::member::N", app::keybox::member::N.into()),
        ("app::keybox::member::R", app::keybox::member::R.into()),
        ("app::keybox::member::P", app::keybox::member::P.into()),
        ("app::names::LABELS[0]", app::names::LABELS[0].into()),
        ("app::names::LABELS[1]", app::names::LABELS[1].into()),
        ("app::names::LABELS[2]", app::names::LABELS[2].into()),
        ("app::duty::Item::Unanchored.name()", app::duty::Item::Unanchored.name().into()),
        ("app::duty::Item::DispatchDeadline.name()", app::duty::Item::DispatchDeadline.name().into()),
        ("app::duty::Item::Offer.name()", app::duty::Item::Offer.name().into()),
        ("app::duty::Item::WithdrawStale.name()", app::duty::Item::WithdrawStale.name().into()),
        ("app::duty::Item::Window.name()", app::duty::Item::Window.name().into()),
        ("app::duty::Item::OverCap.name()", app::duty::Item::OverCap.name().into()),
        ("app::duty::Item::Disagreement.name()", app::duty::Item::Disagreement.name().into()),
        ("app::duty::Item::AuditAlert.name()", app::duty::Item::AuditAlert.name().into()),
        ("app::duty::Item::Advance.name()", app::duty::Item::Advance.name().into()),
        ("app::duty::Item::Claimable.name()", app::duty::Item::Claimable.name().into()),
        ("app::duty::Item::DualPublish.name()", app::duty::Item::DualPublish.name().into()),
        ("app::duty::Item::GuildVenue.name()", app::duty::Item::GuildVenue.name().into()),
        ("app::duty::Item::Submission.name()", app::duty::Item::Submission.name().into()),
        ("app::duty::Item::Moved.name()", app::duty::Item::Moved.name().into()),
        ("app::duty::Item::Silence.name()", app::duty::Item::Silence.name().into()),
        ("app::duty::Item::Lapse.name()", app::duty::Item::Lapse.name().into()),
        ("app::duty::Item::SubPending.name()", app::duty::Item::SubPending.name().into()),
        ("app::duty::Item::PoolCheck.name()", app::duty::Item::PoolCheck.name().into()),
        ("app::duty::Item::Engaged.name()", app::duty::Item::Engaged.name().into()),
        ("app::duty::Item::Proposal.name()", app::duty::Item::Proposal.name().into()),
        ("app::duty::Item::NoteDeadline.name()", app::duty::Item::NoteDeadline.name().into()),
        ("app::duty::Item::PassWindow.name()", app::duty::Item::PassWindow.name().into()),
        ("app::duty::Item::ReportGate.name()", app::duty::Item::ReportGate.name().into()),
        ("app::duty::Item::ReportMissing.name()", app::duty::Item::ReportMissing.name().into()),
        ("app::duty::Item::ReportUncommitted.name()", app::duty::Item::ReportUncommitted.name().into()),
        ("app::duty::Item::Owed.name()", app::duty::Item::Owed.name().into()),
        ("app::duty::Item::Served.name()", app::duty::Item::Served.name().into()),
        ("app::duty::Item::Unlisted.name()", app::duty::Item::Unlisted.name().into()),
        ("galeed_cli::names::SET_ZIKARON_DIR", galeed_cli::names::SET_ZIKARON_DIR.into()),
        ("galeed_cli::names::MODE_MANUAL", galeed_cli::names::MODE_MANUAL.into()),
        ("galeed_cli::names::MODE_DESK", galeed_cli::names::MODE_DESK.into()),
        ("app::offers::ACTION_NONE", app::offers::ACTION_NONE.into()),
        ("app::offers::ACTION_BY_HAND", app::offers::ACTION_BY_HAND.into()),
        ("app::offers::ACTION_SEND_NOW", app::offers::ACTION_SEND_NOW.into()),
        ("app::quality::key::WHY_TYPE", app::quality::key::WHY_TYPE.into()),
        ("app::quality::key::WHY_CASE", app::quality::key::WHY_CASE.into()),
        ("app::quality::key::WHY_SEAT", app::quality::key::WHY_SEAT.into()),
        ("app::quality::key::WHY_UNREAD", app::quality::key::WHY_UNREAD.into()),
        ("app::company::SECTION", app::company::SECTION.into()),
        ("galeed_venue::abi::SEATED", galeed_venue::abi::SEATED.into()),
        ("galeed_venue::abi::STATUS", galeed_venue::abi::STATUS.into()),
        ("galeed_venue::abi::PANEL", galeed_venue::abi::PANEL.into()),
        ("galeed_venue::abi::REDRAW", galeed_venue::abi::REDRAW.into()),
        ("app::amanah::kinds::presets()[0].quote_type", app::amanah::kinds::presets()[0].quote_type.clone()),
        ("app::amanah::kinds::presets()[2].quote_type", app::amanah::kinds::presets()[2].quote_type.clone()),
        ("app::amanah::kinds::presets()[0].views()[1].returns", app::amanah::kinds::presets()[0].views()[1].returns.clone()),
        ("app::amanah::kinds::presets()[2].views()[0].returns", app::amanah::kinds::presets()[2].views()[0].returns.clone()),
        ("app::amanah::kinds::presets()[2].views()[1].function", app::amanah::kinds::presets()[2].views()[1].function.clone()),
        ("app::amanah::kinds::presets()[2].views()[1].returns", app::amanah::kinds::presets()[2].views()[1].returns.clone()),
        ("app::amanah::kinds::presets()[2].views()[2].function", app::amanah::kinds::presets()[2].views()[2].function.clone()),
        ("app::amanah::kinds::presets()[2].views()[2].returns", app::amanah::kinds::presets()[2].views()[2].returns.clone()),
        ("app::standards::TABLE[0].complaint", app::standards::TABLE[0].complaint.into()),
        ("app::standards::TABLE[1].complaint", app::standards::TABLE[1].complaint.into()),
        ("galeed_venue::abi::PANEL_FROZEN", galeed_venue::abi::PANEL_FROZEN.into()),
        ("galeed_venue::abi::DRAW_ARMED", galeed_venue::abi::DRAW_ARMED.into()),
        ("galeed_venue::abi::PANEL_COUNT", galeed_venue::abi::PANEL_COUNT.into()),
        ("galeed_venue::abi::BOOK_COUNT", galeed_venue::abi::BOOK_COUNT.into()),
        ("galeed_venue::abi::PANEL_AT", galeed_venue::abi::PANEL_AT.into()),
        ("galeed_venue::abi::BOOK_ENGAGED", galeed_venue::abi::BOOK_ENGAGED.into()),
        ("app::panel::DRAWS_FILE", app::panel::DRAWS_FILE.into()),
        ("galeed_chain::consensus::SOURCING_AGREED", galeed_chain::consensus::SOURCING_AGREED.into()),
        ("galeed_chain::consensus::SOURCING_SINGLE", galeed_chain::consensus::SOURCING_SINGLE.into()),
        ("galeed_chain::consensus::SOURCING_DISAGREED", galeed_chain::consensus::SOURCING_DISAGREED.into()),
        ("galeed_chain::consensus::SOURCING_UNAVAILABLE", galeed_chain::consensus::SOURCING_UNAVAILABLE.into()),
        ("app::publish::SOURCING_EMPTY_SET", app::publish::SOURCING_EMPTY_SET.into()),
        ("app::publish::COMMITTED_DISAGREED", app::publish::COMMITTED_DISAGREED.into()),
        ("app::publish::COMMITTED_UNAVAILABLE", app::publish::COMMITTED_UNAVAILABLE.into()),
        ("app::publish::COMMITTED_SHAPE", app::publish::COMMITTED_SHAPE.into()),
        ("app::publish::COMMITTED_HEAD", app::publish::COMMITTED_HEAD.into()),
        ("app::publish::COMMITTED_FROM_PAST_HEAD", app::publish::COMMITTED_FROM_PAST_HEAD.into()),
        ("app::publish::COMMITTED_NO_SEAT", app::publish::COMMITTED_NO_SEAT.into()),
        ("app::publish::COMMITTED_NOT_OURS", app::publish::COMMITTED_NOT_OURS.into()),
        ("galeed_net::env::TIMEOUT_SECS", galeed_net::env::TIMEOUT_SECS.into()),
        ("galeed_net::env::TIMEOUT_MS", galeed_net::env::TIMEOUT_MS.into()),
        ("galeed_net::env::MAX_ANSWER_BYTES", galeed_net::env::MAX_ANSWER_BYTES.into()),
        ("app::keybox::SHAPE", app::keybox::SHAPE.into()),
        ("app::keybox::SHAPE_V2", app::keybox::SHAPE_V2.into()),
        ("app::keybox::SHAPE_V1", app::keybox::SHAPE_V1.into()),
        ("app::identity::SHAPE", app::identity::SHAPE.into()),
        ("app::identity::SHAPE_V1", app::identity::SHAPE_V1.into()),
        ("galeed_send::sent::SEAL_INFO", galeed_send::sent::SEAL_INFO.into()),
        ("galeed_send::sent::LOGS_INFO", galeed_send::sent::LOGS_INFO.into()),
        ("app::chainx::REST_KEYS_ENV", app::chainx::REST_KEYS_ENV.into()),
        ("galeed_chain::settled::FORM", galeed_chain::settled::FORM.into()),
        ("galeed_send::checked::PLAIN_DIR", galeed_send::checked::PLAIN_DIR.into()),
        ("app::machine::SHAPE", app::machine::SHAPE.into()),
        ("app::update::FORM", app::update::FORM.into()),
        ("app::backup::INDEX_FORM", app::backup::INDEX_FORM.into()),
        ("app::keybox::NAMES_INFO", utf8(app::keybox::NAMES_INFO)),
        ("app::keybox::BIND_DOMAIN", utf8(app::keybox::BIND_DOMAIN)),
        ("app::keybox::MEMBER_INFO", utf8(app::keybox::MEMBER_INFO)),
        ("app::local::PLACE_KEY_INFO", app::local::PLACE_KEY_INFO.into()),
        ("app::home::HOME_ENV", app::home::HOME_ENV.into()),
        ("galeed_os::DATA_VAR", galeed_os::DATA_VAR.into()),
        ("galeed_cli::names::ASKS_OUT", galeed_cli::names::ASKS_OUT.into()),
        ("galeed_net::LOOPBACK_ONLY_NAME", galeed_net::LOOPBACK_ONLY_NAME.into()),
        ("app::update::DIR", app::update::DIR.into()),
        ("app::own::UPDATE_PACKAGES[0].name", app::own::UPDATE_PACKAGES[0].name.into()),
        ("app::own::UPDATE_PACKAGES[1].name", app::own::UPDATE_PACKAGES[1].name.into()),
        ("app::own::UPDATE_PACKAGES[2].name", app::own::UPDATE_PACKAGES[2].name.into()),
        ("app::own::UPDATE_PACKAGES[3].name", app::own::UPDATE_PACKAGES[3].name.into()),
        ("app::own::UPDATE_PACKAGES[4].name", app::own::UPDATE_PACKAGES[4].name.into()),
        ("app::own::UPDATE_PACKAGES[5].name", app::own::UPDATE_PACKAGES[5].name.into()),
        ("app::own::UPDATE_PACKAGES[6].name", app::own::UPDATE_PACKAGES[6].name.into()),
        ("app::update::FILE", app::update::FILE.into()),
        ("app::update::SUMS", app::update::SUMS.into()),
        ("app::update::PART", app::update::PART.into()),
        ("app::own::UPDATE_REPO", app::own::UPDATE_REPO.into()),
        ("app::own::UPDATE_PUBLISHER", app::own::UPDATE_PUBLISHER.into()),
        ("app::own::UPDATE_REGISTRY", app::own::UPDATE_REGISTRY.into()),
        ("galeed_chain::scan::ANCHORED_SIGNATURE", galeed_chain::scan::ANCHORED_SIGNATURE.into()),
        ("galeed_ethbridge::table::OP_DEPOSIT.send", galeed_ethbridge::table::OP_DEPOSIT.send.into()),
        ("galeed_ethbridge::table::OP_DEPOSIT.log", galeed_ethbridge::table::OP_DEPOSIT.log.into()),
        ("galeed_ethbridge::table::OP_SEPOLIA_DEPOSIT.send", galeed_ethbridge::table::OP_SEPOLIA_DEPOSIT.send.into()),
        ("galeed_ethbridge::table::OP_SEPOLIA_DEPOSIT.log", galeed_ethbridge::table::OP_SEPOLIA_DEPOSIT.log.into()),
        ("galeed_ethbridge::table::L2_BRIDGE", galeed_ethbridge::table::L2_BRIDGE.into()),
        ("galeed_ethbridge::table::BASE_DEPOSIT.send", galeed_ethbridge::table::BASE_DEPOSIT.send.into()),
        ("galeed_ethbridge::table::BASE_DEPOSIT.log", galeed_ethbridge::table::BASE_DEPOSIT.log.into()),
        ("galeed_ethbridge::table::ARB_DEPOSIT.send", galeed_ethbridge::table::ARB_DEPOSIT.send.into()),
        ("galeed_ethbridge::table::OP_WITHDRAW.passer", galeed_ethbridge::table::OP_WITHDRAW.passer.into()),
        ("galeed_ethbridge::table::OP_OLD_USDT", galeed_ethbridge::table::OP_OLD_USDT.into()),
        ("galeed_chain::deploy::ROWS[0].log_indexes[0]", galeed_chain::deploy::ROWS[0].log_indexes[0].into()),
        ("galeed_chain::deploy::ROWS[1].log_indexes[0]", galeed_chain::deploy::ROWS[1].log_indexes[0].into()),
        ("galeed_chain::deploy::ROWS[2].log_indexes[0]", galeed_chain::deploy::ROWS[2].log_indexes[0].into()),
        ("galeed_chain::deploy::ROWS[3].log_indexes[0]", galeed_chain::deploy::ROWS[3].log_indexes[0].into()),
        ("galeed_chain::known_index::ALSO[0].1[0]", galeed_chain::known_index::ALSO[0].1[0].into()),
        ("galeed_casepost::KEY_INFO", galeed_casepost::KEY_INFO.into()),
        ("galeed_casepost::PROTOCOL", galeed_casepost::PROTOCOL.into()),
        ("galeed_casepost::BINDING_HEAD", galeed_casepost::BINDING_HEAD.into()),
        ("galeed_casepost::KIND_LETTER", galeed_casepost::KIND_LETTER.to_string()),
        ("galeed_casepost::KIND_BINDING", galeed_casepost::KIND_BINDING.to_string()),
        ("galeed_casepost::KIND_WRAP", galeed_casepost::KIND_WRAP.to_string()),
        ("galeed_casepost::KIND_INBOX", galeed_casepost::KIND_INBOX.to_string()),
        ("galeed_casepost::KIND_FILES", galeed_casepost::KIND_FILES.to_string()),
        ("galeed_casepost::hidden::SIGN", galeed_casepost::hidden::SIGN.into()),
        ("galeed_casepost::hidden::PRINT", galeed_casepost::hidden::PRINT.into()),
        ("galeed_casepost::hidden::Of::Address", galeed_casepost::hidden::Of::Address.word().into()),
        ("galeed_casepost::hidden::Of::File", galeed_casepost::hidden::Of::File.word().into()),
        ("galeed_casepost::hidden::Of::Message", galeed_casepost::hidden::Of::Message.word().into()),
        ("galeed_casepost::table::DIRECTORY[0]", galeed_casepost::table::DIRECTORY[0].into()),
        ("galeed_casepost::table::DIRECTORY[1]", galeed_casepost::table::DIRECTORY[1].into()),
        ("galeed_casepost::table::DIRECTORY[2]", galeed_casepost::table::DIRECTORY[2].into()),
        ("galeed_casepost::table::DIRECTORY[3]", galeed_casepost::table::DIRECTORY[3].into()),
        ("galeed_casepost::table::FILES[0]", galeed_casepost::table::FILES[0].into()),
        ("galeed_casepost::table::FILES[1]", galeed_casepost::table::FILES[1].into()),
        ("app::casepost::DIR", app::casepost::DIR.into()),
        ("app::casepost::FIELDS", app::casepost::FIELDS.into()),
        ("app::casepost::SETTING", app::casepost::SETTING.into()),
        ("app::casepost::STATIONS_VAR", app::casepost::STATIONS_VAR.into()),
    ]
}

#[test]
fn the_register_is_the_codes_literals_both_ways() {
    let reg = galeed::literals::parse(galeed::literals::REGISTRY_TEXT).expect("the register reads");
    let places = places();
    for e in &reg.entries {
        assert!(reg.roles.contains(&e.role), "{}: role {} is not in the register's list", e.literal, e.role);
        assert!(e.note.as_deref().is_some_and(|n| !n.is_empty()) || e.at.as_ref().is_some_and(Option::is_some), "{}: says what it is", e.literal);
        let Some(Some(at)) = &e.at else { continue };
        let value = places.iter().find(|(p, _)| p == at).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("{at}: no such place in the code"));
        assert_eq!(e.literal, value, "{at}: the register and the code differ");
    }
    for (at, _) in &places {
        assert!(reg.entries.iter().any(|e| e.at.as_ref().and_then(|a| a.as_deref()) == Some(*at)), "{at}: a family literal with no entry");
    }
}

fn literals_within_register(reg: &Value) {
    let entries = reg.member("entries").and_then(|e| e.as_arr()).expect("entries").clone();
    let mut seen: Vec<(String, String)> = Vec::new();
    for e in &entries {
        let (role, literal) = (text(e, "role"), text(e, "literal"));
        assert!(!seen.contains(&(role.clone(), literal.clone())), "{literal:?} twice in role {role}");
        seen.push((role, literal));
    }
    let pairs: Vec<(String, Vec<String>)> = reg
        .member("pairs")
        .and_then(|p| p.as_arr())
        .expect("pairs")
        .iter()
        .map(|p| (text(p, "literal"), p.member("roles").and_then(|r| r.as_arr()).map(|r| r.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()))
        .collect();
    for (_, literal) in &seen {
        let mut in_roles: Vec<String> = seen.iter().filter(|(_, l)| l == literal).map(|(r, _)| r.clone()).collect();
        in_roles.sort();
        if in_roles.len() > 1 {
            let listed = pairs.iter().any(|(l, rs)| {
                let mut rs = rs.clone();
                rs.sort();
                l == literal && rs == in_roles
            });
            assert!(listed, "{literal:?} is in {in_roles:?} without a listed pair");
        }
    }
    for (literal, rs) in &pairs {
        assert!(rs.len() == 2 && rs.iter().all(|r| seen.contains(&(r.clone(), literal.clone()))), "the pair {literal:?} is a literal in exactly those two roles");
    }
}

fn refused(register: &[u8]) -> Option<String> {
    let reg = galeed::json::parse(register).expect("a small register reads");
    let r = std::panic::catch_unwind(|| literals_within_register(&reg));
    r.err().map(|p| p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
}

#[test]
fn a_register_with_a_literal_twice_in_one_role_is_refused() {
    let dup = br#"{"entries":[{"role":"magic","literal":"ZK1"},{"role":"magic","literal":"ZK1"}],"pairs":[]}"#;
    let said = refused(dup).expect("refused");
    assert!(said.contains("twice in role magic"), "{said}");
    let apart = br#"{"entries":[{"role":"magic","literal":"ZK1"},{"role":"magic","literal":"ZK2"}],"pairs":[]}"#;
    assert_eq!(refused(apart), None, "two literals in one role pass");
}

#[test]
fn a_register_with_a_cross_role_literal_and_no_pair_is_refused() {
    let unpaired = br#"{"entries":[{"role":"magic","literal":"ZK1"},{"role":"form","literal":"ZK1"}],"pairs":[]}"#;
    let said = refused(unpaired).expect("refused");
    assert!(said.contains("without a listed pair"), "{said}");
    let paired = br#"{"entries":[{"role":"magic","literal":"ZK1"},{"role":"form","literal":"ZK1"}],"pairs":[{"literal":"ZK1","roles":["form","magic"]}]}"#;
    assert_eq!(refused(paired), None, "listed as a pair, it passes");
}

#[test]
fn the_flow_scan_span_is_the_registered_one() {
    assert_eq!(galeed::literals::datum("flowScanSecs"), Some(galeed_ethbridge::table::FLOW_SCAN_SECS));
}

#[test]
fn the_send_gas_limit_is_the_registered_one() {
    assert_eq!(galeed::literals::datum("sendGasLimit"), Some(galeed_chain::send::GAS_LIMIT));
    assert_eq!(galeed_chain::send::GAS_LIMIT, 1 << 24);
}

#[test]
fn the_installers_names_are_this_products_and_its_definition_names_none() {
    let reg = galeed::literals::parse(galeed::literals::REGISTRY_TEXT).expect("the register reads");
    let literals: Vec<String> = reg.entries.iter().map(|e| e.literal.clone()).collect();
    for field in ["product", "folder", "menu", "registry", "upgrade", "menu_id", "desktop_id", "machine_path_id", "user_path_id"] {
        let v = written(PACK_OWN, field);
        assert!(literals.contains(&v), "{field} {v:?}: each name the installer gives this product is in the register");
    }
    let platform = "crates/galeed-os/src/own.rs";
    assert_eq!(written(platform, "INSTALL_RECORD"), written(PACK_OWN, "registry"), "the switch and the update check read the key the installer writes");
    assert_eq!(written(platform, "RECORD_VALUE"), written("crates/galeed-pack/src/windows.rs", "RECORD_VALUE"), "and the value under it");
    let definition = source_of("packaging/windows/installer.wxs");
    let mut bare = String::new();
    let mut rest = definition.as_str();
    while let Some(at) = rest.find("$(var.") {
        bare.push_str(&rest[..at]);
        rest = rest[at..].find(')').map(|e| &rest[at + e + 1..]).unwrap_or("");
    }
    bare.push_str(rest);
    let lower = bare.to_lowercase();
    for v in ["product", "publisher", "folder", "registry", "upgrade", "menu_id", "desktop_id", "machine_path_id", "user_path_id", "url", "window_exe", "cli_exe"] {
        let named = written(PACK_OWN, v).to_lowercase();
        assert!(!lower.contains(&named), "the definition spells {v} {named:?}: every value is handed in");
    }
    let guid = bare.split(|c: char| !(c.is_ascii_hexdigit() || c == '-')).any(|w| {
        let parts: Vec<usize> = w.split('-').map(str::len).collect();
        parts == [8, 4, 4, 4, 12]
    });
    assert!(!guid, "no identity is written in the definition");
    assert!(!definition.contains("<!--"), "the definition carries no comments");
}
