// Navnestandarden <consumer>/<service>/<TYPE>. Fasit er src/navn.rs.

import type { Levering, Par } from './typer'

export const PAR: ReadonlyArray<readonly [string, string]> = [
  ['USER', 'PASS'],
  ['API-KEY', 'API-SECRET'],
  ['TOKEN-NAME', 'TOKEN-VALUE'],
  ['SECRET-NAME', 'SECRET-VALUE'],
  ['KEY-NAME', 'KEY-FILE'],
]

/** Eksempelverdiene i tomme felt. De vises også i navnet til feltene er fylt ut. */
export const EKSEMPEL = { consumer: 'kontakter', service: 'postgres-raven' }

type Typeinfo = { lesbar: string; beskrivelse: string }

export const TYPEINFO: Record<string, Typeinfo> = {
  USER: {
    lesbar: 'kontakter',
    beskrivelse:
      'Brukernavn og passord, for eksempel databasebrukeren til en drengr (mariadb/root, postgres/postgres). USER er brukernavnet og vises i oversikten. PASS er passordet og vises aldri. Lag passordet her med «Generer verdien», og sett det samme passordet i databasen.',
  },
  'API-KEY': {
    lesbar: 'nokkel-prod',
    beskrivelse:
      'Nøkkel-ID og hemmelighet fra et API eller en OAuth-klient, for eksempel fortigate/tailscale-les. API-KEY er ID-en (klient-ID) og vises i oversikten. API-SECRET er hemmeligheten og vises aldri. Begge lages hos tjenesten og limes inn her.',
  },
  'TOKEN-NAME': {
    lesbar: 'gateway-raven',
    beskrivelse:
      'Et token fra en tjeneste, for eksempel shared/zoo. TOKEN-NAME er navnet tokenet har hos tjenesten, slik at du finner det igjen der. TOKEN-VALUE er selve tokenet og vises aldri.',
  },
  'SECRET-NAME': {
    lesbar: 'webhook-fiken',
    beskrivelse:
      'Alt annet med én verdi: webhook-hemmelighet, sesjonsnøkkel eller passord uten bruker, for eksempel deploi-dns/webhook. SECRET-NAME sier hva det er. SECRET-VALUE vises aldri, og kan genereres her.',
  },
  'KEY-NAME': {
    lesbar: 'github-app',
    beskrivelse:
      'Nøkkelfiler: PEM til en GitHub-app, SSH-nøkkel eller sertifikat, for eksempel shared/github-kode15-raven-git. KEY-NAME er navnet på nøkkelen. KEY-FILE er hele filinnholdet, limt inn som det er. Kan ikke genereres.',
  },
}

/** Leddene i navnet, med eksempelverdi der feltet er tomt. */
export function forhandsvis(consumer: string, service: string, typ: string) {
  return [
    { tekst: consumer || EKSEMPEL.consumer, eksempel: !consumer },
    { tekst: service || EKSEMPEL.service, eksempel: !service },
    { tekst: typ, eksempel: false },
  ]
}

export function makker(lesbar: string): string {
  return PAR.find(([l]) => l === lesbar)?.[1] ?? ''
}

export function erLedd(s: string): boolean {
  return /^[a-z0-9]+(-[a-z0-9]+)*$/.test(s) && s.length <= 60
}

export function navn(consumer: string, service: string, typ: string): string {
  return `${consumer || '<consumer>'}/${service || '<service>'}/${typ}`
}

/** Hvilken side av paret som mangler, eller null når paret er helt. */
export function mangler(p: Par): string | null {
  if (!p.lesbar) return p.lesbar_type
  if (!p.hemmelig) return p.hemmelig_type
  return null
}

export function grupper(par: Par[], nøkkel: 'consumer' | 'service'): [string, Par[]][] {
  const m = new Map<string, Par[]>()
  for (const p of par) {
    const k = p[nøkkel]
    m.set(k, [...(m.get(k) ?? []), p])
  }
  return [...m.entries()].sort(([a], [b]) => a.localeCompare(b, 'nb'))
}

export function alleNavn(par: Par[]): string[] {
  return par
    .flatMap((p) => [
      p.lesbar ? `${p.consumer}/${p.service}/${p.lesbar_type}` : null,
      p.hemmelig ? `${p.consumer}/${p.service}/${p.hemmelig_type}` : null,
    ])
    .filter((n): n is string => n !== null)
    .sort((a, b) => a.localeCompare(b, 'nb'))
}

export function antall(n: number, entall: string, flertall: string): string {
  return `${n} ${n === 1 ? entall : flertall}`
}

export function dato(iso: string): string {
  const d = new Date(iso)
  return d.toLocaleDateString('nb-NO', { day: 'numeric', month: 'short', year: 'numeric' })
}

export function leveringsmerke(l: Levering): { tekst: string; klasse: string } {
  if (l.tilstand === 'i_ko') return { tekst: 'I kø', klasse: '' }
  if (l.tilstand === 'feilet') return { tekst: `Ikke levert: ${l.melding ?? 'ukjent feil.'}`, klasse: 'bv-gul' }
  if (!l.gjeldende) return { tekst: 'Ny versjon ikke levert', klasse: 'bv-gul' }
  return { tekst: `Levert ${l.tid ? dato(l.tid) : ''}`.trim(), klasse: 'bv-gronn' }
}

/** Alle drengir flaten kjenner: de som eier, har fått, eller skal ha en hemmelighet. */
export function kjenteDrengir(par: Par[]): string[] {
  const alle = par.flatMap((p) => [p.consumer, ...p.leveringer.map((l) => l.til), ...(p.beskrivelse?.til ?? [])])
  return [...new Set(alle)].filter((d) => d !== 'shared').sort((a, b) => a.localeCompare(b, 'nb'))
}

export type Mottakere = { bestilt: string[]; har: string[]; andre: string[] }

/**
 * Hvem en delt hemmelighet kan installeres hos, i den rekkefølgen menyen
 * viser dem: de registeret sier skal ha den, men som ikke har fått den,
 * så de som har den fra før, så resten av drengene.
 */
export function mottakere(p: Par, kjente: string[]): Mottakere {
  const har = p.leveringer.map((l) => l.til)
  const bestilt = (p.beskrivelse?.til ?? []).filter((t) => !har.includes(t))
  const sorter = (l: string[]) => [...new Set(l)].sort((a, b) => a.localeCompare(b, 'nb'))
  return {
    bestilt: sorter(bestilt),
    har: sorter(har),
    andre: sorter(kjente.filter((d) => !har.includes(d) && !bestilt.includes(d))),
  }
}
