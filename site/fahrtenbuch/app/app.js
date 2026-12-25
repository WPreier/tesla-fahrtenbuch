// Weboberfläche des Fahrtenbuchs (docs/14). Ein statischer Client: seda liefert
// ihn aus, alle Daten kommen über /api von fb-api. Ohne Fremdquellen.

import { anlegen, nachweisen } from "./passkey.js";

const ZONE = "Europe/Vienna";
let T = {};
let sprache = "de";
let sprachen = [];
let ich = null;
let fahrzeuge = [];
let personen = [];

// ---- Hilfen ----

const t = (k, werte = {}) =>
  (T[k] ?? k).replace(/\{(\w+)\}/g, (_, n) => werte[n] ?? "");

/** Baut ein Element. Texte landen immer als Text, nie als HTML. */
function h(name, attribute = {}, ...kinder) {
  const e = document.createElement(name);
  for (const [k, w] of Object.entries(attribute)) {
    if (k.startsWith("on")) e.addEventListener(k.slice(2), w);
    else if (k === "value" || k === "checked" || k === "disabled" || k === "hidden") e[k] = w;
    else if (w !== null && w !== undefined && w !== false) e.setAttribute(k, w === true ? "" : w);
  }
  e.append(...kinder.flat().filter((x) => x !== null && x !== undefined && x !== false));
  return e;
}

/** Schreibweise für Datum und Zahl. Chrome kennt kein Galicisch, dann Spanisch. */
const land = () => ({ de: "de-AT", en: "en-GB", gl: ["gl", "es"] })[sprache] ?? sprache;
const datum = (iso, form) =>
  new Intl.DateTimeFormat(land(), { timeZone: ZONE, ...form }).format(new Date(iso));
const uhr = (iso) => datum(iso, { hour: "2-digit", minute: "2-digit" });
const tag = (iso) => datum(iso, { weekday: "long", day: "numeric", month: "long" });
const kurztag = (iso) => datum(iso, { day: "numeric", month: "long" });
const kalendertag = (d) =>
  new Intl.DateTimeFormat(land(), { day: "numeric", month: "long", timeZone: "UTC" }).format(new Date(`${d}T00:00:00Z`));
const zeitpunkt = (iso) => datum(iso, { dateStyle: "short", timeStyle: "short" });
const km = (m, stellen = 1) =>
  m === null || m === undefined ? "–"
    : `${new Intl.NumberFormat(land(), { minimumFractionDigits: stellen, maximumFractionDigits: stellen }).format(m / 1000)} km`;
const monatsname = (m) =>
  new Intl.DateTimeFormat(land(), { month: "long", year: "numeric", timeZone: "UTC" }).format(new Date(`${m}-01T00:00:00Z`));
function monatPlus(m, n) {
  const d = new Date(`${m}-01T00:00:00Z`);
  d.setUTCMonth(d.getUTCMonth() + n);
  return d.toISOString().slice(0, 7);
}

/** Örtliche Zeit in Wien (aus datetime-local) als Zeitpunkt. */
function wienerZeit(text) {
  const alsUtc = new Date(`${text}:00Z`);
  const versatz = (d) => {
    const s = new Intl.DateTimeFormat("sv-SE", { timeZone: ZONE, dateStyle: "short", timeStyle: "medium" }).format(d);
    return new Date(`${s.replace(" ", "T")}Z`) - d;
  };
  const erster = new Date(alsUtc - versatz(alsUtc));
  return new Date(alsUtc - versatz(erster)).toISOString();
}

let meldungsuhr;
function melden(text, fehler = false) {
  const m = document.getElementById("meldung");
  m.className = fehler ? "fehler" : "";
  m.textContent = text;
  clearTimeout(meldungsuhr);
  meldungsuhr = setTimeout(() => { m.textContent = ""; }, fehler ? 8000 : 4000);
}

class Abgelehnt extends Error {}

async function api(weg, inhalt) {
  const wahl = inhalt === undefined ? {} : {
    method: "POST",
    headers: { "Content-Type": "application/json", ...(ich && { "X-FB-Zeichen": ich.zeichen }) },
    body: JSON.stringify(inhalt),
  };
  let r;
  try {
    r = await fetch(`/api/${weg}`, wahl);
  } catch {
    throw new Abgelehnt("netz");
  }
  const a = await r.json().catch(() => ({ fehler: "stoerung" }));
  if (r.ok) return a;
  if (r.status === 401 && ich) {
    ich = null;
    zeigen();
  }
  throw new Abgelehnt(a.fehler ?? "stoerung");
}

/** Führt eine Aktion aus, sperrt dabei den Knopf und meldet Fehler. */
async function tun(e, f) {
  e?.preventDefault?.();
  const knopf = e?.submitter ?? e?.currentTarget;
  if (knopf) knopf.disabled = true;
  try {
    await f();
  } catch (x) {
    // Abgebrochen im Fenster des Passkeys.
    if (x instanceof DOMException) {
      melden(t(x.name === "InvalidStateError" ? "f.passkey_vorhanden" : "f.passkey_abbruch"), true);
    } else if (x instanceof Abgelehnt) {
      melden(T[`f.${x.message}`] ?? t("f.stoerung"), true);
    } else {
      console.error(x);
      melden(t("f.stoerung"), true);
    }
  } finally {
    if (knopf?.isConnected) knopf.disabled = false;
  }
}

/** Für heikle Schritte: noch einmal mit dem Passkey bestätigen. */
async function bestaetigt(weg, inhalt) {
  const nachweis = await nachweisen(await api("bestaetigen", {}));
  return api(weg, { ...inhalt, nachweis });
}

const feld = (name, eingabe) => h("label", {}, name, eingabe);
const werte = (form) => Object.fromEntries(new FormData(form));

// ---- Rahmen ----

const seiten = () => [
  ["fahrten", fahrtenSeite],
  ["auto", autoSeite],
  ["kosten", kostenSeite],
  ...(ich.rolle === "verwaltung" ? [["verwaltung", verwaltungSeite]] : []),
  ["daten", datenSeite],
];

function teile() {
  return location.hash.slice(1).split("/").filter(Boolean);
}

/** Kopfzeile mit der Sprachauswahl; sie steht auch vor der Anmeldung da. */
function kopfzeile(...mehr) {
  document.getElementById("kopf").replaceChildren(
    h("span", { class: "marke" }, "PPC Fahrtenbuch"),
    ...mehr,
    h("select", { class: "sprache", "aria-label": t("sprache"), onchange: spracheWechseln },
      sprachen.map((s) => h("option", { value: s.code, lang: s.code, selected: s.code === sprache }, s.name))),
  );
}

async function zeigen() {
  const haupt = document.getElementById("haupt");
  const [seite, ...rest] = teile();
  if (seite === "einladung") {
    kopfzeile();
    haupt.replaceChildren(einladungSeite(rest[0] ?? ""));
    return;
  }
  if (!ich) {
    try {
      ich = await api("ich");
    } catch (x) {
      if (x.message !== "nicht_angemeldet") melden(T[`f.${x.message}`] ?? t("f.stoerung"), true);
    }
  }
  if (!ich) {
    kopfzeile();
    haupt.replaceChildren(anmeldeSeite());
    return;
  }
  if (seite === "tesla") {
    // Zurück von Tesla. Der Code gilt nur einmal, also gleich aus der Adresse nehmen.
    history.replaceState(null, "", "#verwaltung");
    if (rest.length === 2) {
      await tun(null, () => api("tesla/abschliessen", { zeichen: rest[0], code: rest[1] }));
    } else {
      melden(t("f.tesla_abgebrochen"), true);
    }
    return zeigen();
  }
  const alle = seiten();
  const [name, bauen] = alle.find(([n]) => n === seite) ?? alle[0];
  kopfzeile(
    h("span", { class: "leise klein" }, ich.name),
    h("nav", { "aria-label": t("nav") }, alle.map(([n]) =>
      h("a", { href: `#${n}`, "aria-current": n === name ? "page" : null }, t(`nav.${n}`)))),
  );
  await tun(null, async () => {
    const neu = await bauen(...rest);
    haupt.replaceChildren(...[neu].flat());
  });
}

// ---- Anmeldung ----

const anmeldeSeite = () => h("div", { class: "schmal" },
  h("h1", {}, t("anmelden.titel")),
  h("p", {}, t("anmelden.text")),
  h("button", {
    class: "haupt",
    onclick: (e) => tun(e, async () => {
      await api("anmelden", await nachweisen(await api("anmelden/beginnen", {})));
      await zeigen();
    }),
  }, t("anmelden.knopf")));

const einladungSeite = (einladung) => h("div", { class: "schmal" },
  h("h1", {}, t("einladung.titel")),
  h("p", {}, t("einladung.text")),
  h("button", {
    class: "haupt",
    onclick: (e) => tun(e, async () => {
      const a = await api("einladung/beginnen", { einladung });
      await api("einladung", { einladung, passkey: await anlegen(a) });
      ich = null;
      history.replaceState(null, "", "#daten");
      await zeigen();
    }),
  }, t("einladung.knopf")));

// ---- Fahrten ----

let monat = null;
let auswahl = "";
let nurOffene = false;

/** Monat zum Blättern, gemeinsam für Fahrten und Kosten. */
function monatswahl(...mehr) {
  const blaettern = (n) => () => { monat = monatPlus(monat, n); zeigen(); };
  return h("div", { class: "monat" },
    h("button", { onclick: blaettern(-1), "aria-label": t("monat.vor") }, "‹"),
    h("h1", {}, monatsname(monat)),
    h("button", { onclick: blaettern(1), "aria-label": t("monat.nach"), disabled: monat >= ich.monat }, "›"),
    mehr);
}

async function fahrtenSeite() {
  monat ??= ich.monat;
  const verwaltung = ich.rolle === "verwaltung";
  await stammdaten();
  const a = await api(`fahrten?monat=${monat}${auswahl && `&${auswahl}`}`);
  const neu = () => zeigen();
  const zaehlt = a.fahrten.filter((f) => !f.ignoriert);
  const summe = (k) => zaehlt.filter((f) => !k || f.kategorie === k).reduce((s, f) => s + (f.strecke_m ?? 0), 0);
  const offen = a.fahrten.filter((f) => f.offen).length;
  if (!offen) nurOffene = false;
  const kopf = [
    monatswahl(verwaltung && h("div", { class: "filter" }, auswahlFeld(neu))),
    h("dl", { class: "summen" }, [
      ["summe", km(summe(), 0)], ["betrieblich", km(summe("betrieblich"), 0)],
      ["privat", km(summe("privat"), 0)], ["arbeitsweg", km(summe("arbeitsweg"), 0)],
    ].map(([k, w]) => h("div", {}, h("dt", {}, t(`k.${k}`)), h("dd", {}, w)))),
    a.abgeschlossen
      ? h("p", { class: "leise" }, t("monat.zu", { zeit: zeitpunkt(a.abgeschlossen) }))
      : [offenBlock(a, offen, neu), vorschlagBlock(a, neu)],
    ...a.andere_monate.map((m) => h("p", { class: "leise" },
      t(m.offen === 1 ? "offen.monat_eine" : "offen.monat", { n: m.offen, monat: monatsname(m.monat), frist: kalendertag(m.frist) }), " ",
      h("button", { class: "text", onclick: () => { monat = m.monat; nurOffene = true; neu(); } }, t("offen.ansehen")))),
  ].flat();
  const liste = [];
  let letzter = "";
  for (const f of a.fahrten.filter((f) => !nurOffene || f.offen || f.vorschlag).toReversed()) {
    const heute = tag(f.beginn);
    if (heute !== letzter) liste.push(h("h2", { class: "tag" }, (letzter = heute)));
    liste.push(fahrtKarte(f, Boolean(a.abgeschlossen), neu));
    if (!nurOffene) liste.push(...a.luecken.filter((l) => l.vor === f.id).map(luecke));
  }
  if (!liste.length) liste.push(h("p", { class: "leise" }, t("fahrten.keine")));
  if (a.fahrten.length) liste.push(buchBlock(Boolean(a.abgeschlossen)));
  const fuss = a.abgeschlossen ? [] : [
    fahrtNeu(neu),
    verwaltung && a.vorbei && h("p", {},
      h("button", {
        onclick: (e) => tun(e, async () => {
          if (!frage(e.currentTarget, t("abschluss.sicher"))) return;
          await bestaetigt(`monate/${monat}/abschluss`, {});
          melden(t("abschluss.fertig"));
          neu();
        }),
      }, t("abschluss.knopf", { monat: monatsname(monat) }))),
  ];
  return [...kopf, ...liste, ...fuss].filter(Boolean);
}

/** Was in diesem Monat noch fehlt, und bis wann es sich ergänzen lässt. */
function offenBlock(a, offen, neu) {
  if (!offen) return null;
  const n = (k) => a.fahrten.filter((f) => f.fehlt.includes(k)).length;
  const teil = ["fahrer", "kategorie", "zweck"].filter(n).map((k) => t(`fehlt.${k}`, { n: n(k) })).join(", ");
  return h("div", { class: "reihe hinweis" },
    h("p", {}, h("span", { class: "fehlt" }, t(offen === 1 ? "offen.eine" : "offen.viele", { n: offen })),
      ` ${teil}. ${t("offen.frist", { frist: kalendertag(a.frist) })}`),
    h("button", { "aria-pressed": String(nurOffene), onclick: () => { nurOffene = !nurOffene; neu(); } }, t(nurOffene ? "offen.alle" : "offen.nur")));
}

/** Alle Vorschläge auf einmal; jeder steht auch einzeln bei seiner Fahrt. */
function vorschlagBlock(a, neu) {
  const l = a.fahrten.filter((f) => f.vorschlag);
  return l.length > 1 && h("p", {}, h("button", {
    onclick: (e) => tun(e, async () => {
      if (!frage(e.currentTarget, t("vorschlag.sicher", { n: l.length }))) return;
      await uebernehmen(l, neu);
    }),
  }, t("vorschlag.alle", { n: l.length })));
}

async function uebernehmen(l, neu) {
  try {
    await api("vorschlaege", { liste: l.map((f) => ({ id: f.id, vorschlag: f.vorschlag })) });
    melden(t("gespeichert"));
  } finally {
    // Auch wenn inzwischen ein anderer Vorschlag gilt: den neuen zeigen.
    neu();
  }
}

/** Kilometer, zu denen es keine Fahrt gibt. */
function luecke(l) {
  const zeit = { von: l.von ? zeitpunkt(l.von) : "–", bis: zeitpunkt(l.bis), name: l.fahrzeug.name ?? "", km: km(Math.abs(l.fehlt_m)) };
  return h("p", { class: "luecke" }, h("span", { class: "fehlt" }, t(l.fehlt_m > 0 ? "luecke" : "luecke.zurueck", zeit)),
    " ", h("span", { class: "leise klein" }, t("luecke.stand", { von: km(l.von_m), bis: km(l.bis_m), ...{ ab: zeit.von, an: zeit.bis } })));
}

/** Fahrtenbuch zum Herunterladen; „Alle Fahrten“ gibt es nur je Fahrzeug oder Person. */
function buchBlock(zu) {
  const weg = `/api/fahrtenbuch?monat=${monat}${auswahl && `&${auswahl}`}`;
  return h("section", { class: "block" },
    h("h2", {}, t("buch.titel", { monat: monatsname(monat) })),
    auswahl === "alle=1" ? h("p", { class: "leise" }, t("buch.waehlen")) : [
      !zu && h("p", { class: "leise" }, t("buch.vorlaeufig")),
      h("div", { class: "reihe" },
        h("a", { class: "knopf", href: weg, download: "" }, t("buch.pdf")),
        h("a", { class: "knopf", href: `${weg}&format=csv`, download: "" }, t("buch.csv"))),
    ]);
}

/** Zweiter Klick bestätigt; der erste ändert nur die Aufschrift. */
function frage(knopf, text) {
  if (!knopf || knopf.dataset.gefragt) return true;
  knopf.dataset.gefragt = "1";
  knopf.textContent = text;
  return false;
}

function auswahlFeld(neu) {
  const o = (w, name) => h("option", { value: w, selected: w === auswahl }, name);
  return h("select", {
    "aria-label": t("filter"),
    onchange: (e) => { auswahl = e.target.value; neu(); },
  },
  o("", t("filter.meine")), o("alle=1", t("filter.alle")),
  h("optgroup", { label: t("fahrzeuge") }, fahrzeuge.map((f) => o(`fahrzeug=${f.id}`, f.name))),
  h("optgroup", { label: t("personen") }, personen.map((p) => o(`person=${p.id}`, p.name))));
}

/** Holt Neues, ohne eine begonnene Eingabe zu stören. */
function auffrischen() {
  const haupt = document.getElementById("haupt");
  const tippt = haupt.contains(document.activeElement) || haupt.querySelector("details[open]");
  if (ich && (teile()[0] ?? "fahrten") === "fahrten" && !tippt && !document.hidden) zeigen();
}

const ort = (o) => (o ? `${(o.lat_e6 / 1e6).toFixed(4)}, ${(o.lon_e6 / 1e6).toFixed(4)}` : "");

function fahrtKarte(f, zu, neu) {
  const aendern = (inhalt) => async () => {
    await api(`fahrten/${f.id}`, inhalt);
    melden(t("gespeichert"));
    neu();
  };
  const weg = f.verdeckt ? t("fahrt.verdeckt")
    : [f.start || ort(f.ort_beginn), f.ziel || ort(f.ort_ende)].filter(Boolean).join(" – ") || t("fahrt.ohne_ort");
  const kurz = [
    f.fahrzeug.name ?? t("fahrt.unbekanntes_fahrzeug"), f.fahrer_name ?? t("fahrt.ohne_fahrer"),
    f.kategorie && (zu || !f.ende || f.verdeckt) && t(`k.${f.kategorie}`), f.zweck, f.kunde,
    f.art !== "telemetrie" && t(`art.${f.art}`), f.ohne_parken && t("fahrt.ohne_parken"),
    f.kurzer_halt && t("fahrt.kurzer_halt"),
    f.verspaetet && t("fahrt.verspaetet"), f.ignoriert && t("fahrt.ignoriert", { grund: f.ignoriert_grund ?? "" }),
  ].filter(Boolean).join(" · ");
  const karte = h("article", { class: f.ignoriert ? "fahrt ignoriert" : "fahrt" },
    h("div", { class: "zeile" },
      h("span", { class: "uhr" }, f.ende ? `${uhr(f.beginn)}–${uhr(f.ende)}` : t("fahrt.seit", { zeit: uhr(f.beginn) })),
      h("span", { class: "weg" }, f.ende ? weg : t("fahrt.laeuft")),
      h("span", { class: "km" }, f.ende ? km(f.strecke_m) : ""),
      h("span", { class: "neben" }, kurz)));
  if (!f.ende) return karte;
  if (!zu && f.vorschlag) karte.append(vorschlagZeile(f, aendern, neu));
  if (!zu && !f.ignoriert) {
    karte.append(h("div", { class: "schnell" },
      h("div", { class: "wahl", role: "group", "aria-label": t("kategorie") },
        ["betrieblich", "privat", "arbeitsweg"].map((k) =>
          h("button", { "aria-pressed": String(f.kategorie === k), onclick: (e) => f.kategorie !== k && tun(e, aendern({ kategorie: k })) }, t(`k.${k}`)))),
      f.kategorie === "betrieblich" && !f.zweck && !f.verdeckt && h("form", { class: "schnell", style: null, onsubmit: (e) => tun(e, aendern(werte(e.target))) },
        h("input", { name: "zweck", required: true, maxlength: 200, placeholder: t("zweck.fehlt"), "aria-label": t("zweck") }),
        h("button", { class: "haupt" }, t("speichern")))));
  }
  if (!f.verdeckt || ich.rolle === "verwaltung") karte.append(fahrtDetails(f, zu, aendern, neu));
  return karte;
}

function vorschlagZeile(f, aendern, neu) {
  const v = f.vorschlag;
  const was = [t(`k.${v.kategorie}`), v.zweck, v.kunde].filter(Boolean).join(", ");
  return h("div", { class: "vorschlag" },
    h("p", {}, h("strong", {}, t("vorschlag", { was })), " ",
      h("span", { class: "leise klein" }, t(`vorschlag.${v.regel}`, { tag: v.wie ? kurztag(v.wie) : "" }))),
    h("button", { onclick: (e) => tun(e, () => uebernehmen([f], neu)) }, t("vorschlag.nehmen")),
    // „Privat“ stand bisher nur da, weil niemand angemeldet war.
    f.kategorie === "privat" && h("button", { onclick: (e) => tun(e, aendern({ kategorie: "privat" })) }, t("vorschlag.privat")));
}

function fahrtDetails(f, zu, aendern, neu) {
  const eingabe = (name, max = 200) => feld(t(name), h("input", { name, value: f[name] ?? "", maxlength: max, disabled: zu }));
  const fahrerwahl = ich.rolle === "verwaltung" && !zu && h("div", { class: "raster" },
    feld(t("fahrer"), h("select", {
      onchange: (e) => tun(null, async () => {
        await api(`fahrten/${f.id}/fahrer`, { person: e.target.value });
        melden(t("gespeichert"));
        neu();
      }),
    },
    !f.fahrer && h("option", { value: "" }, t("fahrt.ohne_fahrer")),
    personen.filter((p) => p.aktiv || p.id === f.fahrer).map((p) => h("option", { value: p.id, selected: p.id === f.fahrer }, p.name)))));
  if (f.verdeckt) return h("details", {}, h("summary", {}, t("details")), h("p", { class: "leise klein" }, t("fahrt.verdeckt_text")), fahrerwahl || "");
  return h("details", {},
    h("summary", {}, t("details")),
    h("p", { class: "leise klein" }, [
      `${t("kmstand")} ${km(f.km_beginn_m)} – ${km(f.km_ende_m)}`,
      f.energie_wh != null && `${new Intl.NumberFormat(land(), { maximumFractionDigits: 1 }).format(f.energie_wh / 1000)} kWh`,
      f.fahrer_quelle && t(`quelle.${f.fahrer_quelle}`),
    ].filter(Boolean).join(" · ")),
    fahrerwahl || "",
    h("form", {
      onsubmit: (e) => tun(e, async () => {
        const w = werte(e.target);
        const geaendert = Object.fromEntries(Object.entries(w).filter(([k, v]) => v !== (f[k] ?? "")));
        if (Object.keys(geaendert).length) await aendern(geaendert)();
      }),
    },
    h("div", { class: "raster" }, eingabe("start"), eingabe("ziel"), eingabe("zweck"), eingabe("kunde"), eingabe("notiz", 1000)),
    !zu && h("div", { class: "reihe" },
      h("button", { class: "haupt" }, t("speichern")),
      f.ignoriert && h("button", { type: "button", onclick: (e) => tun(e, async () => { await api(`fahrten/${f.id}/aufnehmen`, {}); neu(); }) }, t("aufnehmen")))),
    !zu && !f.ignoriert && h("form", {
      class: "reihe klein",
      onsubmit: (e) => tun(e, async () => { await api(`fahrten/${f.id}/ignorieren`, werte(e.target)); neu(); }),
    },
    h("p", { class: "leise" }, t("ignorieren.text")),
    h("input", { name: "grund", required: true, maxlength: 200, class: "schmal", placeholder: t("ignorieren.grund"), "aria-label": t("ignorieren.grund") }),
    h("button", {}, t("ignorieren"))),
    f.aenderungen.length > 0 && h("h2", {}, t("verlauf")),
    f.aenderungen.length > 0 && h("ul", { class: "verlauf" }, f.aenderungen.map((x) =>
      h("li", {}, `${zeitpunkt(x.zeit)}, ${x.person ?? t("dienst")}: ${t(x.feld)} „${T[`k.${x.alt}`] ?? x.alt}“ → „${T[`k.${x.neu}`] ?? x.neu}“`))));
}

function fahrtNeu(neu) {
  // Bleibt gleich, solange das Formular offen ist: doppelt absenden bucht nur einmal.
  const id = crypto.randomUUID();
  const e = (name, mehr = {}) => feld(t(name), h("input", { name, required: true, maxlength: 200, ...mehr }));
  return h("details", { class: "block" },
    h("summary", {}, t("neu.titel")),
    h("p", { class: "leise klein" }, t("neu.text")),
    h("form", {
      onsubmit: (x) => tun(x, async () => {
        const w = werte(x.target);
        const { fahrzeug, person, beginn, ende, strecke, ...angaben } = w;
        await api("fahrten", {
          id, fahrzeug, person: person || null, beginn: wienerZeit(beginn), ende: wienerZeit(ende),
          strecke_m: Math.round(Number(strecke) * 1000), angaben,
        });
        melden(t("gespeichert"));
        neu();
      }),
    },
    h("div", { class: "raster" },
      feld(t("fahrzeug"), h("select", { name: "fahrzeug", required: true }, fahrzeuge.map((f) => h("option", { value: f.id }, f.name)))),
      ich.rolle === "verwaltung" && feld(t("fahrer"), h("select", { name: "person" }, personen.filter((p) => p.aktiv).map((p) => h("option", { value: p.id, selected: p.id === ich.id }, p.name)))),
      e("beginn", { type: "datetime-local" }), e("ende", { type: "datetime-local" }),
      e("strecke", { type: "number", min: "0.1", max: "3000", step: "0.1", inputmode: "decimal" }),
      e("start"), e("ziel"),
      feld(t("kategorie"), h("select", { name: "kategorie" }, ["betrieblich", "privat", "arbeitsweg"].map((k) => h("option", { value: k }, t(`k.${k}`))))),
      e("zweck", { required: false }), e("kunde", { required: false })),
    h("button", { class: "haupt" }, t("neu.knopf"))));
}

// ---- Kosten ----

const geld = (cent, waehrung = "EUR") =>
  cent === null || cent === undefined ? "–" : new Intl.NumberFormat(land(), { style: "currency", currency: waehrung }).format(cent / 100);
const kwh = (wh) => `${new Intl.NumberFormat(land(), { maximumFractionDigits: 1 }).format(wh / 1000)} kWh`;
const dateien = (weg) => h("div", { class: "reihe" },
  h("a", { class: "knopf", href: `/api/${weg}`, download: "" }, t("buch.pdf")),
  h("a", { class: "knopf", href: `/api/${weg}&format=csv`, download: "" }, t("buch.csv")));

async function kostenSeite() {
  monat ??= ich.monat;
  const verwaltung = ich.rolle === "verwaltung";
  await stammdaten();
  const a = await api(`kosten?monat=${monat}`);
  const neu = () => zeigen();
  const autos = a.fahrzeuge.map((f) => kostenKarte(f, neu));
  return [
    monatswahl(),
    a.abgeschlossen && h("p", { class: "leise" }, t("monat.zu", { zeit: zeitpunkt(a.abgeschlossen) })),
    h("h2", {}, t(verwaltung ? "kosten.laden" : "kosten.meine")),
    ...autos,
    !autos.length && h("p", { class: "leise" }, t("kosten.keine")),
    verwaltung && autos.length > 0 && dateien(`ladekosten?monat=${monat}`),
    !a.abgeschlossen && ladungNeu(neu),
    h("h2", {}, t("geld.titel")),
    ...a.kilometergeld.map((g) => geldKarte(g)),
    !a.kilometergeld.length && h("p", { class: "leise" }, t(verwaltung ? "geld.keines_verwaltung" : "geld.keines")),
  ].filter(Boolean);
}

function kostenKarte(k, neu) {
  const s = k.summe;
  const zahlen = s && [
    ["kosten.summe", [geld(s.cent), ...Object.entries(s.andere).map(([w, c]) => geld(c, w))].join(" + ")],
    ["kosten.energie", kwh(s.wh)], ["kosten.gefahren", km(s.gefahren_m, 0)],
    ["kosten.je100", geld(s.cent_je_100_km)], ["kosten.privat", geld(s.privat_cent)],
  ];
  return h("section", { class: "block" },
    h("h2", {}, k.fahrzeug.name ?? t("fahrt.unbekanntes_fahrzeug")),
    zahlen && h("dl", { class: "summen" }, zahlen.map(([n, w]) => h("div", {}, h("dt", {}, t(n)), h("dd", {}, w)))),
    k.ladungen.length > 0 && h("ul", { class: "verlauf" }, k.ladungen.map((l) => ladungZeile(l, neu))));
}

function ladungZeile(l, neu) {
  const text = [zeitpunkt(l.beginn), t(`laden.${l.art}`), l.ort, kwh(l.wh), geld(l.cent, l.waehrung),
    l.person, !l.bezahlt && t("laden.unbezahlt")].filter(Boolean).join(" · ");
  if (l.storniert) return h("li", {}, h("s", { class: "leise" }, text), ` ${t("laden.zurueckgenommen", { grund: l.storniert })}`);
  return h("li", {}, text, l.aenderbar && h("details", {}, h("summary", {}, t("laden.zuruecknehmen")),
    h("form", {
      class: "reihe",
      onsubmit: (e) => tun(e, async () => { await api(`ladungen/${l.id}/storno`, werte(e.target)); melden(t("gespeichert")); neu(); }),
    },
    h("input", { name: "grund", required: true, maxlength: 200, class: "schmal", placeholder: t("ignorieren.grund"), "aria-label": t("ignorieren.grund") }),
    h("button", {}, t("laden.zuruecknehmen")))));
}

function ladungNeu(neu) {
  if (!fahrzeuge.length) return null;
  const id = crypto.randomUUID();
  const zahl = (name, max, step) => feld(t(name), h("input", { name, type: "number", min: name === "betrag" ? "0" : step, max, step, inputmode: "decimal", required: true }));
  return h("details", { class: "block" },
    h("summary", {}, t("laden.neu")),
    h("p", { class: "leise klein" }, t("laden.text")),
    h("form", {
      onsubmit: (x) => tun(x, async () => {
        const w = werte(x.target);
        await api("ladungen", {
          id, fahrzeug: w.fahrzeug, art: w.art, ort: w.ort, beginn: wienerZeit(w.beginn),
          wh: Math.round(Number(w.kwh) * 1000), cent: Math.round(Number(w.betrag) * 100),
        });
        melden(t("gespeichert"));
        neu();
      }),
    },
    h("div", { class: "raster" },
      feld(t("fahrzeug"), h("select", { name: "fahrzeug", required: true }, fahrzeuge.map((f) => h("option", { value: f.id }, f.name)))),
      feld(t("laden.art"), h("select", { name: "art" }, ["zuhause", "firma", "fremd"].map((k) => h("option", { value: k }, t(`laden.${k}`))))),
      feld(t("beginn"), h("input", { name: "beginn", type: "datetime-local", required: true })),
      feld(t("laden.ort"), h("input", { name: "ort", maxlength: 200 })),
      zahl("kwh", "1000", "0.001"), zahl("betrag", "1000", "0.01")),
    h("button", { class: "haupt" }, t("laden.knopf"))));
}

function geldKarte(g) {
  return h("section", { class: "block" },
    h("h2", {}, g.name),
    h("dl", { class: "summen" }, [
      ["geld.titel", geld(g.cent)], ["geld.strecke", km(g.strecke_m)], ["geld.satz", geld(g.satz_cent)],
    ].map(([n, w]) => h("div", {}, h("dt", {}, t(n)), h("dd", {}, w)))),
    g.frei_m < g.strecke_m && h("p", {}, t("geld.grenze", { km: km(g.frei_m) })),
    g.offen > 0 && h("p", {}, h("span", { class: "fehlt" }, t(g.offen === 1 ? "offen.eine" : "offen.viele", { n: g.offen })), ` ${t("geld.offen")}`),
    dateien(`kilometergeld?monat=${monat}&person=${g.person}`));
}

// ---- Einsteigen ----

async function stammdaten() {
  const a = await api("fahrzeuge");
  fahrzeuge = a.fahrzeuge;
  if (ich.rolle === "verwaltung") personen = (await api("personen")).personen;
  return a;
}

async function autoSeite(gewaehlt) {
  await stammdaten();
  const kopf = [h("h1", {}, t("auto.titel")), h("p", {}, t("auto.text"))];
  if (!fahrzeuge.length) return [...kopf, h("p", { class: "leise" }, t("auto.keine"))];
  if (!ich.pin) kopf.push(h("p", {}, h("span", { class: "fehlt" }, t("f.pin_fehlt")), " ", h("a", { href: "#daten" }, t("pin.titel"))));
  return [...kopf, ...fahrzeuge.map((f) => autoKarte(f, f.id === gewaehlt || fahrzeuge.length === 1, f.id === gewaehlt))];
}

function autoKarte(f, offen, nfc) {
  const stand = f.ich_angemeldet ? t("auto.du") : f.belegt ? t("auto.belegt") : f.mein ? t("auto.mein") : t("auto.frei");
  const form = h("form", {
    hidden: !offen,
    onsubmit: (e) => tun(e, async () => {
      const eingabe = e.target.elements.pin;
      const pin = eingabe.value;
      eingabe.value = "";
      await api("checkin", { fahrzeug: f.id, pin, nfc });
      melden(t("auto.fertig", { name: f.name }));
      zeigen();
    }),
  },
  feld(t("pin"), h("input", { name: "pin", class: "pin", type: "password", inputmode: "numeric", autocomplete: "off", pattern: "[0-9]{6}", maxlength: 6, required: true })),
  h("button", { class: "haupt" }, t("auto.einsteigen")));
  return h("section", { class: "auto" },
    h("div", {}, h("strong", {}, f.name), h("span", { class: "leise" }, [f.kennzeichen, stand].filter(Boolean).join(" · "))),
    f.ich_angemeldet
      ? h("button", { onclick: (e) => tun(e, async () => { await api("checkout", { fahrzeug: f.id }); zeigen(); }) }, t("auto.abmelden"))
      : ich.pin && !offen && h("button", { onclick: (e) => { form.hidden = false; e.currentTarget.hidden = true; form.elements.pin.focus(); } }, t("auto.waehlen")),
    !f.ich_angemeldet && ich.pin && form);
}

// ---- Verwaltung ----

async function verwaltungSeite() {
  const { unbekannt } = await stammdaten();
  const tesla = await api("tesla");
  const neu = () => zeigen();
  return [
    h("h1", {}, t("nav.verwaltung")),
    h("h2", {}, t("fahrzeuge")),
    ...unbekannt.map((vin) => h("p", {}, h("span", { class: "fehlt" }, t("fahrzeug.neu_gesehen", { vin })))),
    ...fahrzeuge.map((f) => fahrzeugKarte(f, neu)),
    h("details", { class: "block", open: fahrzeuge.length === 0 }, h("summary", {}, t("fahrzeug.anlegen")), fahrzeugForm({ vin: unbekannt[0] ?? "" }, neu)),
    ...teslaBlock(tesla, neu),
    h("h2", {}, t("personen")),
    ...personen.map((p) => personKarte(p, neu)),
    h("details", { class: "block" }, h("summary", {}, t("person.anlegen")), personForm(null, neu)),
  ];
}

/** Verbindung mit dem Tesla-Konto des Unternehmens. */
function teslaBlock(a, neu) {
  if (!a.eingerichtet && a.zustand === "getrennt") return [];
  if (a.wartet) setTimeout(() => { if (teile()[0] === "verwaltung") zeigen(); }, 2500);
  const knopf = (k, haupt, f) => h("button", { class: haupt ? "haupt" : null, disabled: a.wartet, onclick: (e) => tun(e, () => f(e)) }, t(k));
  const verbinden = knopf(a.zustand === "verbunden" ? "tesla.erneut" : "tesla.verbinden", a.zustand !== "verbunden", async () => {
    location.assign((await bestaetigt("tesla/beginnen", {})).adresse);
  });
  const verbunden = a.zustand === "verbunden";
  return [
    h("h2", {}, t("tesla.titel")),
    h("p", {}, a.wartet ? t("tesla.wartet") : t(`tesla.${a.zustand}`, { zeit: a.abgeglichen ? zeitpunkt(a.abgeglichen) : "–" })),
    a.fehler && !a.wartet && h("p", {}, h("span", { class: "fehlt" }, T[`tesla.f.${a.fehler}`] ?? t("tesla.f.stoerung"))),
    ...a.fahrzeuge.filter((f) => !f.bekannt).map((f) => h("details", { class: "block" },
      h("summary", {}, t("tesla.uebernehmen", { name: f.name || f.vin })),
      fahrzeugForm({ vin: f.vin, name: f.name }, neu))),
    h("div", { class: "reihe" },
      a.eingerichtet && verbinden,
      verbunden && knopf("tesla.abgleichen", false, async () => { await api("tesla/abgleichen", {}); neu(); }),
      verbunden && knopf("tesla.trennen", false, async (e) => {
        if (!frage(e.currentTarget, t("tesla.sicher"))) return;
        await bestaetigt("tesla/trennen", {});
        neu();
      })),
  ].filter(Boolean);
}

function fahrzeugKarte(f, neu) {
  return h("section", { class: "auto" },
    h("div", {}, h("strong", {}, f.name),
      h("span", { class: "leise klein" }, [f.kennzeichen, f.modell, f.faehrt ? t("fahrt.laeuft") : f.angemeldet && t("auto.angemeldet", { name: f.angemeldet })].filter(Boolean).join(" · "))),
    feld(t("stammfahrer"), h("select", {
      onchange: (e) => tun(null, async () => {
        await api(`fahrzeuge/${f.id}/stammfahrer`, { person: e.target.value || null });
        melden(t("stammfahrer.fertig"));
        neu();
      }),
    }, h("option", { value: "" }, t("stammfahrer.keiner")),
    personen.filter((p) => p.aktiv).map((p) => h("option", { value: p.id, selected: p.id === f.stammfahrer }, p.name)))),
    h("details", {}, h("summary", {}, t("bearbeiten")),
      fahrzeugForm(f, neu),
      h("p", { class: "leise klein" }, t("nfc.text")),
      h("p", { class: "link" }, `${location.origin}/app/#auto/${f.id}`)));
}

function fahrzeugForm(f, neu) {
  const e = (name, mehr = {}) => feld(t(name), h("input", { name, value: f[name] ?? "", ...mehr }));
  return h("form", {
    onsubmit: (x) => tun(x, async () => {
      await api("fahrzeuge", { ...(f.id && { vin: f.vin }), ...werte(x.target) });
      melden(t("gespeichert"));
      neu();
    }),
  },
  h("div", { class: "raster" },
    !f.id && e("vin", { required: true, minlength: 17, maxlength: 17, autocapitalize: "characters", spellcheck: "false" }),
    e("name", { required: true, maxlength: 40 }), e("kennzeichen", { maxlength: 20 }), e("modell", { maxlength: 60 }),
    feld(t("privat_von"), h("select", { name: "privat_von" },
      h("option", { value: "" }, t("privat_von.firma")),
      personen.filter((p) => p.aktiv || p.id === f.privat_von).map((p) => h("option", { value: p.id, selected: p.id === f.privat_von }, p.name))))),
  h("p", { class: "leise klein" }, t("privat_von.text")),
  h("button", { class: "haupt" }, t("speichern")));
}

function einladungZeigen(link) {
  const haupt = document.getElementById("haupt");
  haupt.replaceChildren(
    h("h1", {}, t("einladung.fertig")),
    h("p", {}, t("einladung.weitergeben")),
    h("p", { class: "block link" }, link),
    h("div", { class: "reihe" },
      h("button", { class: "haupt", onclick: (e) => tun(e, async () => { await navigator.clipboard.writeText(link); melden(t("kopiert")); }) }, t("kopieren")),
      h("button", { onclick: () => zeigen() }, t("zurueck"))));
}

function personKarte(p, neu) {
  const stand = [t(`rolle.${p.rolle}`), !p.aktiv && t("person.gesperrt"), p.aktiv && p.passkeys === 0 && t("person.ohne_passkey"), p.aktiv && !p.pin && t("person.ohne_pin")];
  return h("section", { class: "auto" },
    h("div", {}, h("strong", {}, p.name), h("span", { class: "leise klein" }, stand.filter(Boolean).join(" · "))),
    p.aktiv && h("button", {
      onclick: (e) => tun(e, async () => einladungZeigen((await bestaetigt(`personen/${p.id}/einladung`, {})).einladung)),
    }, t("person.einladen")),
    !p.aktiv && h("button", {
      onclick: (e) => tun(e, async () => {
        if (!frage(e.currentTarget, t("person.sicher"))) return;
        await bestaetigt(`personen/${p.id}/loeschen`, {});
        melden(t("person.geloescht"));
        neu();
      }),
    }, t("person.loeschen")),
    h("details", {}, h("summary", {}, t("bearbeiten")), personForm(p, neu)));
}

function personForm(p, neu) {
  return h("form", {
    onsubmit: (e) => tun(e, async () => {
      const w = werte(e.target);
      if (p) {
        await bestaetigt(`personen/${p.id}`, { name: w.name, rolle: w.rolle, aktiv: w.aktiv === "ja" });
        melden(t("gespeichert"));
        neu();
      } else {
        einladungZeigen((await bestaetigt("personen", w)).einladung);
      }
    }),
  },
  h("div", { class: "raster" },
    feld(t("name"), h("input", { name: "name", required: true, maxlength: 80, value: p?.name ?? "", autocomplete: "off" })),
    feld(t("rolle"), h("select", { name: "rolle" }, ["fahrer", "verwaltung"].map((r) => h("option", { value: r, selected: p?.rolle === r }, t(`rolle.${r}`))))),
    p && feld(t("zugang"), h("select", { name: "aktiv" },
      h("option", { value: "ja", selected: p.aktiv }, t("person.aktiv")), h("option", { value: "nein", selected: !p.aktiv }, t("person.gesperrt"))))),
  h("button", { class: "haupt" }, t(p ? "speichern" : "person.anlegen")));
}

// ---- Meine Daten ----

async function datenSeite() {
  const { zugriffe } = await api("zugriffe");
  const neu = async () => { ich = null; await zeigen(); };
  return [
    h("h1", {}, t("nav.daten")),
    h("h2", {}, t("pin.titel")),
    h("p", {}, t(ich.pin ? "pin.da" : "pin.text")),
    h("form", {
      class: "schmal",
      onsubmit: (e) => tun(e, async () => {
        await bestaetigt("pin", werte(e.target));
        melden(t("pin.fertig"));
        await neu();
      }),
    },
    feld(t("pin.neu"), h("input", { name: "pin", class: "pin", type: "password", inputmode: "numeric", autocomplete: "new-password", pattern: "[0-9]{6}", maxlength: 6, required: true })),
    h("button", { class: ich.pin ? "" : "haupt" }, t("pin.setzen"))),
    h("h2", {}, t("passkey.titel")),
    h("p", {}, t(ich.passkeys < 2 ? "passkey.einer" : "passkey.mehrere", { n: ich.passkeys })),
    h("button", {
      onclick: (e) => tun(e, async () => {
        const passkey = await anlegen(await api("passkey/beginnen", {}));
        await bestaetigt("passkey", { passkey });
        melden(t("passkey.fertig"));
        await neu();
      }),
    }, t("passkey.neu")),
    h("h2", {}, t("zugriffe.titel")),
    zugriffe.length
      ? h("ul", { class: "verlauf" }, zugriffe.map((z) => h("li", {}, t({ fahrtenbuch: "zugriffe.buch", kilometergeld: "zugriffe.geld" }[z.was] ?? "zugriffe.zeile", { zeit: zeitpunkt(z.zeit), wer: z.wer, monat: monatsname(z.monat) }))))
      : h("p", { class: "leise" }, t("zugriffe.keine")),
    h("h2", {}, t("abmelden.titel")),
    h("div", { class: "reihe" }, [["abmelden", false], ["abmelden.ueberall", true]].map(([k, ueberall]) =>
      h("button", { onclick: (e) => tun(e, async () => { await api("abmelden", { ueberall }); ich = null; history.replaceState(null, "", "#"); await zeigen(); }) }, t(k)))),
  ];
}

// ---- Start ----

const SPRACHE = "fb-sprache";

/** Lädt die Texte einer Sprache; was darin fehlt, bleibt Englisch. */
async function spracheLaden(code) {
  const laden = async (l) => (await fetch(`texte/${l}.json`)).json();
  T = code === "en" ? await laden("en") : { ...await laden("en"), ...await laden(code) };
  sprache = code;
  document.documentElement.lang = code;
}

function spracheWechseln(e) {
  const code = e.target.value;
  return tun(null, async () => {
    await spracheLaden(code);
    try { localStorage.setItem(SPRACHE, code); } catch { /* Speicher gesperrt: gilt nur bis zum Neuladen */ }
    await zeigen();
    document.querySelector("#kopf .sprache").focus();
  });
}

/** Zuletzt gewählte Sprache, sonst die des Geräts, sonst Englisch. */
async function start() {
  ({ sprachen } = await (await fetch("texte/index.json")).json());
  let gewaehlt = null;
  try { gewaehlt = localStorage.getItem(SPRACHE); } catch { /* Speicher gesperrt */ }
  const wunsch = [gewaehlt, ...navigator.languages.map((l) => l.split("-")[0].toLowerCase())];
  await spracheLaden(wunsch.find((l) => sprachen.some((s) => s.code === l)) ?? "en");
  addEventListener("hashchange", zeigen);
  document.addEventListener("visibilitychange", auffrischen);
  setInterval(auffrischen, 30_000);
  await zeigen();
}

start();
