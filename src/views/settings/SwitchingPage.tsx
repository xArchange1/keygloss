import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import * as ipc from "../../lib/ipc";
import type { Hotkey, HotkeyTarget, Settings, Sound } from "../../lib/ipc";
import { PRESETS } from "../../lib/hotkeys";
import { useSettings, useUpdate } from "../../store";
import { HotkeyPicker } from "../../components/HotkeyPicker";
import { Button, Card, CheckPill, Hint, PageTitle, Row, SectionTitle, Select, SwitchRow } from "../../components/ui";

/** What Keygloss learned from typing, emptied; the user's own word lists stay. */
const NO_LEARNED_WORDS = {
  typoPersonalWords: {}, undoDeclinedWords: [], undoStrikeCount: {}, undoStrikeTime: {},
  switchDeclinedWords: [], switchStrikeCount: {}, switchStrikeTime: {},
} satisfies Partial<Settings>;

/** Toggle row for an optional hotkey (null = off) plus its picker row, grayed out while off. */
export function OptionalHotkey({ title, help, target, field }: {
  title: string; help: string; target: HotkeyTarget; field: "caseChangeHotkey" | "snippetPickHotkey";
}) {
  const { t } = useTranslation();
  const s = useSettings();
  const update = useUpdate();
  const value = s[field];
  return (
    <>
      <SwitchRow title={title} help={help} checked={!!value}
        onChange={(on) => update({ [field]: on ? PRESETS[target][0] : null } as Partial<Settings>)} />
      <Row title={t("common.shortcut")} disabled={!value}
        control={<div inert={!value}><HotkeyPicker target={target} value={value ?? PRESETS[target][0]} label={title}
          onChange={(h: Hotkey) => update({ [field]: h } as Partial<Settings>)} /></div>} />
    </>
  );
}

export function SwitchingPage() {
  const { t } = useTranslation();
  const s = useSettings();
  const update = useUpdate();
  const volId = useId();
  const [badFile, setBadFile] = useState(false);
  // The volume moved since its last preview: played once the pointer or key lets go.
  const volumeMoved = useRef(false);
  const previewVolume = () => {
    if (volumeMoved.current) preview(s.sound, s.soundVolume);
    volumeMoved.current = false;
  };
  const lang = ipc.pairLang(s);
  // German, French and Spanish have no language data: manual conversion only.
  const manual = lang !== "ru";
  const auto = s.autoEnabled && !manual;
  const learned = (Object.keys(NO_LEARNED_WORDS) as (keyof typeof NO_LEARNED_WORDS)[]).some((k) => Object.keys(s[k]).length > 0);
  const preview = (sound: Sound, volume: number) => ipc.previewSound(sound, volume).catch(console.error);
  // The backend selects and plays a picked file itself.
  const chooseFile = () => ipc.chooseSoundFile().then(() => setBadFile(false), () => setBadFile(true));
  const setSound = (sound: Sound) => {
    if (sound === "custom" && !s.soundFile) return chooseFile();
    update({ sound });
    preview(sound, s.soundVolume);
  };

  return (
    <>
      <PageTitle title={t("switch.title")} help={t("switch.sub")} />
      <Card>
        <Row title={t("switch.pair")} help={t("switch.pairSub")} control={
          <Select value={lang} label={t("switch.pair")} className="w-[200px]"
            onChange={(layoutPair) => update({ layoutPair })}
            options={[
              { value: "ru", label: t("switch.pairRu") },
              { value: "de", label: t("switch.pairDe") },
              { value: "fr", label: t("switch.pairFr") },
              { value: "es", label: t("switch.pairEs") },
            ]} />
        } />
        {!manual && (
          <>
            <SwitchRow title={t("switch.auto")} help={t("switch.autoSub")} checked={s.autoEnabled}
              onChange={(v) => update({ autoEnabled: v })} />
            <SwitchRow title={t("switch.live")} help={t("switch.liveSub")} disabled={!s.autoEnabled}
              checked={s.autoEnabled && s.liveFixEnabled} onChange={(v) => update({ liveFixEnabled: v })} />
          </>
        )}
        <SwitchRow title={t("switch.group")} disabled={auto}
          help={auto ? t("switch.groupAutoOff") : t("switch.groupSub")}
          checked={!auto && s.groupConvert} onChange={(v) => update({ groupConvert: v })} />
        {!manual && (
          <Row title={t("switch.minLetters")} help={t("switch.minLettersSub")} disabled={!s.autoEnabled} control={
            <Select value={String(s.autoMinLetters)} label={t("switch.minLetters")} className="w-[64px]"
              onChange={(v) => update({ autoMinLetters: Number(v) })}
              options={["1", "2", "3", "4", "5", "6"].map((n) => ({ value: n, label: n }))} />
          } />
        )}
        <SwitchRow title={t("switch.dev")} help={t("switch.devSub")} checked={s.developerMode}
          onChange={(v) => update({ developerMode: v })} />
        <Row title={t("switch.manual")} help={t("switch.manualSub")}
          control={<HotkeyPicker target="manual" value={s.hotkey} label={t("switch.manual")}
            onChange={(hotkey) => update({ hotkey })} />} />
        {!manual && (
          <>
            <SwitchRow title={t("switch.learn")} help={t("switch.learnSub")} checked={s.learnOnUndoEnabled}
              onChange={(v) => update({ learnOnUndoEnabled: v })} />
            <SwitchRow title={t("switch.learnSwitch")} help={t("switch.learnSwitchSub")} checked={s.learnOnSwitchEnabled}
              onChange={(v) => update({ learnOnSwitchEnabled: v })} />
          </>
        )}
        <Row title={t("switch.learned")} help={t("switch.learnedSub")}
          control={<Button disabled={!learned} onClick={() => update(NO_LEARNED_WORDS)}>{t("switch.learnedClear")}</Button>} />
      </Card>

      {!manual && (
        <>
          <SectionTitle>{t("switch.trig")}</SectionTitle>
          <Card>
            <Row title={t("switch.trigAfter")} control={
              <div className="flex gap-1.5">
                <CheckPill checked={s.triggerSpace} onChange={(v) => update({ triggerSpace: v })}>{t("keys.space")}</CheckPill>
                <CheckPill checked={s.triggerEnter} onChange={(v) => update({ triggerEnter: v })}>{t("keys.enter")}</CheckPill>
                <CheckPill checked={s.triggerTab} onChange={(v) => update({ triggerTab: v })}>{t("keys.tab")}</CheckPill>
              </div>
            } />
            <SwitchRow title={t("switch.arrows")} help={t("switch.arrowsSub")} checked={s.arrowsCancel}
              onChange={(v) => update({ arrowsCancel: v })} />
          </Card>
        </>
      )}

      <SectionTitle>{t("switch.fixSection")}</SectionTitle>
      <Card>
        {!manual && (
          <>
            <SwitchRow title={t("switch.typoFix")} help={t("switch.typoFixSub")} checked={s.typoFix}
              onChange={(v) => update({ typoFix: v })} />
            <SwitchRow title={t("switch.twoCaps")} help={t("switch.twoCapsSub")} checked={s.twoCapsFix}
              onChange={(v) => update({ twoCapsFix: v })} />
          </>
        )}
        <SwitchRow title={t("switch.chatter")} help={t("switch.chatterSub")} checked={s.dedupeChatter}
          onChange={(v) => update({ dedupeChatter: v })} />
        <OptionalHotkey title={t("switch.caseTitle")} help={t("switch.caseSub")} target="caseChange" field="caseChangeHotkey" />
      </Card>

      <SectionTitle>{t("switch.pasteSection")}</SectionTitle>
      <Card>
        <SwitchRow title={t("switch.plain")} help={t("switch.plainSub")} checked={s.plainPaste}
          onChange={(v) => update({ plainPaste: v })} />
        {s.plainPaste && (
          <Row title={t("common.shortcut")}
            control={<HotkeyPicker target="plainPaste" value={s.plainPasteHotkey} label={t("switch.plain")}
              onChange={(plainPasteHotkey) => update({ plainPasteHotkey })} />} />
        )}
      </Card>

      <SectionTitle>{t("switch.soundSection")}</SectionTitle>
      <Card>
        <Row title={t("switch.soundOn")} control={
          <Select<Sound> value={s.sound} label={t("switch.soundOn")} className="w-[170px]" onChange={setSound}
            options={[
              { value: "off", label: t("switch.soundOff") },
              { value: "beep", label: t("switch.soundBeep") },
              { value: "whoosh", label: t("switch.soundWhoosh") },
              { value: "custom", label: t("switch.soundCustom") },
            ]} />
        } />
        {s.sound === "custom" && (
          <Row title={s.soundFile || t("switch.soundNoFile")} help={t("switch.soundFileSub")}
            control={<Button onClick={chooseFile}>{t("switch.soundChoose")}</Button>} />
        )}
        <Row id={volId} title={t("switch.volume")} disabled={s.sound === "off"} control={
          <div className="flex items-center gap-3">
            <input type="range" min={0} max={1} step={0.05} value={s.soundVolume} aria-labelledby={volId}
              disabled={s.sound === "off"} className="w-36 cursor-pointer"
              onChange={(e) => { volumeMoved.current = true; update({ soundVolume: Number(e.target.value) }); }}
              onPointerUp={previewVolume} onKeyUp={previewVolume} />
            <span className="w-9 text-right text-[12px] text-fg/70 tabular-nums">{Math.round(s.soundVolume * 100)}%</span>
          </div>
        } />
      </Card>
      {badFile && <Hint tone="warn">{t("switch.soundBadFile")}</Hint>}
    </>
  );
}
