/* Assistant: ask for something in your own words and see it before it happens.
   The answer comes from the person's own OpenCode Go plan (assistant/ in Rust,
   which also keeps the key: this page can only hand one over). */
import React, { useEffect, useRef, useState } from "react";
import { dock as dockApi, invoke } from "../../api.js";
import { curLang, t } from "../../i18n.js";
import { pinsKey } from "../../pins.js";
import { pinLabel } from "../pin-names.js";
import { pinChanges } from "../assistant-changes.js";
import { DockPreview } from "../dock-preview.jsx";
import { CollapsibleSection, Icon, InfoBar, PageHeader, Row, Select, SettingsSection, Toggle } from "../ui.jsx";
import { TERMS_URL } from "./plugins.jsx";

const CONSOLE = "https://opencode.ai/console";
const IDEAS = ["assist.ideaTidy", "assist.ideaUsed", "assist.ideaGroups", "assist.ideaSmall"];
const TROUBLE = ["key", "plan", "region", "limit", "offline", "answer", "text"];
const problem = (error) => { const word = String(error?.message ?? error); return t(`assist.err.${TROUBLE.includes(word) ? word : "offline"}`); };
const fill = (key, values) => Object.entries(values).reduce((text, [name, value]) => text.replace(`{${name}}`, () => value), t(key));

/** The conversation lasts while Settings is open, whatever page is in front.
 *  It is never written down. */
const kept = { session: "", said: [], draft: null, undo: null };

const SETTINGS = {
  theme: ["ap.theme", (v) => t(`theme.${v}`)], edge: ["be.position", (v) => t(`edge.${v}`)],
  autoHideMode: ["beh.hide", (v) => t({ off: "beh.never", smart: "beh.covered", edge: "beh.idle" }[v])],
  iconSize: ["ap.iconSize", (v) => `${v} px`], spacing: ["ap.spacing", (v) => `${v} px`], cornerRadius: ["ap.radius", (v) => `${v} px`],
  magnification: ["be.magnify"], showLabels: ["be.showLabels"], showIndicators: ["be.showIndicators"],
};
const GLYPHS = { add: "plus", remove: "trash", group: "folder", out: "external", rename: "pencil", order: "grid" };

function Changes({ before, after, settings }) {
  const names = (pins) => pins.map(pinLabel).join(", ");
  return <ul className="assist-changes">
    {pinChanges(before, after).map((change, index) => <li key={index} data-kind={change.kind}><Icon name={GLYPHS[change.kind]} />
      <span>{fill(`assist.do.${change.kind}`, { names: names(change.pins), to: change.to ? pinLabel(change.to) : "" })}</span></li>)}
    {Object.entries(settings).filter(([key]) => SETTINGS[key]).map(([key, value]) => <li key={key}><Icon name="sliders" />
      <span>{t(SETTINGS[key][0])}: {SETTINGS[key][1] ? SETTINGS[key][1](value) : t(value ? "integral.enabled" : "integral.disabled")}</span></li>)}
  </ul>;
}

function Quota({ windows }) {
  const name = { "5h": t("assist.quota5h"), week: t("assist.quotaWeek"), month: t("assist.quotaMonth") };
  const when = (seconds) => (seconds > 0 ? fill("w.aiResets", { time: new Date(seconds * 1000).toLocaleString(curLang(), { weekday: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) }) : "");
  return <div className="assist-quota">{windows.map(({ label, percent, resets_at }) => <div key={label}>
    <span><strong>{name[label] || label}</strong><span>{Math.round(percent)} %</span></span>
    <progress max="100" value={percent} aria-label={name[label] || label} data-full={percent >= 90 || undefined} />
    <small>{when(resets_at)}</small>
  </div>)}</div>;
}

function Setup({ onReady }) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const save = async (event) => {
    event.preventDefault();
    setBusy(true); setError("");
    try { const quota = await invoke("assistant_key", { key }); setKey(""); onReady(quota); }
    catch (problemFound) { setError(problem(problemFound)); setBusy(false); }
  };
  return <SettingsSection icon="sparkles" title={t("assist.setup")} hint={t("assist.privacy")}>
    <form className="assist-setup" onSubmit={save}>
      <p>{t("assist.setupHint")}</p>
      {error && <InfoBar severity="error">{error}</InfoBar>}
      <div>
        <input className="text-field" type="password" autoComplete="off" spellCheck="false" value={key} placeholder={t("assist.key")} aria-label={t("assist.key")} onChange={(event) => setKey(event.target.value)} />
        <button type="submit" className="button button-accent" disabled={busy || !key.trim()}>{t(busy ? "assist.checking" : "assist.connect")}</button>
      </div>
      <p><button type="button" className="link" onClick={() => dockApi.launch(CONSOLE)}>{t("assist.getKey")}<Icon name="external" /></button>
        <button type="button" className="link" onClick={() => dockApi.launch(TERMS_URL)}>{t("plugins.termsLink")}<Icon name="external" /></button></p>
    </form>
  </SettingsSection>;
}

/** Exactly what goes with a question, as it goes. */
function Sends() {
  const [sent, setSent] = useState("");
  useEffect(() => { invoke("assistant_sends").then((value) => setSent(JSON.stringify(value, null, 2))).catch(() => {}); }, []);
  return <CollapsibleSection title={t("assist.sends")} hint={t("assist.sendsHint")}><pre className="assist-sends selectable" tabIndex="0" aria-label={t("assist.sends")}>{sent || "…"}</pre></CollapsibleSection>;
}

/** Which model answers. Those processed far away need a yes of their own. */
function Models({ cfg, set, models }) {
  const [asking, setAsking] = useState(false);
  const far = cfg.assistantGlobal === true;
  const offered = models.filter((model) => far || !model.global);
  const allow = (on) => {
    if (on) return setAsking(true);
    setAsking(false);
    const lost = models.find((model) => model.id === cfg.assistantModel)?.global;
    return set({ assistantGlobal: false, ...(lost ? { assistantModel: "" } : {}) });
  };
  const auto = offered.find((model) => !model.global);
  return <>
    {auto && <Row label={t("assist.model")} hint={t("assist.modelHint")}>
      <Select label={t("assist.model")} value={offered.some((model) => model.id === cfg.assistantModel) ? cfg.assistantModel : ""} onChange={(assistantModel) => set({ assistantModel })}
        options={[{ value: "", label: `${t("assist.modelAuto")} · ${auto.name}` }, ...offered.map((model) => ({ value: model.id, label: model.global ? `${model.name} · ${t("assist.far")}` : model.name }))]} />
    </Row>}
    <Toggle label={t("assist.global")} hint={t("assist.globalHint")} checked={far} onChange={allow} />
    {asking && <InfoBar severity="warning" title={t("assist.globalAsk")} action={<>
      <button type="button" className="button" onClick={() => { setAsking(false); set({ assistantGlobal: true }); }}>{t("assist.globalYes")}</button>
      <button type="button" className="button" onClick={() => setAsking(false)}>{t("clip.cancel")}</button></>}>{t("assist.globalWarn")}</InfoBar>}
  </>;
}

export function AssistantPage({ cfg, set }) {
  const [ready, setReady] = useState(null);
  const [quota, setQuota] = useState([]);
  const [models, setModels] = useState([]);
  const [text, setText] = useState("");
  const [said, setSaid] = useState(kept.said); // [{ mine, text }]
  const [draft, setDraft] = useState(kept.draft); // { pinned, settings }
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [undo, setUndo] = useState(kept.undo); // { before, pins }: what there was, and the pins it left
  kept.session ||= crypto.randomUUID().replaceAll("-", "");
  Object.assign(kept, { said, draft, undo });
  const turn = useRef(0);
  const latest = useRef(cfg);
  latest.current = cfg;
  useEffect(() => { invoke("assistant_status").then((status) => setReady(!!status?.hasKey)).catch(() => setReady(false)); return () => { turn.current = -1; }; }, []);
  useEffect(() => {
    if (!ready) return;
    invoke("assistant_quota").then((windows) => setQuota(windows || [])).catch((found) => setError(problem(found)));
    invoke("assistant_models").then((list) => setModels(list || [])).catch(() => {});
  }, [ready]);

  const ask = async (request) => {
    const question = request.trim();
    if (!question || busy) return;
    const mine = ++turn.current;
    setBusy(true); setError(""); setUndo(null); setText("");
    setSaid((before) => [...before, { mine: false, text: question }]);
    try {
      const answer = await invoke("assistant_ask", { question: { session: kept.session, text: question, before: said, draft: draft?.pinned || null, language: curLang() } });
      if (mine !== turn.current) return;
      setSaid((before) => [...before, { mine: true, text: answer.say }]);
      const next = { pinned: answer.pinned || draft?.pinned || null, settings: { ...draft?.settings, ...answer.settings } };
      setDraft(next.pinned || Object.keys(next.settings).length ? next : null);
      invoke("assistant_quota").then((windows) => setQuota(windows || [])).catch(() => {});
    } catch (found) {
      if (mine !== turn.current) return;
      // The question goes back to where it can be sent again.
      setSaid((before) => before.slice(0, -1)); setText(question); setError(problem(found));
    } finally { if (mine === turn.current) setBusy(false); }
  };
  const cancel = () => { turn.current++; setBusy(false); setText(said.at(-1)?.text || ""); setSaid((before) => before.slice(0, -1)); };
  const accept = () => {
    const patch = { ...draft.settings, ...(draft.pinned ? { pinned: draft.pinned } : {}) };
    setUndo({ before: Object.fromEntries(Object.keys(patch).map((key) => [key, latest.current[key]])), pins: pinsKey(draft.pinned || latest.current.pinned) });
    set(patch, { flush: true });
    setDraft(null);
  };
  const forget = async () => {
    await invoke("assistant_key", { key: "" }).catch(() => {});
    turn.current++; kept.session = ""; setReady(false); setSaid([]); setDraft(null); setQuota([]); setUndo(null); setError(""); setBusy(false);
  };

  const header = <PageHeader title={t("assist.title")} glyph="sparkles">{t("assist.hint")}</PageHeader>;
  if (ready === null) return header;
  if (!ready) return <>{header}<Setup onReady={(windows) => { setQuota(windows || []); setReady(true); }} /></>;
  // Only while nothing else has changed the dock since.
  const undoable = undo && pinsKey(cfg.pinned) === undo.pins;
  const next = draft && { ...cfg, ...draft.settings, pinned: draft.pinned || cfg.pinned };
  return <>
    {header}
    <section className="card assist" aria-label={t("assist.title")}>
      {said.length > 0 && <ol className="assist-said" aria-live="polite">{said.map((line, index) => <li key={index} data-mine={line.mine || undefined}>{line.text}</li>)}</ol>}
      {busy && <p className="assist-busy" role="status"><span className="settings-spinner" aria-hidden="true" />{t("assist.thinking")}<button type="button" className="button button-small" onClick={cancel}>{t("clip.cancel")}</button></p>}
      {error && <InfoBar severity="error">{error}</InfoBar>}
      {undo && <InfoBar severity="success" action={undoable && <button type="button" className="button" onClick={() => { set(undo.before, { flush: true }); setUndo(null); }}><Icon name="undo" />{t("act.undo")}</button>}>{t("assist.done")}</InfoBar>}
      {next && <div className="assist-draft">
        <DockPreview cfg={next} large stage />
        <Changes before={cfg.pinned} after={next.pinned} settings={draft.settings} />
        <div className="assist-actions">
          <button type="button" className="button button-accent" disabled={busy} onClick={accept}><Icon name="check" />{t("assist.accept")}</button>
          <button type="button" className="button" disabled={busy} onClick={() => setDraft(null)}>{t("assist.discard")}</button>
        </div>
      </div>}
      <form className="assist-ask" onSubmit={(event) => { event.preventDefault(); void ask(text); }}>
        <textarea className="text-field" rows="2" maxLength="2000" value={text} aria-label={t("assist.ask")} placeholder={t(draft ? "assist.more" : "assist.placeholder")} onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => { if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) { event.preventDefault(); void ask(text); } }} />
        <button type="submit" className="button button-accent" disabled={busy || !text.trim()}>{t("assist.send")}</button>
      </form>
      {!said.length && <div className="chips">{IDEAS.map((key) => <button key={key} type="button" className="chip" disabled={busy} onClick={() => ask(t(key))}>{t(key)}</button>)}</div>}
    </section>
    {quota.length > 0 && <SettingsSection icon="clock" title={t("assist.quota")}><Quota windows={quota} /></SettingsSection>}
    <SettingsSection icon="shield" title={t("assist.plan")} hint={t("assist.privacy")}>
      <Models cfg={cfg} set={set} models={models} />
      <Row label={t("assist.key")} hint={t("assist.keyHint")}><button type="button" className="button" onClick={forget}>{t("assist.forget")}</button></Row>
    </SettingsSection>
    <Sends />
  </>;
}
