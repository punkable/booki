/* What Settings shows for the automatic profile rules. Deciding and switching
   is done in Rust (src-tauri/src/auto_profile.rs). */

export const DEFAULT_RULES = Object.freeze({
  enabled: false,
  monitorProfile: "",
  scheduleProfile: "",
  scheduleFrom: "09:00",
  scheduleTo: "18:00",
  scheduleDays: [1, 2, 3, 4, 5],
  otherProfile: "",
});

/** Rules with defaults filled in. Configs saved by Rust carry empty strings
 * and no days until a schedule is chosen, which used to blank the 09:00–18:00,
 * Monday–Friday defaults and make the schedule never match. */
export function withRuleDefaults(rules) {
  const r = { ...DEFAULT_RULES, ...(rules || {}) };
  if (!r.scheduleFrom) r.scheduleFrom = DEFAULT_RULES.scheduleFrom;
  if (!r.scheduleTo) r.scheduleTo = DEFAULT_RULES.scheduleTo;
  // Days stay empty only when the user cleared them for a chosen schedule.
  if (!r.scheduleProfile && !r.scheduleDays?.length) r.scheduleDays = [...DEFAULT_RULES.scheduleDays];
  return r;
}
