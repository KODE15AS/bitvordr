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
    beskrivelse: 'Brukernavn og passord. USER er brukernavnet og vises i oversikten. PASS er passordet og vises aldri. Eksempel: en databasebruker i postgres.',
  },
  'API-KEY': {
    lesbar: 'nokkel-prod',
    beskrivelse: 'Nøkkel-ID og nøkkelhemmelighet fra et API. API-KEY er ID-en og vises. API-SECRET er hemmeligheten og vises aldri. Eksempel: Opper eller Fiken.',
  },
  'TOKEN-NAME': {
    lesbar: 'gateway-raven',
    beskrivelse: 'Et navngitt token. TOKEN-NAME er navnet tokenet har hos tjenesten. TOKEN-VALUE er selve tokenet og vises aldri. Eksempel: Tailscale eller GatewayAPI.',
  },
  'SECRET-NAME': {
    lesbar: 'webhook-fiken',
    beskrivelse: 'Alt annet med én verdi: webhook-hemmelighet, databasestreng eller passord uten bruker. SECRET-NAME sier hva det er. SECRET-VALUE vises aldri.',
  },
  'KEY-NAME': {
    lesbar: 'github-app',
    beskrivelse: 'Nøkkelfiler: PEM til en GitHub-app, SSH-nøkkel eller sertifikat. KEY-NAME er navnet på nøkkelen. KEY-FILE er hele filinnholdet. Kan ikke genereres.',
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
