/* Profile and backup UI; snapshot operations share the root save barrier. */
import React, { useEffect, useRef, useState } from "react";
import { dock as dockApi, pickSavePath, pickJsonFile, pickFolder } from "../api.js";
import { Menu } from "./menu.jsx";
import { DockPreview } from "./dock-preview.jsx";
import { SnapshotReview } from "./snapshot-review.jsx";
import { t } from "../i18n.js";
import { countContent } from "../dock/layout-model.js";
import { AutoProfiles } from "./auto-profiles.jsx";
import { Button, CollapsibleSection, Icon, InfoBar, PageHeader, Row, SettingsSection } from "./ui.jsx";

const IDEAS = ["work", "play", "night"];

/** A name to write, in place. */
function NameForm({ start = "", label, submit, ideas, busy, onDone, onCancel }) {
  const [name, setName] = useState(start);
  const send = (value) => { if (value.trim() && !busy) onDone(value.trim()); };
  return <form className="profile-name-form" onSubmit={(event) => { event.preventDefault(); send(name); }} onKeyDown={(event) => { if (event.key === "Escape" && onCancel) { event.stopPropagation(); onCancel(); } }}>
    <input className="text-field" autoFocus={!!onCancel} aria-label={label} placeholder={t("prof.name")} value={name} maxLength={40} onFocus={(event) => event.target.select()} onChange={(event) => setName(event.target.value)} />
    <button type="submit" className="button button-accent" disabled={busy || !name.trim()}>{submit}</button>
    {onCancel && <button type="button" className="button button-subtle" onClick={onCancel}>{t("trash.cancel")}</button>}
    {ideas?.length > 0 && <div className="chips">{ideas.map((idea) => <button key={idea} type="button" className="chip" disabled={busy} onClick={() => send(idea)}>{idea}</button>)}</div>}
  </form>;
}

/** One dock, as it looks, with what can be done with it. */
function ProfileCard({ name, cfg, state, note, children, actions }) {
  const counts = cfg ? countContent(cfg.pinned) : null;
  return <article className="card profile-card" data-active={state === "active" || undefined} aria-label={name}>
    <div className="profile-scene" aria-hidden="true">{cfg && <DockPreview cfg={cfg} />}</div>
    <div className="profile-card-body">
      <div className="profile-card-text">
        <h3>{name}{state === "active" && <span className="plugin-badge"><Icon name="check" />{t("prof.inUse")}</span>}</h3>
        <p>{note || (counts && `${counts.apps} ${t("overhaul.apps")} · ${counts.widgets} ${t("tab.widgets")} · ${t(`edge.${cfg.edge || "bottom"}`)}`)}</p>
      </div>
      <div className="profile-card-actions">{actions}</div>
    </div>
    {children}
  </article>;
}

// Saved profiles include general preferences. The one in use keeps every
// change, so going to another one loses nothing; a dock that is in no profile
// is compared first.
function ProfilesCard({ cfg, onApply, beforeSnapshot }) {
  const [busy, setBusy] = useState(false), [error, setError] = useState("");
  const [profiles, setProfiles] = useState(null), [deleted, setDeleted] = useState([]);
  const [previews, setPreviews] = useState({});
  const [review, setReview] = useState(null);
  const [editing, setEditing] = useState(null); // { name, how: "rename" | "copy" }
  const alive = useRef(false), refreshId = useRef(0), actionBusy = useRef(false);
  const refresh = async () => {
    const id = ++refreshId.current;
    const live = () => alive.current && id === refreshId.current;
    const [list, archive] = await Promise.all([dockApi.profileList(), dockApi.profileDeleted()]);
    if (live()) { setProfiles(list || []); setDeleted(archive || []); }
    // Automatic profiles lists the same names in its menus.
    window.dispatchEvent(new Event("booki:profiles-changed"));
    await Promise.all((list || []).map(async (name) => {
      const preview = await dockApi.profilePreview(name).catch(() => null);
      if (live()) setPreviews((all) => ({ ...all, [name]: preview }));
    }));
  };
  const action = async (fn) => {
    if (actionBusy.current) return; actionBusy.current = true; setBusy(true); setError("");
    try { await fn(); } catch (e) {
      if (alive.current) setError(t(String(e).includes("BOOKI_PROFILE_EXISTS") ? "integral.profileExists" : String(e).includes("BOOKI_PROFILE_NAME_INVALID") ? "integral.profileNameInvalid" : "overhaul.failed"));
      // A failed multi-document operation can leave a complete recovery copy.
      // Reflect the actual files while retaining the error and the entered name.
      await refresh().catch(() => {});
    }
    finally { actionBusy.current = false; if (alive.current) setBusy(false); }
  };
  useEffect(() => {
    alive.current = true; refresh().catch(() => { if (alive.current) setError(t("overhaul.failed")); });
    // Bumping the live id on unmount drops a refresh still in flight.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    return () => { alive.current = false; refreshId.current++; };
  }, []);
  const names = profiles || [];
  const active = names.includes(cfg?.lastProfile) ? cfg.lastProfile : "";
  const create = (name) => action(async () => {
    await beforeSnapshot();
    // The new one is the one in use from now on: the dock there was before
    // is kept too, as a profile of its own.
    if (!active) {
      const main = t("prof.main");
      if (main.toLowerCase() !== name.toLowerCase() && !names.some((other) => other.toLowerCase() === main.toLowerCase())) await dockApi.profileSave(main, false);
    }
    await dockApi.profileSave(name, false);
    await refresh();
  });
  const use = (name) => {
    const preview = previews[name];
    if (!preview) return;
    if (active && !preview.recovered) action(async () => { await onApply(name, preview.config); await refresh(); });
    else setReview({ ...preview, name });
  };
  const rename = (name, target) => action(async () => {
    if (editing.how === "copy") await dockApi.profileDuplicate(name, target); else await dockApi.profileRename(name, target);
    setEditing(null); await refresh();
  });
  const menu = (name) => [
    { icon: "pencil", label: t("integral.renameProfile"), run: () => setEditing({ name, how: "rename" }) },
    { icon: "copy", label: t("integral.duplicateProfile"), run: () => setEditing({ name, how: "copy" }) },
    null,
    { icon: "trash", label: t("apps.remove"), danger: true, run: () => action(async () => { await dockApi.profileDelete(name); await refresh(); }) },
  ];
  const ideas = IDEAS.map((idea) => t(`prof.idea.${idea}`)).filter((idea) => !names.some((name) => name.toLowerCase() === idea.toLowerCase()));
  return <section className="profiles-section" aria-label={t("prof.title")}>
    {review && <SnapshotReview current={cfg} snapshot={review.config} onClose={() => setReview(null)} onConfirm={async () => { await onApply(review.name, review.config); await refresh(); }} />}
    {error && <InfoBar severity="error" className="profile-error" action={<button className="button" disabled={busy} onClick={() => action(refresh)}>{t("apps.refresh")}</button>}>{error}</InfoBar>}
    <div className="profile-cards">
      {profiles && !active && <ProfileCard name={t("prof.now")} cfg={cfg} note={t("prof.unsaved")} />}
      {names.map((name) => { const preview = previews[name], on = name === active; return <ProfileCard key={name} name={name} cfg={on ? cfg : preview?.config} state={on ? "active" : ""} note={preview?.recovered ? t("integral.profileRecovered") : on ? t("prof.autoSave") : ""}
        actions={<>
          {!on && <button type="button" className="button button-accent" disabled={busy || !preview} aria-label={`${t("prof.use")}: ${name}`} onClick={() => use(name)}>{t("prof.use")}</button>}
          <Menu label={`${t("library.more")}: ${name}`} icon="more" iconOnly items={menu(name)} />
        </>}>
        {editing?.name === name && <NameForm key={editing.how} start={editing.how === "rename" ? name : ""} label={t(editing.how === "rename" ? "integral.renameProfile" : "integral.duplicateProfile")} submit={t(editing.how === "rename" ? "integral.renameProfile" : "integral.duplicateProfile")} busy={busy} onDone={(target) => rename(name, target)} onCancel={() => setEditing(null)} />}
      </ProfileCard>; })}
      {profiles && <article className="card profile-card profile-new" aria-label={t("prof.new")}>
        <h3><Icon name="plus" />{t("prof.new")}</h3>
        <p>{t("prof.newHint")}</p>
        <NameForm key={names.length} label={t("prof.name")} submit={t("prof.save")} ideas={ideas} busy={busy} onDone={create} />
      </article>}
    </div>
    {deleted.length > 0 && <CollapsibleSection title={t("integral.deletedProfiles")} icon="copy" count={deleted.length}>
      {deleted.map(entry => <div className="prof-row" key={entry.token}><span className="prof-name">{entry.name}</span><button className="button" disabled={busy} onClick={() => action(async () => { await dockApi.profileRestore(entry.token); await refresh(); })}>{t("integral.restoreProfile")}</button></div>)}
    </CollapsibleSection>}
  </section>;
}

/** A dock for each moment: the profiles, when they change by themselves and
 *  the copies of the settings. */
export function ProfilesPage({ cfg, set, store }) {
  const { applyProfile: onApply, prepareConfigOperation: beforeSnapshot, importProfile: onImport } = store;
  const [backupMsg, setBackupMsg] = useState("");
  const [review, setReview] = useState(null);
  const flashTimer = useRef(null);
  useEffect(() => () => clearTimeout(flashTimer.current), []);
  const flash = (msg) => {
    setBackupMsg(msg);
    clearTimeout(flashTimer.current);
    flashTimer.current = setTimeout(() => setBackupMsg(""), 3200);
  };
  return (
    <>
      {review && <SnapshotReview current={cfg} snapshot={review.snapshot} onClose={() => setReview(null)} onConfirm={async () => { await onImport(review.path,review.snapshot);flash(t("ap.backupImported")); }} />}
      <PageHeader glyph="copy" title={t("tab.profiles")}>{t("prof.pageHint")}</PageHeader>
      <ProfilesCard cfg={cfg} onApply={onApply} beforeSnapshot={beforeSnapshot} />
      <AutoProfiles cfg={cfg} set={set} />
      <SettingsSection icon="cloud" title={t("prof.copies")}>
      <AutoBackup folder={cfg.backupFolder || ""} set={set} flash={flash} onRestore={async () => {
        try {
          const p = await dockApi.backupFile(cfg.backupFolder);
          if (!p) { flash(t("backup.none")); return; }
          const snapshot = await dockApi.previewImport(p);
          if (!snapshot || !Array.isArray(snapshot.pinned)) throw new Error("Invalid backup");
          setReview({ path: p, snapshot });
        } catch (_) {
          flash(t("ap.backupError"));
        }
      }} />
      <Row label={t("ap.backup")} hint={<span role="status">{backupMsg || t("design.backupHint")}</span>}>
          <Button
            onClick={async () => {
              try {
                const p = await pickSavePath("booki-config.json");
                if (!p) return;
                await beforeSnapshot();
                await dockApi.exportConfig(p);
                flash(t("ap.backupExported"));
              } catch (_) {
                flash(t("ap.backupError"));
              }
            }}
          >
            {t("ap.export")}
          </Button>
          <Button
            onClick={async () => {
              try {
                const p = await pickJsonFile();
                if (!p) return;
                const snapshot = await dockApi.previewImport(p);
                if (!snapshot || !Array.isArray(snapshot.pinned)) throw new Error('Invalid import');
                setReview({ path:p,snapshot });
              } catch (_) {
                flash(t("ap.backupError"));
              }
            }}
          >
            {t("ap.import")}
          </Button>

      </Row>
      </SettingsSection>
    </>
  );
}


// A folder synced by OneDrive, Google Drive or similar gets a copy of the
// settings after every change; Restore reviews that copy before applying it.
function AutoBackup({ folder, set, flash, onRestore }) {
  return (
    <Row label={t("backup.auto")} hint={folder ? t("backup.on").replace("{folder}", () => folder) : t("backup.hint")}>
      <Button onClick={async () => { const p = await pickFolder(); if (p) { set({ backupFolder: p }); flash(t("backup.saved")); } }}>{folder ? t("backup.change") : t("backup.choose")}</Button>
      {folder && <Button onClick={onRestore}>{t("backup.restore")}</Button>}
      {folder && <Button onClick={() => set({ backupFolder: "" })}>{t("backup.off")}</Button>}
    </Row>
  );
}
