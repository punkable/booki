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
import { isotype } from "../../brand-mark.js";
import { CollapsibleSection, Icon, InfoBar, PageHeader, Row, Select, SettingsSection, Toggle } from "../ui.jsx";
import { TERMS_URL } from "./plugins.jsx";

const CONSOLE = "https://opencode.ai/console";
const ABOUT = "https://opencode.ai/docs/go/";
/** What can be asked, each with a small picture of what it does to a dock. */
const IDEAS = [["assist.ideaTidy", "tidy"], ["assist.ideaUsed", "used"], ["assist.ideaGroups", "groups"], ["assist.ideaSmall", "small"]];
/** How OpenCode writes its keys. Rust holds to it too: nothing else is sent. */
const KEY = /^oc_\S{17,}$/;
const TROUBLE = ["shape", "key", "plan", "region", "limit", "offline", "answer", "text"];
const problem = (error) => { const word = String(error?.message ?? error); return t(`assist.err.${TROUBLE.includes(word) ? word : "offline"}`); };
const fill = (key, values) => Object.entries(values).reduce((text, [name, value]) => text.replace(`{${name}}`, () => value), t(key));

/** The conversation lasts while Settings is open, whatever page is in front.
 *  It is never written down. */
const kept = { session: "", said: [], draft: null, undo: null, wider: null };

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

function Idea({ picture, label, onClick, disabled }) {
  const Tag = onClick ? "button" : "span";
  return <Tag className="idea" data-idea={picture} {...(onClick ? { type: "button", onClick, disabled } : {})}>
    <span className="idea-art" aria-hidden="true"><span className="idea-dock">{picture === "groups"
      ? [0, 1].map((group) => <b key={group}><i /><i /><i /><i /></b>) : null}<i /><i /><i /><i /><i /></span></span>
    <span className="idea-name">{label}</span>
  </Tag>;
}

/** OpenCode's own mark, as its brand page draws it for light and dark. */
const OpenCodeMark = () => <svg className="opencode-mark" viewBox="0 0 240 300" aria-hidden="true">
  <path className="inner" d="M180 240H60V120H180V240Z" /><path d="M180 60H60V240H180V60ZM240 300H0V0H240V300Z" /></svg>;

/** Handing over a key deserves to be told what it is for, where it stays and
 *  how it ends, before asking for it. */
function Setup({ gone, onReady }) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const field = useRef(null);
  const typed = key.trim();
  const wrong = typed.length > 3 && !KEY.test(typed);
  const save = async (event) => {
    event.preventDefault();
    if (busy || !KEY.test(typed)) return;
    setBusy(true); setError("");
    try { const quota = await invoke("assistant_key", { key: typed }); setKey(""); onReady(quota); }
    catch (problemFound) { setError(problem(problemFound)); setBusy(false); }
  };
  return <section className="card connect" aria-labelledby="connect-title">
    <header className="connect-head">
      <span className="connect-marks" aria-hidden="true"><img src={isotype} alt="" />×<OpenCodeMark /></span>
      <h2 id="connect-title">{t("assist.setup")}</h2>
      <p>{t("assist.setupHint")} <button type="button" className="link" onClick={() => dockApi.launch(ABOUT)}>{t("assist.about")}<Icon name="external" /></button></p>
    </header>
    {gone && <InfoBar severity="success">{t("assist.disconnected")}</InfoBar>}
    <ol className="connect-steps">
      <li>
        <div><strong>{t("assist.step1")}</strong><p>{t("assist.step1Hint")}</p></div>
        {/* Back from the browser, the key can be pasted at once. */}
        <button type="button" className="button" onClick={() => { dockApi.launch(CONSOLE); field.current?.focus(); }}>{t("assist.getKey")}<Icon name="external" /></button>
      </li>
      <li>
        <form className="connect-key" onSubmit={save}>
          <strong id="connect-paste">{t("assist.step2")}</strong>
          <div>
            <input ref={field} className="text-field" type="password" autoComplete="off" spellCheck="false" value={key} placeholder="oc_sk_…" aria-label={t("assist.key")} aria-describedby="connect-note" aria-invalid={wrong || undefined}
              onChange={(event) => { setKey(event.target.value); setError(""); }} />
            <button type="submit" className="button button-accent" disabled={busy || !KEY.test(typed)}>{t(busy ? "assist.checking" : "assist.connect")}</button>
          </div>
          <p id="connect-note" role={wrong || error ? "alert" : undefined} data-wrong={wrong || error ? "" : undefined}>{wrong ? t("assist.err.shape") : error || t("assist.step2Hint")}</p>
        </form>
      </li>
    </ol>
    <ul className="connect-facts">{[["lock", "safeKept"], ["globe", "safeGoes"], ["undo", "safeEnds"]].map(([glyph, fact]) => <li key={fact}>
      <Icon name={glyph} /><strong>{t(`assist.${fact}`)}</strong><span>{t(`assist.${fact}Hint`)}</span></li>)}</ul>
  </section>;
}

/** What goes with a question, first in plain words and then exactly as it goes. */
const Sends = () => <CollapsibleSection lazy title={t("assist.sends")} hint={t("assist.sendsHint")}><SendsList /></CollapsibleSection>;
function SendsList() {
  const [sent, setSent] = useState(null);
  useEffect(() => { invoke("assistant_sends").then((value) => setSent(value || {})).catch(() => setSent({})); }, []);
  const names = (items) => (items || []).flatMap((item) => [item, ...(item.items || [])]).filter((item) => item.name && item.kind !== "widget").map((item) => item.name);
  const list = (items) => { const all = names(items); return all.length ? <span>{all.slice(0, 12).join(", ")}{all.length > 12 ? ` ${t("assist.sendsRest").replace("{n}", all.length - 12)}` : ""}</span> : null; };
  return <>
    <ul className="assist-goes">
      <li><Icon name="check" /><div><strong>{t("assist.sendsAsk")}</strong></div></li>
      <li><Icon name="check" /><div><strong>{t("assist.sendsDock")}</strong>{list(sent?.dock)}</div></li>
      <li><Icon name="check" /><div><strong>{t("assist.sendsApps")}</strong>{list(sent?.available)}{sent?.otherApps > 0 && <span>{t("assist.sendsMore").replace("{n}", sent.otherApps)}</span>}</div></li>
      <li><Icon name="check" /><div><strong>{t("assist.sendsLook")}</strong></div></li>
      <li data-never><Icon name="x" /><div><strong>{t("assist.sendsNever")}</strong></div></li>
    </ul>
    <p className="assist-fine">{t("assist.privacy")} <button type="button" className="link" onClick={() => dockApi.launch(TERMS_URL)}>{t("plugins.termsLink")}<Icon name="external" /></button></p>
    <details className="assist-exact"><summary>{t("assist.sendsRaw")}<Icon name="chevron-down" /></summary>
      <pre className="assist-sends selectable" tabIndex="0" aria-label={t("assist.sendsRaw")}>{sent ? JSON.stringify(sent, null, 2) : "…"}</pre></details>
  </>;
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
  const [wider, setWider] = useState(kept.wider); // { text, count }: a request that needs the names of all the apps
  const [gone, setGone] = useState(false);
  kept.session ||= crypto.randomUUID().replaceAll("-", "");
  Object.assign(kept, { said, draft, undo, wider });
  const turn = useRef(0);
  const latest = useRef(cfg);
  latest.current = cfg;
  useEffect(() => { invoke("assistant_status").then((status) => setReady(!!status?.hasKey)).catch(() => setReady(false)); return () => { turn.current = -1; }; }, []);
  useEffect(() => {
    if (!ready) return;
    invoke("assistant_quota").then((windows) => setQuota(windows || [])).catch((found) => setError(problem(found)));
    invoke("assistant_models").then((list) => setModels(list || [])).catch(() => {});
  }, [ready]);

  const ask = async (request, wide = false) => {
    const question = request.trim();
    if (!question || busy) return;
    const mine = ++turn.current;
    // The same request again, now with the names it lacked.
    const before = wide ? said.slice(0, -2) : said;
    setBusy(true); setError(""); setUndo(null); setText(""); setWider(null);
    setSaid([...before, { mine: false, text: question }]);
    try {
      const answer = await invoke("assistant_ask", { question: { session: kept.session, text: question, before, draft: draft?.pinned || null, language: curLang(), wide } });
      if (mine !== turn.current) return;
      setWider(answer.needApps ? { text: question, count: answer.needApps } : null);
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
    turn.current++; kept.session = ""; setReady(false); setGone(true); setSaid([]); setDraft(null); setQuota([]); setUndo(null); setWider(null); setError(""); setBusy(false);
  };

  const header = <PageHeader title={t("assist.title")} glyph="sparkles">{t("assist.hint")}</PageHeader>;
  if (ready === null) return header;
  if (!ready) return <>
    {header}
    <SettingsSection icon="sparkles" title={t("assist.can")} hint={t("assist.calm")}>
      <div className="ideas">{IDEAS.map(([key, picture]) => <Idea key={key} picture={picture} label={t(key)} />)}</div>
    </SettingsSection>
    <Setup gone={gone} onReady={(windows) => { setQuota(windows || []); setGone(false); setReady(true); }} />
    <Sends />
  </>;
  // Only while nothing else has changed the dock since.
  const undoable = undo && pinsKey(cfg.pinned) === undo.pins;
  const next = draft && { ...cfg, ...draft.settings, pinned: draft.pinned || cfg.pinned };
  return <>
    {header}
    <section className="card assist" aria-label={t("assist.title")}>
      {said.length > 0 && <ol className="assist-said" aria-live="polite">{said.map((line, index) => <li key={index} data-mine={line.mine || undefined}>{line.text}</li>)}</ol>}
      {busy && <p className="assist-busy" role="status"><span className="settings-spinner" aria-hidden="true" />{t("assist.thinking")}<button type="button" className="button button-small" onClick={cancel}>{t("clip.cancel")}</button></p>}
      {error && <InfoBar severity="error">{error}</InfoBar>}
      {wider && <InfoBar severity="info" title={t("assist.wider")} action={<>
        <button type="button" className="button" onClick={() => ask(wider.text, true)}>{t("assist.widerYes")}</button>
        <button type="button" className="button" onClick={() => setWider(null)}>{t("assist.widerNo")}</button></>}>{fill("assist.widerHint", { n: wider.count })}</InfoBar>}
      {undoable && <InfoBar severity="success" action={<button type="button" className="button" onClick={() => { set(undo.before, { flush: true }); setUndo(null); }}><Icon name="undo" />{t("act.undo")}</button>}>{t("assist.done")}</InfoBar>}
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
      {!said.length && <div className="ideas">{IDEAS.map(([key, picture]) => <Idea key={key} picture={picture} label={t(key)} disabled={busy} onClick={() => ask(t(key))} />)}</div>}
    </section>
    <SettingsSection icon="shield" title={t("assist.plan")}>
      <div className="ui-row assist-linked"><OpenCodeMark /><div className="ui-row-text"><span className="ui-row-label">{t("assist.connected")}</span><span className="ui-row-hint">{t("assist.keyHint")}</span></div>
        <button type="button" className="button" onClick={forget}>{t("assist.disconnect")}</button></div>
      {quota.length > 0 && <Quota windows={quota} />}
      <Models cfg={cfg} set={set} models={models} />
    </SettingsSection>
    <Sends />
  </>;
}
